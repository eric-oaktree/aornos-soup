//! Runs worlds both ways, with creatures taking turns and with all acting at once, and writes down how each gets on:
//! `cargo run --release --example compare -- TICKS FIRST_SEED LAST_SEED [THREADS] > worlds.jsonl`, then `python3 compare.py worlds.jsonl`.
//!
//! Both start from the same maps and each creature throws dice of its own, so all that differs is the tick.
use engine::body::Kind;
use engine::creature::kinds;
use engine::living::{Role, Thing};
use engine::rules::Rules;
use engine::settings::Settings;
use engine::world::World;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

/// Ticks from one line to the next.
const EVERY: i64 = 500;

fn run(seed: u64, together: bool, ticks: i64) {
    let rules = Rules::usual();
    let settings = Settings { seed, ..rules.usual.clone() };
    let mut w = World::new(settings, false, rules);
    w.own_dice = true;
    let from = Instant::now();
    while w.tick < ticks {
        if together {
            w.step_together();
        } else {
            w.step();
        }
        if w.tick % EVERY != 0 {
            continue;
        }
        let cs: Vec<_> = w.living.iter().map(|i| &w.bodies[*i]).collect();
        let roles = |role: Role| cs.iter().filter(|c| c.role(&w.rules) == role).count();
        let with = |kind: Kind| cs.iter().filter(|c| kinds(&c.design.plan).has(kind)).count();
        let sum = |of: fn(&engine::living::Creature) -> f64| cs.iter().map(|c| of(c)).sum::<f64>() / cs.len().max(1) as f64;
        let line = serde_json::json!({
            "seed": seed, "together": together, "tick": w.tick, "alive": cs.len(), "births": w.births, "paired": w.paired,
            "plant": roles(Role::Plant), "mixed": roles(Role::Mixed), "grazer": roles(Role::Grazer), "hunter": roles(Role::Hunter),
            "scavenger": roles(Role::Scavenger), "soaker": roles(Role::Soaker), "fruiter": roles(Role::Fruiter),
            "eyes": with(Kind::Eye), "mouths": with(Kind::Mouth), "tentacles": with(Kind::Tentacle), "threads": with(Kind::Threads),
            "thinkers": cs.iter().filter(|c| c.design.can_act && !c.design.simple).count(),
            "remains": w.remains.len(), "genes": sum(|c| c.design.dna.len() as f64), "mass": sum(|c| c.mass()),
            "energy": sum(|c| c.energy / c.form.build_cost), "health": sum(|c| c.health / c.vitals().health),
            "seconds": from.elapsed().as_secs_f64(),
        });
        println!("{line}");
        if cs.is_empty() {
            break;
        }
    }
}

fn main() {
    let args: Vec<u64> = std::env::args().skip(1).map(|a| a.parse().expect("a number")).collect();
    let [ticks, first, last, ..] = args[..] else { panic!("TICKS FIRST_SEED LAST_SEED [THREADS]") };
    let next = AtomicU64::new(0);
    let work = || loop {
        let n = next.fetch_add(1, Ordering::Relaxed);
        if n >= (last - first + 1) * 2 {
            break;
        }
        run(first + n / 2, n % 2 == 1, ticks as i64);
    };
    std::thread::scope(|s| (0..args.get(3).copied().unwrap_or(1)).for_each(|_| _ = s.spawn(work)));
}
