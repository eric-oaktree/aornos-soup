//! Threads that wait for the next tick by spinning, as waking a sleeping one can take longer than the tick's work.
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::*};
use std::sync::Arc;

struct Shared {
    epoch: AtomicUsize,
    next: AtomicUsize,
    busy: AtomicUsize,
    stop: AtomicBool,
    job: std::cell::UnsafeCell<(Option<&'static (dyn Fn(usize) + Sync)>, usize)>,
}
// `job` is only written while no worker is between seeing a new epoch and leaving `busy`.
unsafe impl Sync for Shared {}
unsafe impl Send for Shared {}

pub struct Pool { shared: Arc<Shared>, threads: Vec<std::thread::JoinHandle<()>> }

fn work(shared: &Shared) {
    let (job, count) = unsafe { *shared.job.get() };
    let job = job.unwrap();
    loop {
        let i = shared.next.fetch_add(1, Relaxed);
        if i >= count { break }
        job(i);
    }
}

impl Pool {
    pub fn new(threads: usize) -> Self {
        let shared = Arc::new(Shared { epoch: 0.into(), next: 0.into(), busy: 0.into(), stop: false.into(), job: (None, 0).into() });
        let threads = (1..threads).map(|_| {
            let shared = shared.clone();
            std::thread::spawn(move || {
                let mut seen = 0;
                loop {
                    let mut spins = 0u32;
                    while shared.epoch.load(Acquire) == seen {
                        spins += 1;
                        if spins < 20_000 { std::hint::spin_loop() } else { std::thread::yield_now() }
                    }
                    seen += 1;
                    if shared.stop.load(Relaxed) { return }
                    work(&shared);
                    shared.busy.fetch_sub(1, Release);
                }
            })
        }).collect();
        Pool { shared, threads }
    }

    /// Call `job` with every number below `count`, on whichever threads are free, and wait for all of them.
    pub fn run(&self, count: usize, job: &(dyn Fn(usize) + Sync)) {
        if self.threads.is_empty() { return (0..count).for_each(job) }
        let s = &*self.shared;
        // The borrow outlives its use, as this waits for every worker before it returns.
        let job: &'static (dyn Fn(usize) + Sync) = unsafe { std::mem::transmute(job) };
        unsafe { *s.job.get() = (Some(job), count) };
        s.next.store(0, Relaxed);
        s.busy.store(self.threads.len(), Relaxed);
        s.epoch.fetch_add(1, Release);
        work(s);
        while s.busy.load(Acquire) > 0 { std::hint::spin_loop() }
    }
}
impl Drop for Pool {
    fn drop(&mut self) {
        self.shared.stop.store(true, Relaxed);
        self.shared.epoch.fetch_add(1, Release);
        for t in self.threads.drain(..) { t.join().unwrap() }
    }
}
