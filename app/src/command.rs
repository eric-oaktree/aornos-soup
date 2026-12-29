//! Worlds without a display: `run` follows one, and `batch` compares many.
use crate::panel::WAYS;
use crate::play::{Play, Sample};
use crate::saves::{self, Keeper};
use crate::{fail, settings, NOWHERE};
use engine::chronicle::{sample, ABILITIES};
use engine::health::{Health, HUNTERS, SETTLED};
use engine::living::Role;
use engine::rules::Rules;
use engine::settings::Settings;
use serde_json::{json, Map, Value};
use std::collections::{BTreeSet, HashMap};
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::process::exit;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

pub const HELP: &str = "    aornos-soup run             run a world without a display, and keep it
        --ticks N               for so many ticks
        --to TICK               or to this tick
        --until WHAT            or until this first happens, such as hunter or \"10 hunters\"
        --load RUN              go on with a world (latest for the last one)
        --threads N             use at most so many threads
        --no-save               don't keep it
    aornos-soup batch           run many worlds side by side, and write down how each goes
        --seeds 1-30            which ones; also as 1,2,5-9
        --to TICK               how far
        --out DIR               the folder to write to; what is finished there isn't run again
        --every N               ticks between lines (1000 unless you say otherwise)
        --jobs N                worlds at a time (one per core unless you say otherwise)
        --save                  also keep each world as it ends, in DIR/worlds
    aornos-soup rules [WORD]    list the numbers in the rules with this word in their name

    For new worlds, run and batch also take
        --set NAME=VALUE        change a number in the rules, as often as you like
        --water --tide --vents --blooms --light --seasons --nights --mutation N
        --start origins|blank|classic, --size small|medium|large|1200x800, --walls, and --seed N for run";

/// What was asked for on the command line.
#[derive(Default)]
struct Asked {
    /// Settings for a new world.
    chosen: HashMap<String, String>,
    rules: Option<Rules>,
    values: HashMap<&'static str, String>,
    flags: BTreeSet<&'static str>,
}

impl Asked {
    fn read(mut args: impl Iterator<Item = String>, values: &[&'static str], flags: &[&'static str]) -> Result<Asked, String> {
        let mut asked = Asked::default();
        while let Some(arg) = args.next() {
            let name = arg.strip_prefix("--").ok_or_else(|| format!("I don't know {arg}"))?;
            if let Some(flag) = flags.iter().find(|flag| **flag == name) {
                asked.flags.insert(flag);
                continue;
            }
            if name == "walls" {
                asked.chosen.insert("wrap".into(), "false".into());
                continue;
            }
            let known = values.iter().find(|known| **known == name);
            if known.is_none() && !["set", "size"].contains(&name) && !settings::NAMES.contains(&name) {
                return Err(format!("I don't know {arg}"));
            }
            let value = args.next().ok_or_else(|| format!("{arg} needs a value"))?;
            match (name, known) {
                (_, Some(known)) => drop(asked.values.insert(known, value)),
                ("set", _) => {
                    let (rule, number) = value.split_once('=').ok_or("--set needs a name and a value, such as --set world.light=0.5")?;
                    let number = number.trim().parse().map_err(|_| format!("{rule} has to be a number, not {number}"))?;
                    asked.rules.get_or_insert_with(Rules::usual).set(rule, number)?;
                }
                ("size", _) => {
                    let [width, height] = settings::size(&value)?;
                    asked.chosen.extend([("width".into(), width), ("height".into(), height)]);
                }
                _ => drop(asked.chosen.insert(name.into(), value)),
            }
        }
        Ok(asked)
    }

    fn number(&self, name: &str) -> Result<Option<i64>, String> {
        let given = self.values.get(name);
        given.map(|v| v.parse().ok().filter(|n| *n > 0).ok_or(format!("--{name} has to be a whole number above 0"))).transpose()
    }

    fn rules(&self) -> Rules {
        self.rules.clone().unwrap_or_else(Rules::usual)
    }
}

/// Set by Ctrl+C. A second one stops at once.
static STOPPED: AtomicBool = AtomicBool::new(false);

fn heed_ctrl_c() {
    let set = ctrlc::set_handler(|| {
        if STOPPED.swap(true, Ordering::Relaxed) {
            exit(130);
        }
    });
    if let Err(why) = set {
        eprintln!("Ctrl+C will stop this without saving: {why}");
    }
}

fn stopped() -> bool {
    STOPPED.load(Ordering::Relaxed)
}

fn told(changes: &[(String, f64, f64)]) -> String {
    changes.iter().map(|(name, was, now)| format!("{name} {was} → {now}")).collect::<Vec<_>>().join(", ")
}

/// Which of `ABILITIES` is meant, and whether by a whole group rather than one.
fn event(text: &str, group: usize) -> Result<(&'static str, bool), String> {
    let text = text.trim().to_lowercase();
    let (count, what) = match text.split_once(' ') {
        Some((n, rest)) if n.parse::<usize>().is_ok() => (n.parse().unwrap_or(0), rest),
        _ => (1, text.as_str()),
    };
    if count != 1 && count != group {
        return Err(format!("I only notice the first one, or the first {group} at once"));
    }
    let bare = |name: &str| ["a ", "an ", "the "].iter().find_map(|word| name.strip_prefix(word)).unwrap_or(name).to_string();
    let what = bare(what.trim());
    let one = what.strip_suffix('s').unwrap_or(&what);
    let names = || ABILITIES.iter().map(|(name, _)| *name);
    let same = |name: &str| [what.as_str(), one].contains(&bare(name).as_str()) || bare(name).strip_suffix('s') == Some(&what);
    let near: Vec<&str> = names().filter(|name| !one.is_empty() && name.contains(one)).collect();
    match (names().find(|name| same(name)), &near[..]) {
        (Some(name), _) => Ok((name, count > 1)),
        (None, [name]) => Ok((*name, count > 1)),
        (None, []) => Err(format!("I can't tell when “{what}” happens. I notice: {}", names().collect::<Vec<_>>().join("; "))),
        (None, several) => Err(format!("which is “{what}”? There is: {}", several.join("; "))),
    }
}

/// `run`: follow one world.
pub fn run(args: impl Iterator<Item = String>) {
    let asked = Asked::read(args, &["ticks", "to", "until", "load", "worlds", "threads"], &["no-save"]).unwrap_or_else(|why| fail(&why));
    let number = |name: &str| asked.number(name).unwrap_or_else(|why| fail(&why));
    let (ticks, to, threads) = (number("ticks"), number("to"), number("threads"));
    if ticks.is_some() && to.is_some() {
        fail("--ticks and --to both say how far. Pick one.");
    }
    if ticks.is_none() && to.is_none() && !asked.values.contains_key("until") {
        fail("Say how far, with --ticks, --to or --until.");
    }
    let folder = asked.values.get("worlds").map(PathBuf::from).or_else(|| saves::usual_folder("worlds")).unwrap_or_else(|| fail(NOWHERE));
    let keeper = Keeper::new(folder);
    let mut play = match asked.values.get("load") {
        Some(_) if !asked.chosen.is_empty() || asked.rules.is_some() => fail("A loaded world keeps its own settings and rules."),
        Some(name) => Play::go_on_with(crate::load(&keeper.folder, name), keeper.clone()),
        None => {
            let rules = asked.rules();
            let settings = settings::make(&asked.chosen, &rules.usual).unwrap_or_else(|why| fail(&why));
            Play::under(rules, settings, keeper.clone())
        }
    };
    play.saving = !asked.flags.contains("no-save");
    if let Some(threads) = threads {
        play.world.use_threads(threads as usize);
    }
    let group = play.world.rules.chronicle.group as usize;
    let until = asked.values.get("until").map(|what| event(what, group).unwrap_or_else(|why| fail(&why)));
    let happened = |play: &Play| {
        let (name, all) = until?;
        let (one, many) = *play.world.chronicle.firsts.get(name)?;
        if all {
            many
        } else {
            Some(one)
        }
    };
    let from = play.world.tick;
    let end = to.or(ticks.map(|n| from + n));
    if end.is_some_and(|end| end <= from) {
        fail(&format!("That world is already at tick {from}."));
    }
    if let (Some((name, _)), Some(tick)) = (until, happened(&play)) {
        fail(&format!("That already happened: {name}, at tick {tick}."));
    }
    println!("Seed {}, from tick {from}", play.world.settings.seed);
    if !play.world.rules.changes().is_empty() {
        println!("Changed rules: {}", told(&play.world.rules.changes()));
    }
    heed_ctrl_c();
    let columns: Vec<String> = WAYS.iter().map(|(_, title)| format!("{}s", title.to_lowercase())).chain(["in water".into()]).collect();
    println!("{:>9}  {}  {:>8}", "tick", columns.join("  "), "ticks/s");
    let line = |play: &Play, pace: f64| {
        let last = play.recent.last().copied().unwrap_or_default();
        let counts: Vec<String> = columns.iter().zip(&last[1..]).map(|(title, n)| format!("{n:>width$}", width = title.len())).collect();
        println!("{:>9}  {}  {pace:>8.0}", play.world.tick, counts.join("  "));
    };
    let every = end.map_or(10_000, |end| ((end - from) / 20).max(1));
    let (began, mut lap) = (Instant::now(), (Instant::now(), from));
    let why = loop {
        if end == Some(play.world.tick) {
            break String::new();
        }
        if play.world.living.is_empty() {
            break "Everything has died. ".into();
        }
        if stopped() {
            break "Stopped. ".into();
        }
        play.step();
        if let (Some((name, all)), Some(tick)) = (until, happened(&play)) {
            break format!("{}: {name}, at tick {tick}. ", if all { format!("The first {group} at once") } else { "The first".into() });
        }
        if (play.world.tick - from) % every == 0 {
            play.sample_now();
            line(&play, (play.world.tick - lap.1) as f64 / lap.0.elapsed().as_secs_f64());
            lap = (Instant::now(), play.world.tick);
        }
    };
    let (spent, tick) = (began.elapsed().as_secs_f64(), play.world.tick);
    println!("{why}Now at tick {tick}, after {spent:.0} s ({:.0} ticks/s).", (tick - from) as f64 / spent.max(1e-9));
    if play.saving {
        play.keep_all();
        keeper.finish().unwrap_or_else(|why| fail(&why));
        println!("Kept as {}. Watch it with --load latest, or describe it with report.", play.run);
    }
}

/// Seeds such as `1-30` or `1,2,5-9`.
fn seeds(text: &str) -> Result<Vec<u64>, String> {
    let bad = || format!("--seeds has to be like 1-30 or 1,2,5-9, not {text}");
    let mut found = BTreeSet::new();
    for part in text.split(',') {
        let (from, to) = part.split_once('-').unwrap_or((part, part));
        let (from, to): (u64, u64) = (from.trim().parse().map_err(|_| bad())?, to.trim().parse().map_err(|_| bad())?);
        if from > to || to - from >= 100_000 {
            return Err(bad());
        }
        found.extend(from..=to);
    }
    Ok(found.into_iter().collect())
}

/// Tells one build of this program from another, as they may not give the same worlds.
fn build() -> String {
    let program = std::env::current_exe().and_then(fs::read).unwrap_or_default();
    let hash = program.iter().fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| (hash ^ *byte as u64).wrapping_mul(0x100_0000_01b3));
    format!("{hash:016x}")
}

/// What all worlds of a batch have in common.
struct Batch {
    chosen: HashMap<String, String>,
    rules: Rules,
    to: i64,
    every: i64,
    folder: PathBuf,
    keep: bool,
}

const SIGNS: [&str; 5] = ["animals take hold", "hunters last", "nothing takes over", "new parts find a use", "senses spread"];

impl Batch {
    /// Worlds are judged from when they have settled, or by their second half if they end sooner than twice that.
    fn judged_from(&self) -> i64 {
        SETTLED.min(self.to / 2)
    }

    fn settings(&self, seed: u64) -> Result<Settings, String> {
        let mut chosen = self.chosen.clone();
        chosen.insert("seed".into(), seed.to_string());
        settings::make(&chosen, &self.rules.usual)
    }

    /// What makes one batch another.
    fn about(&self) -> Result<Value, String> {
        let mut settings = json!(self.settings(0)?);
        settings.as_object_mut().expect("settings have names").remove("seed");
        let set: Map<String, Value> = self.rules.changes().into_iter().map(|(name, _, now)| (name, json!(now))).collect();
        Ok(json!({"build": build(), "to": self.to, "every": self.every, "settings": settings, "set": set}))
    }

    fn file(&self, seed: u64) -> PathBuf {
        self.folder.join(format!("seed-{seed}.jsonl"))
    }

    /// Run one world and write its file. Returns its last line, or nothing if it was stopped.
    fn follow(&self, seed: u64) -> Result<Option<Value>, String> {
        let keeper = Keeper::new(self.folder.join("worlds"));
        let mut play = Play::under(self.rules.clone(), self.settings(seed)?, keeper.clone());
        play.saving = false;
        play.world.use_threads(1); // each has a core to itself
        let trouble = |why: std::io::Error| format!("it can’t be written ({why})");
        let draft = self.file(seed).with_extension("part");
        let mut out = BufWriter::new(File::create(&draft).map_err(trouble)?);
        let column = |role: Role| 1 + WAYS.iter().position(|(way, _)| *way == role).expect("every role is a way of life");
        let (mut lately, mut judged): (Vec<Sample>, Vec<Sample>) = (vec![], vec![]);
        let every = play.world.rules.world.sample_every as i64;
        while play.world.tick < self.to && !play.world.living.is_empty() {
            if stopped() {
                return Ok(None);
            }
            play.step();
            let tick = play.world.tick;
            if tick % every == 0 {
                let now = *play.recent.last().expect("it was just taken");
                lately.push(now);
                if tick > self.judged_from() {
                    judged.push(now);
                }
            }
            if tick % self.every == 0 || tick == self.to {
                let state: Map<String, Value> = sample(&play.world).into_iter().map(|(name, value)| (name.into(), json!(value))).collect();
                writeln!(out, "{}", json!({"seed": seed, "tick": tick, "mean": means(&lately), "now": state})).map_err(trouble)?;
                out.flush().map_err(trouble)?; // so that it can be followed
                lately.clear();
            }
        }
        let w = &play.world;
        // A world in which everything has died is empty for the rest of the time.
        let mut left = (self.to / every - w.tick.max(self.judged_from()) / every).max(0);
        while left > 0 {
            judged.push([0; WAYS.len() + 2]);
            left -= 1;
        }
        let past: Vec<(i64, i64)> =
            judged.iter().map(|s| (s[column(Role::Grazer)] + s[column(Role::Fruiter)], s[column(Role::Hunter)])).collect();
        let h = Health::of(w, &past);
        let signs: Map<String, Value> = SIGNS.iter().zip(h.signs()).map(|(name, ok)| (name.to_string(), json!(ok))).collect();
        let last = json!({"seed": seed, "tick": w.tick, "done": true, "alive": h.alive, "judged from": self.judged_from(), "mean": means(&judged),
            "hunted": h.hunted, "signs": signs, "firsts": w.chronicle.firsts});
        writeln!(out, "{last}").and_then(|_| out.flush()).map_err(trouble)?;
        if self.keep {
            play.saving = true;
            play.keep_all();
            keeper.finish()?;
        }
        fs::rename(&draft, self.file(seed)).map_err(trouble)?;
        Ok(Some(last))
    }

    /// The last line of a world that was finished earlier.
    fn finished(&self, seed: u64) -> Option<Value> {
        let text = fs::read_to_string(self.file(seed)).ok()?;
        serde_json::from_str(text.lines().last()?).ok().filter(|last: &Value| last["done"] == true)
    }
}

/// How many lived each way, on average.
fn means(samples: &[Sample]) -> Value {
    let mean = |i: usize| samples.iter().map(|s| s[i]).sum::<i64>() as f64 / samples.len().max(1) as f64;
    WAYS.iter()
        .enumerate()
        .map(|(i, (_, title))| (format!("{}s", title.to_lowercase()), json!((mean(i + 1) * 100.0).round() / 100.0)))
        .collect()
}

fn row(last: &Value) -> String {
    let counts: Vec<String> = WAYS
        .iter()
        .map(|(_, title)| format!("{}s", title.to_lowercase()))
        .map(|title| format!("{:>width$.1}", last["mean"][&title].as_f64().unwrap_or(0.0), width = title.len()))
        .collect();
    let signs: Vec<&str> = SIGNS.iter().map(|sign| if last["signs"][sign] == true { "✓" } else { "·" }).collect();
    format!("{:>9}  {:>8}  {}  {}", last["seed"].to_string(), last["tick"].to_string(), counts.join("  "), signs.join(" "))
}

/// Get a folder ready, and make sure that what is in it belongs to the same batch.
fn prepare(folder: &Path, about: &Value) -> Result<(), String> {
    fs::create_dir_all(folder).map_err(|why| format!("{} can’t be used ({why})", folder.display()))?;
    let path = folder.join("batch.json");
    match fs::read(&path) {
        Err(_) => fs::write(&path, format!("{about:#}\n")).map_err(|why| format!("{} can’t be written ({why})", path.display())),
        Ok(old) => {
            let old: Value = serde_json::from_slice(&old).unwrap_or_default();
            let other: Vec<&str> =
                ["build", "to", "every", "settings", "set"].into_iter().filter(|part| old[part] != about[part]).collect();
            if other.is_empty() {
                return Ok(());
            }
            Err(format!("{} has worlds of another batch, with another {}. Pick another folder.", folder.display(), other.join(", ")))
        }
    }
}

/// `batch`: run many worlds, each on a core of its own.
pub fn batch(args: impl Iterator<Item = String>) {
    let asked = Asked::read(args, &["seeds", "to", "out", "every", "jobs"], &["save"]).unwrap_or_else(|why| fail(&why));
    let number = |name: &str| asked.number(name).unwrap_or_else(|why| fail(&why));
    let need =
        |name: &str, such: &str| asked.values.get(name).unwrap_or_else(|| fail(&format!("batch needs --{name}, such as --{name} {such}")));
    if asked.chosen.contains_key("seed") {
        fail("A batch takes --seeds, not --seed.");
    }
    let all = seeds(need("seeds", "1-30")).unwrap_or_else(|why| fail(&why));
    need("to", "60000");
    let batch = Batch {
        chosen: asked.chosen.clone(),
        rules: asked.rules(),
        to: number("to").unwrap_or_default(),
        every: number("every").unwrap_or(1000),
        folder: need("out", "results/dear-upkeep").into(),
        keep: asked.flags.contains("save"),
    };
    let about = batch.about().unwrap_or_else(|why| fail(&why));
    prepare(&batch.folder, &about).unwrap_or_else(|why| fail(&why));
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let jobs = number("jobs").map_or(cores, |n| n as usize).min(all.len());
    heed_ctrl_c();

    println!(
        "{} worlds to tick {}, {jobs} at a time. Each writes to {}.",
        all.len(),
        batch.to,
        batch.folder.join("seed-N.jsonl").display()
    );
    if !batch.rules.changes().is_empty() {
        println!("Changed rules: {}", told(&batch.rules.changes()));
    }
    let ways: Vec<String> = WAYS.iter().map(|(_, title)| format!("{}s", title.to_lowercase())).collect();
    println!("Averages from tick {}, then the signs of a healthy world: {}.\n", batch.judged_from(), SIGNS.join(", "));
    println!("{:>9}  {:>8}  {}  signs", "seed", "tick", ways.join("  "));
    let (next, ends, failed) = (AtomicUsize::new(0), Mutex::new(vec![]), AtomicUsize::new(0));
    let began = Instant::now();
    std::thread::scope(|scope| {
        for _ in 0..jobs {
            scope.spawn(|| {
                while let Some(seed) = all.get(next.fetch_add(1, Ordering::Relaxed)).copied().filter(|_| !stopped()) {
                    let ran = match batch.finished(seed) {
                        Some(last) => Ok(Some(last)),
                        // Odd rules can break a world. The others go on.
                        None => catch_unwind(AssertUnwindSafe(|| batch.follow(seed))).unwrap_or_else(|_| Err("it broke down".into())),
                    };
                    match ran {
                        Ok(Some(last)) => {
                            println!("{}", row(&last));
                            ends.lock().unwrap_or_else(|e| e.into_inner()).push(last);
                        }
                        Ok(None) => {}
                        Err(why) => {
                            eprintln!("{seed:>9}  {why}");
                            failed.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                }
            });
        }
    });
    let ends = ends.into_inner().unwrap_or_else(|e| e.into_inner());
    let count = ends.len().max(1) as f64;
    let average: Vec<String> = ways
        .iter()
        .map(|way| {
            let mean = ends.iter().filter_map(|e| e["mean"][way].as_f64()).sum::<f64>() / count;
            format!("{mean:>width$.1}", width = way.len())
        })
        .collect();
    println!("{:>9}  {:>8}  {}", "average", "", average.join("  "));
    println!("\nOf {} worlds, after {:.0} s:", ends.len(), began.elapsed().as_secs_f64());
    for sign in SIGNS {
        let also = if sign == "hunters last" { format!(" ({HUNTERS} or more, for most of the time)") } else { String::new() };
        println!("  {:>4}  {sign}{also}", ends.iter().filter(|e| e["signs"][sign] == true).count());
    }
    let failed = failed.into_inner();
    if stopped() {
        println!("Stopped. The same command goes on with the worlds that weren't finished.");
        exit(130);
    }
    if failed > 0 {
        fail(&format!("{failed} worlds failed."));
    }
}

/// `rules`: list the numbers that `--set` can change.
pub fn rules(mut args: impl Iterator<Item = String>) {
    let word = args.next().unwrap_or_default().to_lowercase();
    let mut out = std::io::stdout().lock();
    for (name, value) in Rules::usual().numbers().into_iter().filter(|(name, _)| name.contains(&word)) {
        if writeln!(out, "{name} = {value}").is_err() {
            return; // whatever reads it has had enough
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::saves::tests::Folder;

    fn read(line: &str) -> Result<Asked, String> {
        Asked::read(line.split_whitespace().map(String::from), &["to", "seeds"], &["save"])
    }

    #[test]
    fn the_command_line_is_checked() {
        let asked = read("--to 500 --save --water 0.5 --size 1200x800 --walls --set base_upkeep=2 --set WORLD.CELL=60").unwrap();
        assert_eq!((asked.number("to"), asked.flags.contains("save"), asked.chosen["wrap"].as_str()), (Ok(Some(500)), true, "false"));
        assert_eq!((asked.chosen["width"].as_str(), asked.chosen["height"].as_str()), ("1200", "800"));
        assert_eq!(asked.rules().changes().len(), 2);
        assert_eq!(read("--size large").unwrap().chosen["width"], "2000");
        for bad in ["500", "--to", "--jobs 3", "--set x", "--set leaf=1", "--set base_upkeep=x", "--size 12", "--nonsense 1"] {
            assert!(read(bad).is_err(), "{bad}");
        }
        assert!(read("--to 0").unwrap().number("to").is_err() && read("--to x").unwrap().number("to").is_err());
        assert_eq!(seeds("5-7,1, 6").unwrap(), [1, 5, 6, 7]);
        assert!(["", "a", "3-1", "1-", "-3", "1-999999999"].iter().all(|bad| seeds(bad).is_err()));
    }

    #[test]
    fn what_to_wait_for_can_be_said_in_a_few_ways() {
        for text in ["hunter", "hunters", "a hunter", "1 hunter", "Hunters"] {
            assert_eq!(event(text, 10), Ok(("a hunter", false)), "{text}");
        }
        assert_eq!(event("10 hunters", 10), Ok(("a hunter", true)));
        assert_eq!(
            (event("eye", 10), event("mouth", 10), event("leaves", 10)),
            (Ok(("eyes", false)), Ok(("a mouth", false)), Ok(("leaves", false)))
        );
        assert!(event("7 hunters", 10).is_err() && event("nerves", 10).unwrap_err().contains("which") && event("wheels", 10).is_err());
        ABILITIES.iter().for_each(|(name, _)| assert_eq!(event(name, 10), Ok((*name, false))));
    }

    #[test]
    fn a_batch_gives_the_same_files_however_it_is_run() {
        let folder = Folder::new("batch");
        let batch = |name: &str| Batch {
            chosen: HashMap::from([("width".into(), "700".into()), ("height".into(), "600".into())]),
            rules: Rules::usual(),
            to: 1500,
            every: 500,
            folder: folder.0.join(name),
            keep: name == "a",
        };
        let (a, b) = (batch("a"), batch("b"));
        for one in [&a, &b] {
            prepare(&one.folder, &one.about().unwrap()).unwrap();
        }
        let ran = a.follow(3).unwrap().unwrap();
        b.follow(4).unwrap();
        b.follow(3).unwrap();
        let text = fs::read_to_string(a.file(3)).unwrap();
        assert_eq!(text, fs::read_to_string(b.file(3)).unwrap());
        assert_eq!(text.lines().count(), 4);
        assert_eq!((a.finished(3), a.finished(4)), (Some(ran), None));
        assert_eq!(saves::list(&a.folder.join("worlds"))[0]["tick"], 1500);
        assert!(prepare(&a.folder, &a.about().unwrap()).is_ok());
        let other = Batch { every: 100, ..batch("a") };
        assert!(prepare(&a.folder, &other.about().unwrap()).unwrap_err().contains("another every"));
    }
}
