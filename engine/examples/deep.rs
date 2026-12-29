//! How long it takes to get deep into a new medium world on all cores: `cargo run --release --example deep -- SEED TICKS`.
use engine::rules::Rules;
use engine::settings::Settings;
use engine::world::World;
use std::time::Instant;

fn main() {
    let args: Vec<u64> = std::env::args().skip(1).map(|a| a.parse().expect("a number")).collect();
    let [seed, ticks] = args[..] else { panic!("SEED TICKS") };
    let rules = Rules::usual();
    let mut w = World::new(Settings { seed, ..rules.usual.clone() }, false, rules);
    w.use_threads(std::thread::available_parallelism().map_or(1, |n| n.get()));
    let (from, mut lap, mut slowest) = (Instant::now(), Instant::now(), 0.0f64);
    while w.tick < ticks as i64 {
        let tick = Instant::now();
        w.step_together();
        slowest = slowest.max(tick.elapsed().as_secs_f64());
        if w.tick % 50_000 == 0 {
            let pace = 50_000.0 / lap.elapsed().as_secs_f64();
            let spent = from.elapsed().as_secs_f64();
            println!(
                "tick {:7}: {:5} alive, {pace:5.0} ticks/s, {spent:4.0} s in all, slowest tick {:.1} ms",
                w.tick,
                w.living.len(),
                slowest * 1e3
            );
            (lap, slowest) = (Instant::now(), 0.0);
        }
    }
}
