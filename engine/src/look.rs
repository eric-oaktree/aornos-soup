//! Every value in a world that can change, by the names that `trace.py` gives them, to compare worlds with.
use crate::living::{Creature, Link, Mark, Remains, Thing};
use crate::world::World;
use std::collections::HashMap;

pub fn look(w: &World) -> Vec<(&'static str, Vec<f64>)> {
    let cs: Vec<&Creature> = w.living.iter().map(|i| &w.bodies[*i]).collect();
    let mut found: Vec<(&'static str, Vec<f64>)> = vec![];
    let yes = |b: bool| b as u8 as f64;
    let mut one = |name, of: &dyn Fn(&Creature) -> f64| found.push((name, cs.iter().map(|c| of(c)).collect()));
    one("id", &|c| c.id as f64);
    one("x", &|c| c.x);
    one("y", &|c| c.y);
    one("facing", &|c| c.facing);
    one("generation", &|c| c.generation as f64);
    one("age", &|c| c.age as f64);
    one("children", &|c| c.children as f64);
    one("lost", &|c| c.lost);
    one("leafy_line", &|c| yes(c.leafy_line));
    one("first_leaf", &|c| yes(c.first_leaf));
    one("held", &|c| yes(c.held));
    one("clinging", &|c| yes(c.clinging));
    one("grows_at", &|c| c.grows_at as f64);
    one("dormant", &|c| yes(c.dormant));
    one("activity", &|c| c.activity);
    one("rest_until", &|c| c.rest_until as f64);
    one("energy_then", &|c| c.energy_then);
    one("earned", &|c| c.earned);
    one("income", &|c| c.income);
    one("usual_income", &|c| c.usual_income);
    one("last_moved", &|c| c.last_moved as f64);
    one("water", &|c| c.water);
    one("last_smell", &|c| c.last_smell);
    one("fed", &|c| c.fed);
    one("strain", &|c| c.strain);
    one("pace", &|c| c.pace);
    one("calling", &|c| yes(c.calling));
    one("clicking", &|c| yes(c.clicking));
    one("choking", &|c| c.choking);
    one("bitten_at", &|c| c.bitten_at as f64);
    one("health", &|c| c.health);
    one("last_health", &|c| c.last_health);
    one("ache", &|c| c.ache);
    one("ordeal", &|c| c.ordeal);
    one("energy", &|c| c.energy);
    one("lifespan", &|c| c.lifespan);
    one("next_breeding", &|c| c.next_breeding as f64);
    one("bleeding", &|c| c.bleeding);
    one("venom", &|c| c.venom);
    one("seized", &|c| c.seized);
    one("ripe", &|c| c.ripe);
    one("carried_at", &|c| c.carried_at as f64);
    one("worn", &|c| c.worn);
    one("reeling", &|c| c.reeling);
    one("size", &|c| c.form.size);
    one("radius", &|c| c.form.radius);
    one("upkeep", &|c| c.form.upkeep);
    one("build_cost", &|c| c.form.build_cost);
    found.push(("eaten", cs.iter().flat_map(|c| c.eaten).collect()));
    found.push(("memory", cs.iter().flat_map(|c| c.memory).collect()));
    let ids = |links: &[Link]| links.iter().map(|l| l.id as f64).collect::<Vec<_>>();
    let plain = |ids: &[u64]| ids.iter().map(|id| *id as f64).collect::<Vec<_>>();
    let kin = |c: &&Creature| {
        [plain(&c.parentage), vec![-1.0], ids(&c.parents), vec![-2.0], ids(&c.young), vec![-3.0], plain(&c.wounded_by), vec![-4.0]].concat()
    };
    found.push(("kin", cs.iter().flat_map(kin).collect()));
    // What is gone by now counts as nobody. The dead go by their places, below zero.
    let graves: HashMap<u64, f64> = w.remains.iter().enumerate().map(|(i, r)| (r.id, -1.0 - i as f64)).collect();
    let alive = |link: Link| Some(&w.bodies[link.slot]).filter(|c| c.id == link.id && c.alive()).map(|c| c.id as f64);
    let who = |mark: Mark| match mark {
        Mark::Living(link) => alive(link),
        Mark::Dead(id) => graves.get(&id).copied(),
    };
    let minded = |(mark, seen): (Option<Mark>, i64)| mark.and_then(who).map_or([0.0, 0.0], |who| [who, seen as f64]);
    found.push(("minding", cs.iter().flat_map(|c| c.minding).flat_map(minded).collect()));
    let bored = |c: &&Creature| {
        let known = c.bored.iter().filter_map(|(mark, until)| who(*mark).map(|who| [who, *until as f64]));
        known.flatten().chain([0.0]).collect::<Vec<_>>()
    };
    found.push(("bored", cs.iter().flat_map(bored).collect()));
    found.push(("carrier", cs.iter().map(|c| c.carrier.and_then(alive).unwrap_or(0.0)).collect()));
    found.push(("newborn dna", cs.iter().filter(|c| c.age == 0).flat_map(|c| c.design.dna.concat()).collect()));
    found.push(("species", cs.iter().flat_map(|c| c.species.bytes().map(f64::from)).collect()));
    found.push(("role", cs.iter().map(|c| c.role(&w.rules) as u8 as f64).collect()));

    let mut one = |name, of: &dyn Fn(&Remains) -> f64| found.push((name, w.remains.iter().map(of).collect()));
    one("dead x", &|r| r.x);
    one("dead y", &|r| r.y);
    one("dead facing", &|r| r.facing);
    one("dead radius", &|r| r.radius);
    one("dead hue", &|r| r.hue);
    one("dead is_plant", &|r| yes(r.is_plant));
    one("dead build_cost", &|r| r.build_cost);
    one("dead energy", &|r| r.energy);
    one("dead health", &|r| r.health);
    one("dead lost", &|r| r.lost);
    one("dead mass", &|r| r.mass);
    one("dead leafiness", &|r| r.leafiness);
    one("dead green", &|r| r.green);
    one("dead woody", &|r| r.woody);
    one("dead full health", &|r| r.full_health);
    found.push(("hunters", w.remains.iter().flat_map(|r| [plain(&r.hunters), vec![-1.0]].concat()).collect()));
    let t = &w.terrain;
    for (name, values) in [("depth", &t.depth), ("fertility", &t.fertility), ("moisture", &t.moisture), ("broth", &t.broth)] {
        found.push((name, values.clone()));
    }
    found.push(("storms", t.storms.iter().flat_map(|s| [s.x, s.y, s.radius, s.left]).collect()));
    found.push(("blooms", t.blooms.iter().flat_map(|b| [b.x, b.y, b.radius, b.across, b.down, b.age, b.lasts]).collect()));
    found.push(("pools", t.pools.iter().flat_map(|b| [b.x, b.y, b.radius, b.across, b.down, b.age, b.lasts]).collect()));
    found.push(("swarms", t.swarms.iter().flat_map(|s| [s.x, s.y, s.way]).collect()));
    found.push(("vents", t.vents.iter().flat_map(|v| [v.x, v.y, v.way]).collect()));
    found.push(("wells", t.wells.iter().map(|i| *i as f64).collect()));
    found.push((
        "wear",
        (w.wear.iter().enumerate()).flat_map(|(i, patch)| patch.values().flat_map(move |worn| [i as f64, *worn])).collect(),
    ));
    found.push(("world", vec![w.tick as f64, w.births as f64, w.paired as f64, yes(w.lit), w.light_found.unwrap_or(0) as f64]));
    found.push(("fossils", w.fossils.iter().flat_map(|f| f.species.bytes().map(f64::from)).collect()));
    found.push(("dice", w.rng.state()));
    found.push(("museum dice", w.museum_rng.state()));
    found
}

/// CRC-32 of the bits, as Python's `zlib` works it out. A 0 below zero counts as any other.
pub fn fingerprint(values: &[f64]) -> u32 {
    let mut crc = !0u32;
    for byte in values.iter().flat_map(|v| (v + 0.0).to_le_bytes()) {
        crc = TABLE[((crc ^ byte as u32) & 255) as usize] ^ (crc >> 8);
    }
    !crc
}

const TABLE: [u32; 256] = {
    let (mut table, mut i) = ([0u32; 256], 0);
    while i < 256 {
        let (mut v, mut bit) = (i as u32, 0);
        while bit < 8 {
            v = if v & 1 == 1 { 0xEDB8_8320 ^ (v >> 1) } else { v >> 1 };
            bit += 1;
        }
        table[i] = v;
        i += 1;
    }
    table
};
