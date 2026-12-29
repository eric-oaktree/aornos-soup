//! The world runs on a thread of its own, in one of two ways: at a steady pace to watch, or fast-forward, as fast as it can.
//!
//! Pages ask for its state whenever they are ready for it, so a slow page never holds the world back.
use crate::drawing::grazed;
use crate::museum::{Dig, Notes};
use crate::panel::WAYS;
use crate::saves::{new_run, reached, Keeper, Saved, Why, CHECKPOINT_EVERY};
use crate::zoo::Zoo;
use engine::genome::Dna;
use engine::rules::Rules;
use engine::settings::{Settings, Start};
use engine::world::World;
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Ticks per second at 1×.
pub const USUAL_PACE: f64 = 30.0;
pub const SPEEDS: [f64; 4] = [1.0, 2.0, 10.0, 30.0];
/// The farthest that one fast-forward can go, unless it goes on until it is stopped.
pub const FARTHEST: i64 = 100_000_000;
/// How long the world waits for a page before it stops. A fast-forward without an end waits longer, as browsers let hidden pages do little.
const PATIENCE: Duration = Duration::from_secs(2);
const LONG_PATIENCE: Duration = Duration::from_secs(300);
/// How far a watched world may fall behind before it stops trying to catch up.
const SLACK: Duration = Duration::from_millis(100);
/// Samples kept of the whole run. When there are more, every other one is dropped.
const MOST_SAMPLES: usize = 400;
/// How often the latest state of a world that is running is saved.
const SAVE_EVERY: Duration = Duration::from_secs(60);
/// Copies of a creature that can be released at once.
pub const MOST_RELEASED: usize = 200;
/// Ticks that a world has to have run to be kept.
const WORTH_KEEPING: i64 = 200;

/// The tick, how many live in each of `WAYS`, and how many are in water.
pub type Sample = [i64; WAYS.len() + 2];

#[derive(Clone, Copy, Debug)]
pub struct Skip {
    pub from: i64,
    /// Where it ends, unless it goes on until it is stopped.
    pub to: Option<i64>,
    pub began: Instant,
}

/// What came of the last fast-forward.
#[derive(Clone, Copy, Debug)]
pub struct Skipped {
    /// Which one it was, so that a page tells of each only once.
    pub number: u64,
    pub from: i64,
    pub to: i64,
    pub seconds: f64,
    pub why: &'static str,
}

pub struct Play {
    pub world: World,
    /// The name of the folder that its saves go in.
    pub run: String,
    keeper: Keeper,
    /// Whether it is saved at all.
    pub saving: bool,
    /// When it was last saved by itself, and at which tick.
    kept: (Instant, i64),
    /// Tells pages that this is another world, where ids start afresh.
    pub epoch: String,
    pub speed: f64,
    pub paused: bool,
    pub skip: Option<Skip>,
    pub skipped: Option<Skipped>,
    /// Lately, and over the whole run.
    pub recent: Vec<Sample>,
    pub whole: Vec<Sample>,
    /// Ticks between samples in `whole`.
    every: i64,
    /// Creature id -> how far it is grazed, and the tick when that was first noticed.
    pub shown: HashMap<u64, (u32, i64)>,
    /// Ticks per second, over about the last second.
    pub pace: f64,
    lap: (Instant, i64),
    /// When a page last asked for anything.
    seen: Instant,
    /// When the next tick is due.
    due: Instant,
}

impl Play {
    pub fn new(settings: Settings, keeper: Keeper) -> Self {
        Play::under(Rules::usual(), settings, keeper)
    }

    /// A new world with rules of its own.
    pub fn under(rules: Rules, settings: Settings, keeper: Keeper) -> Self {
        let world = World::new(settings, false, rules);
        let every = world.rules.world.sample_every as i64;
        let mut play = Play::go_on_with(Saved { run: new_run(&world.settings), world, recent: vec![], whole: vec![], every }, keeper);
        play.sample();
        play
    }

    /// Go on with a saved world.
    pub fn go_on_with(saved: Saved, keeper: Keeper) -> Self {
        let Saved { run, mut world, recent, whole, every } = saved;
        world.use_threads(std::thread::available_parallelism().map_or(1, |n| n.get()));
        let now = Instant::now();
        let epoch = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_nanos());
        Play {
            run,
            keeper,
            saving: true,
            kept: (now, world.tick),
            epoch: format!("{epoch:x}"),
            speed: 1.0,
            paused: false,
            skip: None,
            skipped: None,
            recent,
            whole,
            every,
            shown: HashMap::new(),
            pace: 0.0,
            lap: (now, world.tick),
            seen: now,
            due: now,
            world,
        }
    }

    /// Save it as it is now. It is written in the background.
    pub fn save(&self, why: Why) {
        if !self.saving {
            return;
        }
        let (run, world) = (self.run.clone(), self.world.clone());
        self.keeper.save(Saved { run, world, recent: self.recent.clone(), whole: self.whole.clone(), every: self.every }, why);
    }

    /// Save the latest state, if anything has happened since that was last done.
    pub fn keep(&mut self) {
        if self.world.tick >= WORTH_KEEPING && self.world.tick != self.kept.1 {
            self.save(Why::Latest);
        }
        self.kept = (Instant::now(), self.world.tick);
    }

    /// Save the latest state, however young the world is.
    pub fn keep_all(&mut self) {
        self.save(Why::Latest);
        self.kept = (Instant::now(), self.world.tick);
    }

    /// Bring the counts up to this tick, if they aren't.
    pub fn sample_now(&mut self) {
        if self.recent.last().is_none_or(|s| s[0] != self.world.tick) {
            self.sample();
        }
    }

    /// Add copies of a creature to the world. After going back to an earlier point, what happened next in the saves is no longer what will, so
    /// this goes on as a run of its own. Tells whether it does.
    pub fn release(&mut self, dna: &Dna, count: usize, varied: bool) -> Result<bool, String> {
        if !(1..=MOST_RELEASED).contains(&count) {
            return Err(format!("from 1 to {MOST_RELEASED} can be released at once"));
        }
        let _ = self.keeper.finish();
        let apart = reached(&self.keeper.folder, &self.run).is_some_and(|tick| tick > self.world.tick);
        if apart {
            self.run = new_run(&self.world.settings);
        }
        self.world.release(dna, count, varied);
        self.kept.1 = -1; // even if no tick has passed since it was last saved
        self.afresh();
        Ok(apart)
    }

    pub fn trouble(&self) -> Option<String> {
        self.keeper.trouble()
    }

    pub fn origins(&self) -> bool {
        self.world.settings.start != Start::Classic
    }

    fn sample(&mut self) {
        let (w, rules) = (&self.world, &self.world.rules);
        let mut sample = [0; WAYS.len() + 2];
        sample[0] = w.tick;
        for c in w.living.iter().map(|i| &w.bodies[*i]) {
            let role = c.role(rules);
            sample[1 + WAYS.iter().position(|(way, _)| *way == role).expect("every role is a way of life")] += 1;
            if w.terrain.depth[w.terrain.tile(c.x, c.y, rules)] > 0.3 {
                sample[WAYS.len() + 1] += 1;
            }
        }
        if self.recent.len() >= rules.world.max_samples as usize {
            self.recent.remove(0);
        }
        self.recent.push(sample);
        if w.tick % self.every == 0 {
            self.whole.push(sample);
            if self.whole.len() > MOST_SAMPLES {
                self.every *= 2;
                self.whole.retain(|s| s[0] % self.every == 0);
            }
        }
    }

    pub fn step(&mut self) {
        self.world.step_together();
        if self.world.tick % self.world.rules.world.sample_every as i64 == 0 {
            self.sample();
        }
        if self.world.tick % CHECKPOINT_EVERY == 0 {
            self.save(Why::Checkpoint);
        }
        if self.kept.0.elapsed() >= SAVE_EVERY {
            self.keep();
        }
        let spent = self.lap.0.elapsed().as_secs_f64();
        if spent >= 1.0 {
            self.pace = (self.world.tick - self.lap.1) as f64 / spent;
            self.lap = (Instant::now(), self.world.tick);
        }
    }

    /// Bring `shown` up to date with who is alive and how far they are grazed.
    pub fn notice(&mut self) {
        let before = std::mem::take(&mut self.shown);
        for c in self.world.living.iter().map(|i| &self.world.bodies[*i]) {
            let (known, now) = (before.get(&c.id).copied().unwrap_or((0, 0)), grazed(c));
            self.shown.insert(c.id, if known.0 == now { known } else { (now, self.world.tick) });
        }
    }

    /// Go on from this moment, without making up for lost time.
    pub fn afresh(&mut self) {
        let now = Instant::now();
        (self.due, self.lap, self.pace) = (now, (now, self.world.tick), 0.0);
    }

    pub fn watch(&mut self, speed: Option<f64>, paused: Option<bool>) -> Result<(), String> {
        if let Some(speed) = speed {
            if !SPEEDS.contains(&speed) {
                return Err("the speed has to be 1, 2, 10 or 30".into());
            }
            self.speed = speed;
        }
        self.paused = paused.unwrap_or(self.paused);
        self.afresh();
        Ok(())
    }

    /// Fast-forward to a tick, or until stopped. After that it goes on at the speed that was chosen for watching.
    pub fn skip(&mut self, to: Option<i64>) -> Result<(), String> {
        let from = self.world.tick;
        if to.is_some_and(|to| to <= from) {
            return Err(format!("the world is already at tick {from}"));
        }
        if to.is_some_and(|to| to - from > FARTHEST) {
            return Err(format!("that is more than {FARTHEST} ticks away"));
        }
        if self.world.living.is_empty() {
            return Err("nothing lives here".into());
        }
        self.paused = false;
        self.afresh();
        self.skip = Some(Skip { from, to, began: Instant::now() });
        Ok(())
    }

    pub fn stop(&mut self, why: &'static str) {
        if let Some(skip) = self.skip.take() {
            let number = self.skipped.map_or(0, |s| s.number) + 1;
            self.skipped = Some(Skipped { number, from: skip.from, to: self.world.tick, seconds: skip.began.elapsed().as_secs_f64(), why });
            self.afresh();
        }
    }

    /// Run a tick if it is time for one. Otherwise tells how long to wait.
    fn go_on(&mut self) -> Option<Duration> {
        let idle = Duration::from_millis(20);
        let alone = self.seen.elapsed();
        if let Some(skip) = self.skip {
            self.step();
            if skip.to.is_some_and(|to| self.world.tick >= to) {
                self.stop("there");
            } else if self.world.living.is_empty() {
                self.stop("died out");
            } else if skip.to.is_none() && alone > LONG_PATIENCE {
                self.stop("left alone");
            }
            return None;
        }
        if self.paused || alone > PATIENCE {
            self.afresh();
            return Some(idle);
        }
        let now = Instant::now();
        if now < self.due {
            return Some((self.due - now).min(idle));
        }
        self.step();
        self.due += Duration::from_secs_f64(1.0 / (USUAL_PACE * self.speed));
        if self.due + SLACK < Instant::now() {
            self.due = Instant::now();
        }
        None
    }
}

/// The one running world, shared by every open page.
pub struct Stage {
    play: Mutex<Play>,
    news: Condvar,
    /// How many are waiting to look at the world or change it. The world lets them go first.
    waiting: AtomicUsize,
    pub keeper: Keeper,
    pub zoo: Zoo,
    /// What the museum page looked at last.
    pub desk: Mutex<Desk>,
}

/// The museum of another world, opened from its save, and the notes on the fossils in whichever was looked at last.
#[derive(Default)]
pub struct Desk {
    pub past: Option<Dig>,
    pub notes: Notes,
}

impl Stage {
    /// Start the thread that runs a world.
    pub fn open(play: Play, keeper: Keeper, zoo: Zoo) -> Arc<Self> {
        let stage = Arc::new(Stage {
            play: Mutex::new(play),
            news: Condvar::new(),
            waiting: AtomicUsize::new(0),
            keeper,
            zoo,
            desk: Mutex::default(),
        });
        let own = stage.clone();
        std::thread::spawn(move || own.run());
        stage
    }

    fn run(&self) {
        let mut play = self.play.lock().expect("no tick failed");
        loop {
            if let Some(wait) = play.go_on() {
                play = self.news.wait_timeout(play, wait).expect("no tick failed").0;
            } else if self.waiting.load(Ordering::Acquire) > 0 {
                drop(play);
                while self.waiting.load(Ordering::Acquire) > 0 {
                    std::thread::sleep(Duration::from_micros(20));
                }
                play = self.play.lock().expect("no tick failed");
            }
        }
    }

    /// Leave this world, which is kept, for another. It is played at the same speed.
    pub fn replace(&self, mut new: Play) -> Result<MutexGuard<'_, Play>, String> {
        let mut play = self.enter()?;
        play.keep();
        // The one it left may be looked at next, and has gone on since.
        if let Ok(mut desk) = self.desk.lock() {
            desk.past = None;
        }
        new.speed = play.speed;
        new.afresh();
        *play = new;
        Ok(play)
    }

    /// Look at the world between two ticks, or change something about it.
    pub fn enter(&self) -> Result<MutexGuard<'_, Play>, String> {
        let mut play = self.peek()?;
        play.seen = Instant::now();
        self.news.notify_all();
        Ok(play)
    }

    /// Look at the world without that counting as watching it, so that it still waits if nobody does. A fast-forward goes on for this too.
    pub fn peek(&self) -> Result<MutexGuard<'_, Play>, String> {
        self.waiting.fetch_add(1, Ordering::AcqRel);
        let play = self.play.lock();
        self.waiting.fetch_sub(1, Ordering::AcqRel);
        let mut play = play.map_err(|_| "a tick went wrong, so this world can’t go on".to_string())?;
        if play.skip.is_some() {
            play.seen = Instant::now();
        }
        Ok(play)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::saves::{list, read, tests::Folder};
    use engine::genome::split;

    fn open(name: &str) -> (Folder, Arc<Stage>) {
        let folder = Folder::new(name);
        let keeper = Keeper::new(folder.0.clone());
        let zoo = Zoo::new(folder.0.join("zoo"));
        (folder, Stage::open(Play::new(world(), keeper.clone()), keeper, zoo))
    }

    fn world() -> Settings {
        Settings { seed: 1, ..Rules::usual().usual }
    }

    fn until(stage: &Stage, what: &str, done: impl Fn(&Play) -> bool) {
        let from = Instant::now();
        while !done(&stage.enter().unwrap()) {
            assert!(from.elapsed() < Duration::from_secs(60), "it never {what}");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn a_skip_ends_where_it_should_and_changes_nothing() {
        let (_folder, stage) = open("skip");
        stage.enter().unwrap().watch(Some(30.0), Some(true)).unwrap();
        let start = stage.enter().unwrap().world.tick;
        stage.enter().unwrap().skip(Some(start + 700)).unwrap();
        until(&stage, "got there", |p| {
            // Stop it from playing on, to look at it where it landed.
            p.skip.is_none()
        });
        let mut play = stage.enter().unwrap();
        let done = play.skipped.unwrap();
        assert_eq!((done.from, done.to, done.why), (start, start + 700, "there"));
        assert!(!play.paused && play.speed == 30.0, "it goes on at the speed that was chosen");
        play.paused = true;
        let mut plain = World::new(world(), false, Rules::usual());
        while plain.tick < play.world.tick {
            plain.step_together();
        }
        assert_eq!(engine::look::look(&plain), engine::look::look(&play.world));
    }

    #[test]
    fn watching_keeps_a_steady_pace_and_waits_for_a_page() {
        let (_folder, stage) = open("watch");
        stage.enter().unwrap().watch(Some(10.0), Some(false)).unwrap();
        let (from, start) = (Instant::now(), stage.enter().unwrap().world.tick);
        while from.elapsed() < Duration::from_millis(1500) {
            std::thread::sleep(Duration::from_millis(30));
            drop(stage.enter());
        }
        let pace = (stage.enter().unwrap().world.tick - start) as f64 / from.elapsed().as_secs_f64();
        assert!(pace < 315.0, "{pace} ticks/s is faster than 10×");
        assert!(pace > 100.0, "{pace} ticks/s is far slower than 10×");
        std::thread::sleep(PATIENCE + Duration::from_millis(200));
        let left = stage.play.lock().unwrap().world.tick;
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(left, stage.play.lock().unwrap().world.tick, "nobody is watching");
    }

    #[test]
    fn a_skip_can_be_stopped_and_has_to_go_forward() {
        let (_folder, stage) = open("stop");
        stage.enter().unwrap().skip(None).unwrap();
        until(&stage, "started", |p| p.world.tick > 50);
        let mut play = stage.enter().unwrap();
        assert!(play.skip(Some(3)).is_err());
        play.stop("stopped");
        assert!(play.skip.is_none());
        assert_eq!(play.skipped.unwrap().why, "stopped");
    }

    #[test]
    fn a_world_is_kept_and_can_go_back_to_a_checkpoint() {
        let (folder, stage) = open("kept");
        stage.enter().unwrap().watch(None, Some(true)).unwrap();
        // Close to a checkpoint, as if it had run for long.
        stage.enter().unwrap().world.tick = CHECKPOINT_EVERY - 300;
        let run = stage.enter().unwrap().run.clone();
        stage.enter().unwrap().skip(Some(CHECKPOINT_EVERY + 200)).unwrap();
        until(&stage, "got there", |p| p.skip.is_none());
        let end = {
            let mut play = stage.enter().unwrap();
            play.paused = true;
            play.keep();
            play.world.clone()
        };
        stage.keeper.finish().unwrap();
        assert_eq!(list(&folder.0)[0]["saves"].as_array().unwrap().len(), 2);
        let back = Play::go_on_with(read(&folder.0, &run, "checkpoint-000025000").unwrap(), stage.keeper.clone());
        assert_eq!((back.world.tick, back.recent.last().unwrap()[0]), (CHECKPOINT_EVERY, CHECKPOINT_EVERY));
        let mut play = stage.replace(back).unwrap();
        play.paused = true;
        while play.world.tick < end.tick {
            play.step();
        }
        assert!(play.world.to_json() == end.to_json(), "it takes the same path again");
    }

    #[test]
    fn releasing_after_going_back_starts_a_run_of_its_own() {
        let folder = Folder::new("apart");
        let keeper = Keeper::new(folder.0.clone());
        let mut play = Play::new(world(), keeper.clone());
        let dna = split(&Rules::usual().starters.fish);
        assert_eq!(play.release(&dna, 0, false), Err("from 1 to 200 can be released at once".into()));
        (0..300).for_each(|_| play.step());
        play.save(Why::ByHand);
        (0..100).for_each(|_| play.step());
        play.keep();
        let (run, before) = (play.run.clone(), play.world.living.len());
        assert_eq!(play.release(&dna, 12, false), Ok(false), "nothing is saved beyond this point");
        assert_eq!((&play.run, play.world.living.len()), (&run, before + 12));
        play.keep();
        keeper.finish().unwrap();
        assert_eq!(read(&folder.0, &run, "latest").unwrap().world.living.len(), before + 12, "they are in the save");

        let mut back = Play::go_on_with(read(&folder.0, &run, "saved-000000300").unwrap(), keeper.clone());
        assert_eq!(back.release(&dna, 12, true), Ok(true));
        assert_ne!(back.run, run);
        (0..50).for_each(|_| back.step());
        back.keep();
        keeper.finish().unwrap();
        assert_eq!(list(&folder.0).len(), 2);
        assert_eq!(reached(&folder.0, &run), Some(400), "the old one is as it was");
        let again = World::from_json(&back.world.to_json()).unwrap();
        assert!(again.family.origins.contains(&"creatures released by hand".to_string()));
    }

    #[test]
    fn samples_of_the_whole_run_reach_back_to_its_start() {
        let folder = Folder::new("samples");
        let mut play = Play::new(world(), Keeper::new(folder.0.clone()));
        assert_eq!(play.whole.len(), 1);
        for tick in (20..=60_000).step_by(20) {
            play.world.tick = tick;
            play.sample();
        }
        assert_eq!(play.whole[0][0], 0);
        assert!(play.whole.len() <= MOST_SAMPLES && play.whole.len() >= MOST_SAMPLES / 2);
        assert!(play.whole.windows(2).all(|w| w[1][0] - w[0][0] == play.every), "they are evenly spaced");
        assert_eq!(play.recent.len(), 300);
    }
}
