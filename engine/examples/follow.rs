//! Does again in Rust what `trace.py` wrote down in Python, and says where they first differ:
//! `cargo run --release --features system-maths --example follow -- TRACE...`
use engine::look::{fingerprint, look};
use engine::rules::Rules;
use engine::world::World;
use serde_json::Value;
use std::fs::File;
use std::io::{BufRead, BufReader};
use std::process::ExitCode;
use std::time::{Duration, Instant};

fn follow(path: &str) -> Result<String, String> {
    let mut lines = BufReader::new(File::open(path).map_err(|e| e.to_string())?).lines();
    let mut line = || lines.next().map(|l| serde_json::from_str::<Value>(&l.expect("text")).expect("JSON"));
    let start = line().ok_or("it is empty")?;
    let mut w = match start["save"].as_str() {
        Some(save) => engine::saves::read(save, Rules::usual()).map_err(|e| e.to_string())?,
        None => World::new(serde_json::from_value(start["settings"].clone()).map_err(|e| e.to_string())?, false, Rules::usual()),
    };
    let names: Vec<&str> = start["names"].as_array().unwrap().iter().map(|n| n.as_str().unwrap()).collect();
    assert_eq!(names, look(&w).iter().map(|s| s.0).collect::<Vec<_>>());
    if let Some(ground) = start["ground"].as_u64() {
        let t = &w.terrain;
        if fingerprint(&[&t.depth[..], &t.fertility, &t.moisture, &t.broth].concat()) as u64 != ground {
            return Err("the ground differs from the start".into());
        }
    }
    let (mut ticks, mut compared, mut spent, first) = (0, 0, Duration::ZERO, w.tick);
    while let Some(python) = line() {
        let from = Instant::now();
        w.step();
        spent += from.elapsed();
        let seen = look(&w);
        let prints = python["prints"].as_array().unwrap();
        let differ = |(k, (_, values)): &(usize, &(&str, Vec<f64>))| fingerprint(values) as u64 != prints[*k].as_u64().unwrap();
        let wrong: Vec<_> = seen.iter().enumerate().filter(differ).collect();
        if !wrong.is_empty() {
            let mut report = format!("tick {}, {} alive, in Python {}:", w.tick, w.living.len(), python["alive"]);
            for (_, (name, values)) in wrong {
                report += &format!(" {name}");
                let Some(theirs) = python["values"][*name].as_array() else { continue };
                let number = |v: &Value| v.as_f64().unwrap_or(v.as_bool().unwrap_or(false) as u8 as f64);
                let off: Vec<_> = values.iter().zip(theirs).enumerate().filter(|(_, (a, b))| **a != number(b)).collect();
                report += &format!(" ({} of {}, in Python {})", off.len(), values.len(), theirs.len());
                off.iter().take(3).for_each(|(i, (a, b))| report += &format!("\n    {i}: {a:?}, in Python {b}"));
                report += "\n ";
            }
            return Err(report);
        }
        ticks += 1;
        compared += seen.iter().map(|s| s.1.len()).sum::<usize>();
    }
    let pace = ticks as f64 / spent.as_secs_f64();
    Ok(format!("{ticks} ticks from {first} agree in all {compared} values, {} alive at the end, {pace:.0} ticks/s", w.living.len()))
}

fn main() -> ExitCode {
    let mut failed = false;
    for path in std::env::args().skip(1) {
        let name = path.rsplit('/').next().unwrap_or(&path);
        match follow(&path) {
            Ok(told) => println!("{name}: {told}"),
            Err(told) => {
                println!("{name} DIFFERS. {told}");
                failed = true;
            }
        }
    }
    ExitCode::from(failed as u8)
}
