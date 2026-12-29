//! Saved worlds, as files.
//!
//! Every run has a folder. In it are `latest`, which is kept up to date by itself, checkpoints to go back to, and what was saved by hand.
//! A file is compressed JSON on three lines: a summary, the counts over time, and the world. So opening one can't run anything, and a list
//! of them only takes reading the first line of each.
use crate::play::Sample;
use engine::keep::FORMAT;
use engine::settings::Settings;
use engine::world::World;
use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use serde_json::{json, Value};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

/// Ticks between checkpoints.
pub const CHECKPOINT_EVERY: i64 = 25_000;
/// Checkpoints kept of one run. When there are more, every other one is deleted, so they are spread over all of its history, and are
/// closest together in the latest part.
const MOST_CHECKPOINTS: usize = 40;
const ENDING: &str = ".json.gz";
const LATEST: &str = "latest";

/// Why a world is saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Latest,
    Checkpoint,
    ByHand,
}

impl Why {
    fn file(self, tick: i64) -> String {
        match self {
            Why::Latest => LATEST.into(),
            // With zeros in front, so that they sort by age.
            Why::Checkpoint => format!("checkpoint-{tick:09}"),
            Why::ByHand => format!("saved-{tick:09}"),
        }
    }
}

/// A world with what the app remembers of it.
#[derive(Clone)]
pub struct Saved {
    pub run: String,
    pub world: World,
    pub recent: Vec<Sample>,
    pub whole: Vec<Sample>,
    pub every: i64,
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_secs())
}

/// A name for a new run, by when it began (in UTC) and its seed.
pub fn new_run(settings: &Settings) -> String {
    let (seconds, nanos) = SystemTime::now().duration_since(UNIX_EPOCH).map_or((0, 0), |t| (t.as_secs(), t.subsec_nanos()));
    let (day, time) = ((seconds / 86400) as i64, seconds % 86400);
    // The date from the number of days since 1970, by Howard Hinnant's `civil_from_days`.
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let of_era = z.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1460 + of_era / 36524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let part = (5 * of_year + 2) / 153;
    let (date, month) = (of_year - (153 * part + 2) / 5 + 1, if part < 10 { part + 3 } else { part - 9 });
    let year = year_of_era + era * 400 + (month <= 2) as i64;
    let (hour, minute, second) = (time / 3600, time / 60 % 60, time % 60);
    format!("{year}-{month:02}-{date:02}-{hour:02}{minute:02}{second:02}-{:03}-seed-{}", nanos / 1_000_000, settings.seed)
}

/// Names come from a web address, so they can't be allowed to lead out of the folder.
fn fine(name: &str) -> Result<&str, String> {
    let plain = !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    plain.then_some(name).ok_or_else(|| "there is no such save".into())
}

/// Where a person's `worlds` or `zoo` is kept, unless they say otherwise.
pub fn usual_folder(name: &str) -> Option<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(target_os = "macos") {
        Some(var("HOME")?.join("Library/Application Support/Aornos Soup").join(name))
    } else if cfg!(windows) {
        Some(var("APPDATA")?.join("Aornos Soup").join(name))
    } else {
        Some(var("XDG_DATA_HOME").or_else(|| Some(var("HOME")?.join(".local/share")))?.join("aornos-soup").join(name))
    }
}

fn first_line(path: &Path) -> Option<Value> {
    let mut line = String::new();
    // A summary is short. Anything longer isn't one.
    BufReader::new(GzDecoder::new(File::open(path).ok()?).take(100_000)).read_line(&mut line).ok()?;
    serde_json::from_str(&line).ok()
}

/// The names of all saves in the folder of a run, without their ending.
fn files(folder: &Path) -> Vec<String> {
    let found = fs::read_dir(folder).into_iter().flatten().flatten();
    let mut names: Vec<String> = found.filter_map(|f| Some(f.file_name().to_str()?.strip_suffix(ENDING)?.to_string())).collect();
    names.sort();
    names
}

fn write(folder: &Path, saved: &Saved, why: Why) -> std::io::Result<()> {
    let (w, own) = (&saved.world, folder.join(&saved.run));
    let path = own.join(why.file(w.tick) + ENDING);
    // After going back to an earlier point, the latest is still the one that got farthest.
    let farther = |old: Value| old["format"] == FORMAT && old["tick"].as_i64() > Some(w.tick);
    if why == Why::Latest && first_line(&path).is_some_and(farther) {
        return Ok(());
    }
    fs::create_dir_all(&own)?;
    let summary = json!({"format": FORMAT, "version": env!("CARGO_PKG_VERSION"), "tick": w.tick, "alive": w.living.len(), "settings": w.settings, "saved": now()});
    let counts = json!({"recent": saved.recent, "whole": saved.whole, "every": saved.every});
    // Written beside it first, so that a full disk or a crash can't spoil the one that is there.
    let draft = own.join(format!("{}.part", why.file(w.tick)));
    let mut out = GzEncoder::new(File::create(&draft)?, Compression::fast());
    writeln!(out, "{summary}\n{counts}")?;
    out.write_all(&w.to_json())?;
    out.finish()?.sync_all()?;
    fs::rename(draft, path)?;
    if why == Why::Checkpoint {
        thin(&own)?;
    }
    Ok(())
}

/// Delete every other checkpoint if there are too many.
fn thin(own: &Path) -> std::io::Result<()> {
    let ticks: Vec<(i64, String)> =
        files(own).into_iter().filter_map(|name| Some((name.strip_prefix("checkpoint-")?.parse().ok()?, name))).collect();
    if ticks.len() > MOST_CHECKPOINTS {
        let mut every = CHECKPOINT_EVERY;
        while ticks.iter().filter(|(tick, _)| tick % every == 0).count() > MOST_CHECKPOINTS {
            every *= 2;
        }
        for (_, name) in ticks.iter().filter(|(tick, _)| tick % every != 0) {
            fs::remove_file(own.join(format!("{name}{ENDING}")))?;
        }
    }
    Ok(())
}

pub fn read(folder: &Path, run: &str, file: &str) -> Result<Saved, String> {
    let path = folder.join(fine(run)?).join(format!("{}{ENDING}", fine(file)?));
    let opened = File::open(path).map_err(|_| "there is no such save")?;
    let mut all = vec![];
    GzDecoder::new(opened).read_to_end(&mut all).map_err(|why| format!("that save is damaged ({why})"))?;
    let mut lines = all.splitn(3, |b| *b == b'\n');
    let mut line = || lines.next().ok_or("that save is not whole");
    let damaged = |why: serde_json::Error| format!("that save is damaged ({why})");
    let summary: Value = serde_json::from_slice(line()?).map_err(damaged)?;
    if summary["format"] != FORMAT {
        return Err(format!(
            "that save is from version {} of this program, which had other rules",
            summary["version"].as_str().unwrap_or("?")
        ));
    }
    let counts: Value = serde_json::from_slice(line()?).map_err(damaged)?;
    let samples = |name: &str| serde_json::from_value::<Vec<Sample>>(counts[name].clone()).map_err(damaged);
    let (recent, whole, every) = (samples("recent")?, samples("whole")?, counts["every"].as_i64().filter(|e| *e > 0));
    let json = line()?;
    // Try it for one tick, as one that was tampered with could fail in the middle of that.
    let tried = std::panic::catch_unwind(|| {
        let world = World::from_json(json)?;
        world.clone().step_together();
        Ok::<_, String>(world)
    });
    let world = tried.map_err(|_| "that save is damaged".to_string())??;
    Ok(Saved { run: run.into(), world, recent, whole, every: every.ok_or("that save is damaged")? })
}

/// All runs that can be gone on with, the last one used first, each with all of its saves.
pub fn list(folder: &Path) -> Vec<Value> {
    let runs = fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|f| f.file_name().into_string().ok());
    let mut found: Vec<(u64, Value)> = runs
        .filter_map(|run| {
            let own = folder.join(fine(&run).ok()?);
            let mut saves: Vec<Value> = files(&own)
                .into_iter()
                .filter_map(|file| {
                    let mut s = first_line(&own.join(format!("{file}{ENDING}")))?;
                    s["fits"] = json!(s["format"] == FORMAT);
                    s["bytes"] = json!(fs::metadata(own.join(format!("{file}{ENDING}"))).map_or(0, |m| m.len()));
                    s["file"] = json!(file);
                    Some(s)
                })
                .collect();
            saves.sort_by_key(|s| s["tick"].as_i64());
            let last = saves.iter().filter_map(|s| s["saved"].as_u64()).max()?;
            let best = saves.last()?.clone();
            Some((last, json!({"run": run, "saved": last, "alive": best["alive"], "tick": best["tick"], "settings": best["settings"], "saves": saves})))
        })
        .collect();
    found.sort_by_key(|(last, _)| std::cmp::Reverse(*last));
    found.into_iter().map(|(_, run)| run).collect()
}

/// The save of a run that got farthest, of those that can still be opened.
pub fn farthest(folder: &Path, run: &str) -> Result<String, String> {
    let own = folder.join(fine(run)?);
    let ticks = files(&own).into_iter().filter_map(|file| {
        let summary = first_line(&own.join(format!("{file}{ENDING}")))?;
        (summary["format"] == FORMAT).then(|| (summary["tick"].as_i64(), file))
    });
    ticks.max().map(|(_, file)| file).ok_or_else(|| "it has no save that this version can open".into())
}

/// The last tick that a run is known to have reached, by any save of it.
pub fn reached(folder: &Path, run: &str) -> Option<i64> {
    let own = folder.join(fine(run).ok()?);
    files(&own).into_iter().filter_map(|file| first_line(&own.join(format!("{file}{ENDING}")))?["tick"].as_i64()).max()
}

/// Delete all saves of a run. Anything else in its folder stays, and so does the folder then.
pub fn forget(folder: &Path, run: &str) -> Result<(), String> {
    let own = folder.join(fine(run)?);
    let names = files(&own);
    if names.is_empty() {
        return Err("there is no such save".into());
    }
    for name in names {
        fs::remove_file(own.join(name + ENDING)).map_err(|why| format!("it can’t be deleted ({why})"))?;
    }
    let _ = fs::remove_dir(own);
    Ok(())
}

/// Delete one save.
pub fn delete(folder: &Path, run: &str, file: &str) -> Result<(), String> {
    let own = folder.join(fine(run)?);
    fs::remove_file(own.join(format!("{}{ENDING}", fine(file)?))).map_err(|why| format!("it can’t be deleted ({why})"))?;
    if files(&own).is_empty() {
        let _ = fs::remove_dir(own); // which fails if there is anything else in it
    }
    Ok(())
}

/// Delete the checkpoints of a run, or of all of them. What was saved by hand stays, and so does the save that got farthest, so that every
/// world can still be gone on with. Tells how many went.
pub fn prune(folder: &Path, run: Option<&str>) -> Result<usize, String> {
    let mut gone = 0;
    for found in list(folder).iter().filter(|r| run.is_none_or(|run| r["run"] == run)) {
        let name = found["run"].as_str().unwrap_or("");
        let saves = found["saves"].as_array().map_or(&[][..], |s| s);
        for file in saves.iter().rev().skip(1).filter_map(|s| s["file"].as_str()).filter(|f| f.starts_with("checkpoint-")) {
            delete(folder, name, file)?;
            gone += 1;
        }
    }
    Ok(gone)
}

enum Job {
    Save(Box<Saved>, Why),
    /// Tell when everything before this is done.
    Tell(Sender<()>),
}

/// Saves worlds on a thread of its own.
#[derive(Clone)]
pub struct Keeper {
    pub folder: PathBuf,
    jobs: Sender<Job>,
    /// Why the last save failed, if it did.
    trouble: Arc<Mutex<Option<String>>>,
}

impl Keeper {
    pub fn new(folder: PathBuf) -> Self {
        let (jobs, todo) = channel();
        let trouble = Arc::new(Mutex::new(None));
        let (into, noted) = (folder.clone(), trouble.clone());
        std::thread::spawn(move || {
            for job in todo {
                match job {
                    Job::Save(saved, why) => {
                        let failed = write(&into, &saved, why).err().map(|e| format!("The world couldn’t be saved: {e}."));
                        *noted.lock().expect("nothing fails while holding it") = failed;
                    }
                    Job::Tell(done) => drop(done.send(())),
                }
            }
        });
        Keeper { folder, jobs, trouble }
    }

    pub fn save(&self, saved: Saved, why: Why) {
        let _ = self.jobs.send(Job::Save(Box::new(saved), why));
    }

    /// Wait until everything is written. Tells what went wrong with the last.
    pub fn finish(&self) -> Result<(), String> {
        let (done, told) = channel();
        let _ = self.jobs.send(Job::Tell(done));
        let _ = told.recv();
        self.trouble().map_or(Ok(()), Err)
    }

    pub fn trouble(&self) -> Option<String> {
        self.trouble.lock().expect("nothing fails while holding it").clone()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use engine::rules::Rules;

    /// An empty folder that is gone after the test.
    pub struct Folder(pub PathBuf);
    impl Folder {
        pub fn new(name: &str) -> Self {
            let path = std::env::temp_dir().join(format!("aornos-test-{}-{name}", std::process::id()));
            fs::create_dir_all(&path).unwrap();
            Folder(path)
        }
    }
    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn young() -> Saved {
        let mut world = World::new(Settings { seed: 1, ..Rules::usual().usual }, false, Rules::usual());
        (0..30).for_each(|_| world.step_together());
        Saved { run: new_run(&world.settings), world, recent: vec![[1; 9]], whole: vec![[2; 9]], every: 40 }
    }

    #[test]
    fn a_world_comes_back_from_its_file() {
        let (folder, saved) = (Folder::new("back"), young());
        write(&folder.0, &saved, Why::ByHand).unwrap();
        let back = read(&folder.0, &saved.run, "saved-000000030").unwrap();
        assert!(back.world.to_json() == saved.world.to_json());
        assert_eq!((back.recent, back.whole, back.every), (saved.recent, saved.whole, saved.every));
    }

    #[test]
    fn the_latest_never_goes_back() {
        let (folder, mut saved) = (Folder::new("latest"), young());
        let early = saved.clone();
        saved.world.step_together();
        write(&folder.0, &saved, Why::Latest).unwrap();
        write(&folder.0, &early, Why::Latest).unwrap();
        assert_eq!(read(&folder.0, &saved.run, LATEST).unwrap().world.tick, 31);
    }

    #[test]
    fn checkpoints_are_thinned_evenly_and_other_saves_are_left_alone() {
        let folder = Folder::new("thin");
        let make = |why: Why, tick: i64| File::create(folder.0.join(why.file(tick) + ENDING)).unwrap();
        make(Why::ByHand, 25_001);
        make(Why::Latest, 0);
        for n in 1..=100 {
            make(Why::Checkpoint, n * CHECKPOINT_EVERY);
            thin(&folder.0).unwrap();
        }
        let left = files(&folder.0);
        assert!(left.contains(&LATEST.to_string()) && left.contains(&"saved-000025001".to_string()));
        let ticks: Vec<i64> = left.iter().filter_map(|name| name.strip_prefix("checkpoint-")?.parse().ok()).collect();
        assert!((MOST_CHECKPOINTS / 2..=MOST_CHECKPOINTS).contains(&ticks.len()), "{ticks:?}");
        assert!(ticks[0] <= 100_000 && ticks.windows(2).all(|t| t[1] - t[0] <= 100_000), "no big gaps: {ticks:?}");
        assert_eq!(ticks.last(), Some(&2_500_000));
    }

    #[test]
    fn runs_are_listed_and_forgotten() {
        let (folder, saved) = (Folder::new("list"), young());
        write(&folder.0, &saved, Why::Latest).unwrap();
        write(&folder.0, &saved, Why::Checkpoint).unwrap();
        fs::write(folder.0.join(&saved.run).join("notes.txt"), "mine").unwrap();
        fs::write(folder.0.join(&saved.run).join("broken.json.gz"), "not a save").unwrap();
        let found = list(&folder.0);
        assert_eq!((found.len(), found[0]["tick"].as_i64(), found[0]["saves"].as_array().unwrap().len()), (1, Some(30), 2));
        forget(&folder.0, &saved.run).unwrap();
        assert!(list(&folder.0).is_empty());
        assert!(folder.0.join(&saved.run).join("notes.txt").exists(), "what isn't a save is left alone");
    }

    #[test]
    fn pruning_leaves_every_world_something_to_go_on_with() {
        let (folder, mut saved) = (Folder::new("prune"), young());
        let mut other = Saved { run: "crashed".into(), ..saved.clone() };
        write(&folder.0, &saved, Why::Checkpoint).unwrap();
        write(&folder.0, &saved, Why::ByHand).unwrap();
        saved.world.step_together();
        write(&folder.0, &saved, Why::Latest).unwrap();
        // This one got no further than its last checkpoint.
        write(&folder.0, &other, Why::Latest).unwrap();
        other.world.step_together();
        write(&folder.0, &other, Why::Checkpoint).unwrap();
        other.world.step_together();
        write(&folder.0, &other, Why::Checkpoint).unwrap();
        assert_eq!(prune(&folder.0, Some(&saved.run)), Ok(1));
        assert_eq!(files(&folder.0.join(&saved.run)), [LATEST, "saved-000000030"]);
        assert_eq!(prune(&folder.0, None), Ok(1));
        assert_eq!(files(&folder.0.join("crashed")), ["checkpoint-000000032", LATEST]);
        assert_eq!(prune(&folder.0, None), Ok(0));
        delete(&folder.0, "crashed", LATEST).unwrap();
        delete(&folder.0, "crashed", "checkpoint-000000032").unwrap();
        assert!(!folder.0.join("crashed").exists());
        assert!(delete(&folder.0, &saved.run, "../crashed").is_err() && delete(&folder.0, &saved.run, "nothing").is_err());
    }

    #[test]
    fn names_cannot_lead_out_of_the_folder_and_bad_files_are_errors() {
        let (folder, saved) = (Folder::new("bad"), young());
        for (run, file) in [("..", LATEST), ("a/b", LATEST), (&saved.run, "../latest"), ("", LATEST), (&saved.run, LATEST)] {
            assert!(read(&folder.0, run, file).is_err(), "{run} {file}");
        }
        assert!(forget(&folder.0, "..").is_err());
        write(&folder.0, &saved, Why::Latest).unwrap();
        let path = folder.0.join(&saved.run).join(format!("{LATEST}{ENDING}"));
        let whole = fs::read(&path).unwrap();
        fs::write(&path, &whole[..whole.len() / 2]).unwrap();
        assert!(read(&folder.0, &saved.run, LATEST).is_err(), "half a file");
        let mut out = GzEncoder::new(File::create(&path).unwrap(), Compression::fast());
        let old = json!({"format": FORMAT + 1, "version": "9"});
        write!(out, "{old}\n{{}}\n{{}}").unwrap();
        out.finish().unwrap();
        assert!(read(&folder.0, &saved.run, LATEST).err().unwrap().contains("version 9"));
    }
}
