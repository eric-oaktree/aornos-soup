//! The tick in which everyone acts at once, held against the one in which they take turns.
use engine::chance::Dice;
use engine::living::{Creature, Link, Source, Thing};
use engine::look::look;
use engine::nerves::inherit;
use engine::rules::Rules;
use engine::settings::{Settings, Start};
use engine::world::World;
use std::sync::Arc;

fn world(start: Start, size: f64, ticks: usize) -> World {
    let rules = Rules::usual();
    let settings = Settings { seed: 7, start, width: size, height: size, ..rules.usual.clone() };
    let mut w = World::new(settings, false, rules);
    w.own_dice = true;
    (0..ticks).for_each(|_| w.step());
    w
}

/// A small world full of creatures that no selection has touched, so that every part and way of life there is gets tried.
fn oddities() -> World {
    let mut w = world(Start::Classic, 500.0, 0);
    let rules = w.rules.clone();
    let s = &rules.starters;
    for n in 0..900 {
        let start = [&s.soaker, &s.plant, &s.water_plant, &s.ancestor, &s.fish, &s.hunter][n as usize % 6];
        let mut dna = engine::genome::split(start);
        for generation in 0..n / 12 {
            dna = inherit(&dna, 2.0, true, &rules, &mut Dice::new(5, generation, n, 0));
        }
        let slot = w.add(dna, None);
        let c = &mut w.bodies[slot];
        c.ripe = c.vitals().fruit * rules.creatures.fruit_holds * 0.7;
    }
    // Ties that take a long life to come about: young and parents, some about to part, fresh and old wounds, and seeds being carried.
    let links: Vec<Link> = w.living.iter().map(|slot| Link { slot: *slot, id: w.bodies[*slot].id }).collect();
    let (young_until, memory) = (rules.world.young_until as i64, rules.creatures.attack_memory as i64);
    for (n, link) in links.iter().enumerate() {
        let n = n as i64;
        let other = |k: i64| links[(n + k) as usize % links.len()];
        let c = &mut w.bodies[link.slot];
        c.age = young_until - 1 - n % 9 * 7;
        c.lifespan = c.lifespan.max(young_until as f64 * 2.0);
        c.energy = c.form.build_cost * (0.6 + (n % 5) as f64);
        (c.bitten_by, c.bitten_at) = (Some(other(5)), c.age - memory + n % 4 - 1);
        (c.carrier, c.carried_at, c.next_breeding) = (Some(other(7)), c.age, 0);
        let (parent, near) = (other(6), (c.x, c.y));
        if n % 2 == 0 {
            c.parents.push(parent);
            let p = &mut w.bodies[parent.slot];
            p.young.push(*link);
            ((p.x, p.y), p.age) = ((near.0, near.1), young_until - 1);
        }
        if n % 40 == 0 {
            w.bodies[link.slot].health = 0.0;
        }
    }
    w
}

/// Whether any of its young got energy, which only a parent can give when nobody else acts.
fn fed_young(w: &World, c: &Creature, gained: &impl Fn(&Creature) -> bool) -> bool {
    c.young.iter().any(|child| gained(&w.bodies[child.slot]))
}

/// Let one creature at a time act, and nobody else, for a few ticks of each sort. As there is nobody to act at the same time, both sorts have
/// to come to the same. Only what a parent gives its young may differ a little, if it also eats in that tick: when all act at once, it
/// shares out what it had before that. Returns how many of those tried got something to eat from each `Source`.
fn alone(w: &World, every: usize) -> [usize; 6] {
    let mut w = w.clone();
    // Broth comes at the end of a tick when all act at once, and in the middle when they take turns. So do without.
    Arc::make_mut(&mut w.rules).world.soak = 0.0;
    let (mut fed, mut parents, mut tried) = ([0; 6], 0, 0);
    for id in w.living.iter().step_by(every).map(|i| w.bodies[*i].id) {
        tried += 1;
        let (mut turns, mut together) = (w.clone(), w.clone());
        (turns.only, together.only) = (Some(id), Some(id));
        for tick in 0..4 {
            let had: Vec<(u64, f64)> = turns.living.iter().map(|i| (turns.bodies[*i].id, turns.bodies[*i].energy)).collect();
            let ate = |w: &World| w.bodies.iter().find(|c| c.id == id).map(|c| c.eaten[1..].iter().sum::<f64>());
            let before = ate(&turns);
            turns.step();
            together.step_together();
            let gained = |c: &Creature| had.iter().any(|(k, energy)| *k == c.id && c.energy > *energy);
            if turns.bodies.iter().any(|c| c.id == id && fed_young(&turns, c, &gained)) && ate(&turns) != before {
                parents += 1;
                break;
            }
            for ((name, a), (_, b)) in look(&turns).into_iter().zip(look(&together)) {
                assert_eq!(a.len(), b.len(), "{name} after {id} had its turn for {tick} ticks");
                for (a, b) in a.iter().zip(&b) {
                    // Threads and a mouth on the same remains share them, and the wood is a little different when the mouth goes first.
                    let slack = if name == "dead woody" { 1e-6 } else { 1e-9 };
                    let same = a == b || (a - b).abs() <= slack * a.abs().max(b.abs()).max(1e-3);
                    assert!(same, "{name} after {id} had its turn for {tick} ticks: {a} and {b}");
                }
            }
        }
        let eaten = |w: &World| w.living.iter().map(|i| &w.bodies[*i]).find(|c| c.id == id).map(|c| c.eaten);
        if let (Some(before), Some(after)) = (eaten(&w), eaten(&together)) {
            (0..6).for_each(|k| fed[k] += (after[k] > before[k]) as usize);
        }
    }
    assert!(parents * 10 < tried, "{parents} of {tried} went unchecked");
    fed
}

#[test]
fn alone_it_is_the_same_in_a_ready_made_world() {
    alone(&world(Start::Classic, 700.0, 1500), 1);
}

#[test]
fn alone_it_is_the_same_among_the_first_cells() {
    alone(&world(Start::Origins, 900.0, 4000), 1);
}

#[test]
fn alone_it_is_the_same_for_oddities() {
    let mut w = oddities();
    let mut fed = [0; 6];
    for _ in 0..3 {
        let more = alone(&w, 2);
        (0..6).for_each(|k| fed[k] += more[k]);
        (0..40).for_each(|_| w.step());
    }
    for source in [Source::Light, Source::Plants, Source::Fruit, Source::Animals, Source::Remains] {
        assert!(fed[source as usize] > 0, "nothing lived on {source:?}, so that went untested: {fed:?}");
    }
    assert!(w.remains.iter().any(|r| r.alive()));
}

#[test]
fn threads_change_nothing() {
    for mut w in [world(Start::Classic, 900.0, 300), oddities()] {
        w.step_together();
        let with = |threads: usize| {
            let mut w = w.clone();
            w.use_exactly(threads);
            (0..250).for_each(|_| w.step_together());
            look(&w)
        };
        let one = with(1);
        for threads in [2, 7, 16] {
            assert!(one == with(threads), "{threads} threads make another world");
        }
    }
}
