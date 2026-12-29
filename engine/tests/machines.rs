//! Everything must come out the same on every machine, to the last bit.
#![cfg(not(feature = "system-maths"))]
use engine::chance::{Chance, Dice};
use engine::creature::{Design, Form};
use engine::genome::{split, Dna};
use engine::look::{fingerprint, look};
use engine::nerves::{inherit, SENSES, SLOTS};
use engine::rules::Rules;
use engine::settings::{Settings, Start};
use engine::world::World;

#[test]
fn every_machine_agrees() {
    let rules = Rules::usual();
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut add = |v: f64| hash = (hash ^ v.to_bits()).wrapping_mul(0x0100_0000_01b3);
    let s = &rules.starters;
    for (n, start) in [&s.soaker, &s.plant, &s.ancestor, &s.fish, &s.hunter].into_iter().enumerate() {
        let mut dna: Dna = split(start);
        for generation in 0..300 {
            let mut rng = Dice::new(1, generation, n as u64, 0);
            dna = inherit(&dna, 1.0, rng.unit() < 0.2, &rules, &mut rng);
            let c = Design::new(dna.clone(), &rules);
            let form = Form::new(&c, 0.5, &rules);
            let mut memory = [0.0; SLOTS];
            let senses: [f64; SENSES.len()] = std::array::from_fn(|_| rng.bell());
            let d = c.nerves.think(&senses, &mut memory);
            let v = form.vitals;
            c.dna.iter().flatten().chain(&memory).for_each(|v| add(*v));
            [d.turn, d.go, d.tumble, form.upkeep, form.radius, v.soak, v.swim, v.speed, v.vision_range, v.fussy]
                .into_iter()
                .for_each(&mut add);
            form.sight.farthest.into_iter().for_each(&mut add);
        }
    }
    // This changes with the rules or the dice, and then the new one goes here. It must not differ between machines.
    assert_eq!(format!("{hash:016x}"), "443c215ba81753a4");
}

#[test]
fn every_machine_agrees_on_worlds() {
    let prints = [Start::Origins, Start::Classic].map(|start| {
        let rules = Rules::usual();
        let settings = Settings { seed: 7, start, ..rules.usual.clone() };
        let mut w = World::new(settings, false, rules);
        (0..400).for_each(|_| w.step());
        let all: Vec<f64> = look(&w).into_iter().flat_map(|seen| seen.1).collect();
        fingerprint(&all)
    });
    assert_eq!(prints, [1105952094, 1176312166]);
}

#[test]
fn every_machine_agrees_when_all_act_at_once() {
    let prints = [Start::Origins, Start::Classic].map(|start| {
        let rules = Rules::usual();
        let settings = Settings { seed: 7, start, ..rules.usual.clone() };
        let mut w = World::new(settings, false, rules);
        (0..400).for_each(|_| w.step_together());
        let all: Vec<f64> = look(&w).into_iter().flat_map(|seen| seen.1).collect();
        fingerprint(&all)
    });
    assert_eq!(prints, [3253754750, 1807058637]);
}
