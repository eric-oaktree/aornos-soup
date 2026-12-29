//! How fast worlds go on different numbers of threads: `cargo run --release --example pace -- SEED SIZE UNTIL [THREADS...]`. The world is SIZE times
//! as long and as wide as a medium one, and gets timed from the tick UNTIL. 0 threads stands for however many it finds best out of all there are.
use engine::rules::Rules;
use engine::settings::Settings;
use engine::world::World;
use std::time::Instant;

fn main() {
    let args: Vec<f64> = std::env::args().skip(1).map(|a| a.parse().expect("a number")).collect();
    let [seed, size, until, ref threads @ ..] = args[..] else { panic!("SEED SIZE UNTIL [THREADS...]") };
    let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
    let rules = Rules::usual();
    let (width, height) = (rules.usual.width * size, rules.usual.height * size);
    let mut w = World::new(Settings { seed: seed as u64, width, height, ..rules.usual.clone() }, false, rules);
    w.use_threads(cores.min(4));
    (0..until as usize).for_each(|_| w.step_together());
    println!("seed {seed}, {width}x{height}: {} alive at tick {}", w.living.len(), w.tick);
    for threads in threads {
        let mut w = w.clone();
        match *threads as usize {
            0 => w.use_threads(cores),
            n => w.use_exactly(n),
        }
        (0..200).for_each(|_| w.step_together());
        let from = Instant::now();
        (0..2000).for_each(|_| w.step_together());
        println!("{threads:4} threads: {:6.0} ticks/s", 2000.0 / from.elapsed().as_secs_f64());
    }
}
