//! How long it takes to make a child: `cargo run --release --example births`.
use engine::chance::Dice;
use engine::creature::{Design, Form};
use engine::genome::{split, Dna};
use engine::{mating, names, nerves, rules::Rules};
use std::{hint::black_box, time::Instant};

fn main() {
    let rules = Rules::usual();
    let mut dnas: Vec<Dna> = vec![];
    for start in [&rules.starters.soaker, &rules.starters.plant, &rules.starters.ancestor] {
        let mut dna = split(start);
        for i in 0..100 {
            dna = nerves::inherit(&dna, 1.0, false, &rules, &mut Dice::new(1, i, 0, 0));
            dnas.push(dna.clone());
        }
    }
    let genes = dnas.iter().map(Vec::len).sum::<usize>() as f64 / dnas.len() as f64;
    println!("{} parents with {genes:.0} genes each", dnas.len());
    let time = |what: &str, work: &dyn Fn(&Dna, &mut Dice)| {
        let (from, rounds) = (Instant::now(), 100);
        for round in 0..rounds {
            dnas.iter().enumerate().for_each(|(i, dna)| work(dna, &mut Dice::new(2, round, i as u64, 0)));
        }
        println!("{what}: {:.1} microseconds", from.elapsed().as_secs_f64() * 1e6 / (rounds as usize * dnas.len()) as f64);
    };
    let designs: Vec<Design> = dnas.iter().map(|d| Design::new(d.clone(), &rules)).collect();
    time("DNA from two parents", &|dna, rng| {
        black_box(nerves::inherit(&mating::mix(dna, dna, &rules, rng), 1.0, false, &rules, rng));
    });
    time("what the DNA makes", &|dna, _| {
        black_box(Design::new(dna.clone(), &rules));
    });
    let at = std::cell::Cell::new(0);
    time("a body at one size", &|_, _| {
        at.set((at.get() + 1) % designs.len());
        black_box(Form::new(&designs[at.get()], 0.5, &rules));
    });
    time("a name", &|_, _| {
        at.set((at.get() + 1) % designs.len());
        black_box(names::name(&designs[at.get()]));
    });
}
