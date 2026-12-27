//! How fast could 0.2.0 be? Runs part of the 0.1 rules on a world exported by export.py.
//!
//!     spike check WORLD.json...
//!     spike time WORLD.json TICKS REPEAT THREADS... [rayon]
mod maths;
mod pool;
mod world;
use rayon::prelude::*;
use std::time::Instant;
use world::{Mode, World};

const MODES: [(&str, Mode); 4] = [("table", Mode::Table), ("arcs", Mode::Arcs), ("reject", Mode::Reject), ("needed", Mode::Needed)];

fn load(path: &str, repeat: usize, mode: Mode) -> World {
    let text = std::fs::read(path).expect("a world written by export.py");
    World::new(world::repeat(serde_json::from_slice(&text).expect("a world written by export.py"), repeat), mode)
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("check") => {
            let mut failed = false;
            for path in &args[1..] {
                for (name, mode) in MODES {
                let mut w = load(path, 1, mode);
                let (compared, wrong, worst, notes) = w.check();
                println!("{} {name}: {compared} values compared, {wrong} wrong, largest gap among the rest {worst:.1e}", w.saved.name);
                notes.iter().for_each(|n| println!("  {n}"));
                failed |= wrong > 0;
                }
            }
            std::process::exit(failed as i32);
        }
        Some("time") => {
            let rayon = args.last().unwrap() == "rayon";
            if rayon { args.pop(); }
            let mode = std::env::var("SENSES").map_or(Mode::Needed, |m| MODES.iter().find(|(n, _)| *n == m).expect("table, arcs, reject or needed").1);
            let (ticks, repeat): (usize, usize) = (args[2].parse().unwrap(), args[3].parse().unwrap());
            for threads in args[4..].iter().map(|t| t.parse::<usize>().unwrap()) {
                let mut w = load(&args[1], repeat, mode);
                let chunk = 32;
                let spin = pool::Pool::new(if rayon { 1 } else { threads });
                let crew = rayon::ThreadPoolBuilder::new().num_threads(if rayon { threads } else { 1 }).build().unwrap();
                let run = |w: &mut World, n: usize| -> Vec<f64> {
                    (0..n).map(|_| {
                        let start = Instant::now();
                        if rayon { w.step(chunk, |count, job| crew.install(|| (0..count).into_par_iter().for_each(job))) }
                        else { w.step(chunk, |count, job| spin.run(count, job)) }
                        start.elapsed().as_secs_f64() * 1e3
                    }).collect()
                };
                run(&mut w, ticks / 4);
                w.spent = [0.0; 3];
                let mut each = run(&mut w, ticks);
                let [sort, live, settle] = w.spent.map(|v| v / ticks as f64);
                let total: f64 = each.iter().sum();
                each.sort_by(f64::total_cmp);
                let print = w.print();
                w.count_looks = true;
                run(&mut w, 20);
                println!("{} x{repeat} {}: {} creatures, {} think | {threads:2} threads: {:6.0} ticks/s, median {:.3} ms, slowest 1% over {:.3} ms (sort {sort:.3}, live {live:.3}, settle {settle:.3}) | {:.0} looks/tick, {} bites, state {print:016x}",
                    w.saved.name, if rayon { "rayon" } else { "spin" }, w.lives.len(), w.thinkers(), ticks as f64 / total * 1e3, each[ticks / 2], each[ticks * 99 / 100],
                    w.looked.load(std::sync::atomic::Ordering::Relaxed) as f64 / 20.0, w.bites());
            }
        }
        _ => { eprintln!("spike check WORLD.json... | spike time WORLD.json TICKS REPEAT THREADS... [rayon]"); std::process::exit(2) }
    }
}
