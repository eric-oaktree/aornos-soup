//! Threads that share out the work of a tick.
//!
//! A tick is so short that waking a sleeping thread can take longer than the work, so between jobs they spin for a while before they go to sleep.
//! Whoever hands out a job works on it too, and waits for the rest. Which thread does what is up to chance, so nothing may depend on it:
//! results always come back in the order of the work.
use std::any::Any;
use std::cell::UnsafeCell;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::*};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

type Job<'a> = dyn Fn(usize) + Sync + 'a;

/// Looks at whether there is work before a thread goes to sleep, some 50 to 100 microseconds in all.
const SPINS: usize = 20_000;

struct Shared {
    /// The job at hand and how many parts it has.
    job: UnsafeCell<Option<(&'static Job<'static>, usize)>>,
    /// The next part that nobody has begun.
    next: AtomicUsize,
    /// How many threads are still at it, besides the one that handed it out.
    busy: AtomicUsize,
    stop: AtomicBool,
    failed: Mutex<Option<Box<dyn Any + Send>>>,
}

// SAFETY: `job` is the only part that isn't safe to share by itself. It is written only by `Pool::run`, which holds a lock, and only while `busy`
// is 0. A worker reads it only between being called and lowering `busy`.
unsafe impl Sync for Shared {}

struct Worker {
    /// How often it has been called.
    calls: Arc<(AtomicUsize, AtomicBool)>,
    thread: Option<JoinHandle<()>>,
}

pub struct Pool {
    shared: Arc<Shared>,
    workers: Vec<Worker>,
    /// So that two worlds with the same pool take turns.
    one_at_a_time: Mutex<()>,
}

impl Shared {
    fn work(&self, job: &Job<'_>, parts: usize) {
        let all = || loop {
            let part = self.next.fetch_add(1, Relaxed);
            if part >= parts {
                break;
            }
            job(part);
        };
        if let Err(why) = catch_unwind(AssertUnwindSafe(all)) {
            self.next.store(parts, Relaxed); // no use going on
            self.failed.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert(why);
        }
    }

    fn wait_for_calls(&self, (calls, asleep): &(AtomicUsize, AtomicBool)) {
        let mut answered = 0;
        loop {
            let mut spins = 0;
            while calls.load(SeqCst) == answered {
                if spins < SPINS {
                    spins += 1;
                    std::hint::spin_loop();
                    continue;
                }
                // Say so first and look again after, so that a call can't come in between unheard.
                asleep.store(true, SeqCst);
                if calls.load(SeqCst) == answered {
                    thread::park();
                }
                asleep.store(false, SeqCst);
            }
            answered += 1;
            if self.stop.load(SeqCst) {
                return;
            }
            // SAFETY: it was called, and `busy` counts it until the end of this.
            let (job, parts) = unsafe { *self.job.get() }.expect("there is a job when it is called");
            self.work(job, parts);
            self.busy.fetch_sub(1, Release);
        }
    }
}

impl Worker {
    fn call(&self) {
        self.calls.0.fetch_add(1, SeqCst);
        if self.calls.1.load(SeqCst) {
            if let Some(thread) = &self.thread {
                thread.thread().unpark();
            }
        }
    }
}

impl Pool {
    /// `threads` counts the one that hands out the work.
    pub fn new(threads: usize) -> Self {
        let shared = Arc::new(Shared {
            job: UnsafeCell::new(None),
            next: AtomicUsize::new(0),
            busy: AtomicUsize::new(0),
            stop: AtomicBool::new(false),
            failed: Mutex::new(None),
        });
        let worker = |_| {
            let (shared, calls) = (shared.clone(), Arc::new((AtomicUsize::new(0), AtomicBool::new(false))));
            let heard = calls.clone();
            Worker { calls, thread: Some(thread::spawn(move || shared.wait_for_calls(&heard))) }
        };
        let workers = (1..threads).map(worker).collect();
        Pool { shared, workers, one_at_a_time: Mutex::new(()) }
    }

    pub fn threads(&self) -> usize {
        self.workers.len() + 1
    }

    /// Call `job` once with every number below `parts`, on this many threads at most, and wait until all are done.
    fn run(&self, threads: usize, parts: usize, job: &Job<'_>) {
        let helpers = &self.workers[..self.workers.len().min(threads.min(parts).saturating_sub(1))];
        if helpers.is_empty() {
            return (0..parts).for_each(job);
        }
        let _alone = self.one_at_a_time.lock().unwrap_or_else(|e| e.into_inner());
        let shared = &*self.shared;
        // SAFETY: this only makes the borrow look longer than it is. Nobody uses it after `busy` is back to 0, and this doesn't return or unwind
        // before that, as `work` catches panics.
        let lasting = unsafe { std::mem::transmute::<&Job<'_>, &'static Job<'static>>(job) };
        // SAFETY: `busy` is 0, so no worker is reading it, and the lock keeps out other writers.
        unsafe { *shared.job.get() = Some((lasting, parts)) };
        shared.next.store(0, Relaxed);
        shared.busy.store(helpers.len(), Relaxed);
        helpers.iter().for_each(Worker::call);
        shared.work(job, parts);
        let mut spins = 0;
        while shared.busy.load(Acquire) > 0 {
            spins += 1;
            if spins < SPINS {
                std::hint::spin_loop();
            } else {
                thread::yield_now(); // someone has been paused, and may need this core to go on
            }
        }
        let failed = shared.failed.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(why) = failed {
            resume_unwind(why);
        }
    }

    /// Do something with each chunk of a list, given the place where that starts. What comes of each is returned in order.
    pub fn chunks<T: Sync, R: Send>(&self, threads: usize, list: &[T], size: usize, job: impl Fn(usize, &[T]) -> R + Sync) -> Vec<R> {
        let done: Vec<Mutex<Option<R>>> = list.chunks(size).map(|_| Mutex::new(None)).collect();
        self.run(threads, done.len(), &|n| {
            let (from, to) = (n * size, ((n + 1) * size).min(list.len()));
            let result = job(from, &list[from..to]);
            *done[n].lock().expect("only one thread uses it") = Some(result);
        });
        done.into_iter().map(|r| r.into_inner().ok().flatten().expect("every part was done")).collect()
    }

    /// The same, but each chunk can be changed.
    pub fn chunks_mut<T: Send, R: Send>(
        &self,
        threads: usize,
        list: &mut [T],
        size: usize,
        job: impl Fn(usize, &mut [T]) -> R + Sync,
    ) -> Vec<R> {
        let chunks: Vec<Mutex<(&mut [T], Option<R>)>> = list.chunks_mut(size).map(|chunk| Mutex::new((chunk, None))).collect();
        self.run(threads, chunks.len(), &|n| {
            let (chunk, result) = &mut *chunks[n].lock().expect("only one thread uses it");
            *result = Some(job(n * size, chunk));
        });
        chunks.into_iter().map(|c| c.into_inner().ok().and_then(|c| c.1).expect("every part was done")).collect()
    }
}

impl Drop for Pool {
    fn drop(&mut self) {
        self.shared.stop.store(true, SeqCst);
        self.workers.iter().for_each(Worker::call);
        for worker in &mut self.workers {
            if let Some(thread) = worker.thread.take() {
                _ = thread.join();
            }
        }
    }
}

/// How many threads to use, found by timing ticks.
///
/// On a computer that is busy with other things, each job waits for whichever thread the system has paused, and many threads can be much slower
/// than one. So now and then it tries a few more or fewer, and keeps to whatever took the least time for each creature.
#[derive(Clone, Debug)]
pub struct Pace {
    choices: Vec<usize>,
    /// Which of them is used, and which is being tried out.
    now: usize,
    trying: Option<usize>,
    /// How long ticks took lately, for each creature.
    times: Vec<f64>,
    /// What the current choice came to when it was last timed.
    usual: f64,
    until_trial: usize,
    up_next: bool,
}

const TIMED: usize = 9;
/// Ticks between trials.
const BETWEEN: usize = 250;
/// How much faster another number has to be to change to it. Less may be chance.
const BETTER: f64 = 0.95;

impl Pace {
    pub fn new(most: usize) -> Self {
        let choices: Vec<usize> = [1, 2, 3, 4, 6, 8, 12, 16, 24, 32].into_iter().filter(|n| *n < most).chain([most.max(1)]).collect();
        Pace { choices, now: 0, trying: None, times: vec![], usual: f64::INFINITY, until_trial: 0, up_next: true }
    }

    /// Always the same number.
    pub fn fixed(threads: usize) -> Self {
        Pace { choices: vec![threads], ..Pace::new(1) }
    }

    pub fn threads(&self) -> usize {
        self.choices[self.trying.unwrap_or(self.now)]
    }

    /// Take note of how long a tick took for each creature.
    pub fn note(&mut self, time: f64) {
        if self.choices.len() == 1 {
            return;
        }
        self.times.push(time);
        if self.times.len() < TIMED {
            return;
        }
        self.times.sort_by(f64::total_cmp);
        let typical = self.times[TIMED / 2];
        self.times.clear();
        if let Some(tried) = self.trying.take() {
            if typical < self.usual * BETTER {
                (self.now, self.usual, self.until_trial) = (tried, typical, 0); // and see whether going on that way is better still
            } else {
                self.up_next = !self.up_next;
                self.until_trial = BETWEEN;
            }
            return;
        }
        let slowed = typical > self.usual * 1.5;
        self.usual = typical;
        self.until_trial = self.until_trial.saturating_sub(TIMED);
        if slowed || self.until_trial == 0 {
            // If it has slowed down all of a sudden, something else wants the cores.
            let up = self.up_next && !slowed;
            let next = if up { self.now + 1 } else { self.now.wrapping_sub(1) };
            if next < self.choices.len() {
                self.trying = Some(next);
            } else {
                (self.up_next, self.until_trial) = (!self.up_next, BETWEEN);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_part_is_done_once_and_in_order() {
        for threads in [1, 2, 5] {
            let pool = Pool::new(threads);
            for round in 0..2000 {
                let mut list: Vec<usize> = (0..round % 97).collect();
                let sums = pool.chunks_mut(threads, &mut list, 7, |from, chunk| {
                    chunk.iter_mut().for_each(|v| *v += round);
                    from + chunk.iter().sum::<usize>()
                });
                assert!(list.iter().enumerate().all(|(n, v)| *v == n + round));
                assert_eq!(sums, pool.chunks(threads, &list, 7, |from, chunk| from + chunk.iter().sum::<usize>()));
                assert_eq!(sums.len(), list.len().div_ceil(7));
            }
        }
    }

    #[test]
    fn it_wakes_up_again() {
        let pool = Pool::new(3);
        for _ in 0..20 {
            thread::sleep(std::time::Duration::from_millis(3));
            assert_eq!(pool.chunks(3, &[1; 50], 1, |_, one| one[0]).len(), 50);
        }
    }

    #[test]
    fn a_panic_comes_through_and_leaves_it_working() {
        let pool = Pool::new(4);
        let list: Vec<usize> = (0..100).collect();
        for _ in 0..50 {
            let broken = catch_unwind(AssertUnwindSafe(|| pool.chunks(4, &list, 1, |n, _| assert!(n != 60, "sixty"))));
            assert!(broken.is_err());
            assert_eq!(pool.chunks(4, &list, 1, |n, _| n), list);
        }
    }

    #[test]
    fn it_settles_on_the_fastest_number() {
        // (how long a tick takes with this many threads, the best number)
        let quiet = |n: usize| 1.0 / n.min(6) as f64 + 0.02 * n as f64;
        let busy = |n: usize| n as f64;
        let mut pace = Pace::new(10);
        let mut run = |time: &dyn Fn(usize) -> f64| {
            let mut used = [0; 11];
            for tick in 0..6000 {
                let n = pace.threads();
                used[n] += (tick > 2000) as usize;
                pace.note(time(n));
            }
            (0..11).max_by_key(|n| used[*n]).unwrap()
        };
        assert_eq!(run(&quiet), 6);
        assert_eq!(run(&busy), 1);
        assert_eq!(run(&quiet), 6);
    }
}
