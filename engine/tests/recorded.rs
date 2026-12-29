//! Checks that DNA still makes what it made before: bodies, abilities, nerves, children and names. The first recording was made when all of this was the
//! same as in 0.1, which was in Python.
//!
//! After changing a rule on purpose, record again with `RECORD=1 cargo test --test recorded`, and look at what differs before committing it.
use engine::body::{Kind, KINDS, MARKINGS, SECRETIONS, SIDES};
use engine::chance::{Chance, Dice};
use engine::creature::{Design, Form};
use engine::genome::{mutability, split, Dna, FIELDS};
use engine::nerves::{first_wires, inherit, Nerves, ACTIONS, ACTIVATIONS, FEELS, SENSES, SLOTS};
use engine::partmap::REGION_ORDER;
use engine::rules::Rules;
use engine::{mating, names};
use serde_json::{json, Value};
use std::collections::HashSet;

const PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/recorded.json");

/// The order of these gives DNA its meaning, so a new one can't go just anywhere.
fn lists() -> Value {
    let feels = FEELS.iter().map(|(kind, senses)| json!([KINDS[*kind as usize], senses.iter().map(|s| SENSES[*s]).collect::<Vec<_>>()]));
    json!({
        "fields": FIELDS, "kinds": KINDS.to_vec(), "sides": SIDES, "secretions": SECRETIONS, "senses": SENSES.to_vec(), "actions": ACTIONS,
        "regions": REGION_ORDER.iter().map(|k| KINDS[*k as usize]).collect::<Vec<_>>(),
        "markings": MARKINGS.map(|m| m.map(|m| m.name())),
        "activations": ACTIVATIONS.map(|a| format!("{a:?}")),
        "feels": feels.collect::<Vec<_>>(),
        "prefixes": names::PREFIXES.iter().map(|p| p.0).collect::<Vec<_>>(),
        "stems": names::ORGANS.iter().map(|(kind, stem)| json!([KINDS[*kind as usize], stem])).collect::<Vec<_>>(),
        "varieties": names::VARIETIES.to_vec(),
    })
}

fn body(dna: &Dna, rules: &Rules) -> Value {
    let c = Design::new(dna.clone(), rules);
    let parts =
        c.parts.iter().map(|p| json!([KINDS[p.kind as usize], p.x, p.y, p.angle, p.length, p.width, p.hue, p.side, p.gene, p.marking]));
    let sizes = [0.4, 1.0].map(|size| {
        let f = Form::new(&c, size, rules);
        let mouths = f.layout.mouths.iter().map(|m| [m.x, m.y, m.gape, m.share, m.points]);
        json!({
            "size": size, "scale": f.scale, "radius": f.radius, "build_cost": f.build_cost, "upkeep": f.upkeep, "leaf_upkeep": f.leaf_upkeep,
            "is_plant": f.is_plant, "vitals": f.vitals, "mouths": mouths.collect::<Vec<_>>(), "stings": f.layout.stings, "threads": f.layout.threads,
            "span": f.layout.span, "sees": f.sight.farthest,
            "sees_around": (0..360).step_by(45).map(|d| f.sight.reach(c.color, d)).collect::<Vec<_>>(),
        })
    });
    json!({
        "name": names::name(&c), "variety": names::variety(c.hue), "marking": c.marking.map(|m| m.name()), "parts": parts.collect::<Vec<_>>(),
        "mutability": mutability(&c.dna), "spacing": c.spacing, "seed_range": c.seed_range, "years": c.years, "longevity": c.longevity,
        "appetite": c.appetite, "thirst": c.thirst, "tiny": c.tiny, "adult_cost": c.adult_cost, "breed_at": c.breed_at, "can_act": c.can_act,
        "simple": c.simple, "hue": c.hue, "color": c.color, "sizes": sizes,
    })
}

fn mind(dna: &Dna, dice: &mut Dice, rules: &Rules) -> Value {
    let nerves = Nerves::new(dna, rules);
    let mut memory = [0.0; SLOTS];
    let thoughts: Vec<Value> = (0..3)
        .map(|_| {
            let d = nerves.think(&std::array::from_fn(|_| dice.unit()), &mut memory);
            json!([d.turn, d.go, d.tumble, d.bite, d.bite_family, d.feed_young, d.defend, d.call, d.click, memory.to_vec()])
        })
        .collect();
    json!({
        "neurons": nerves.neurons.iter().map(|n| json!([n.slot, n.bias, format!("{:?}", n.activation)])).collect::<Vec<_>>(),
        "wires": nerves.wires.iter().map(|w| json!([w.0, w.1, w.2])).collect::<Vec<_>>(),
        "cost": nerves.cost, "bites": nerves.bites, "touches": nerves.touches, "steers": nerves.steers, "thoughts": thoughts,
    })
}

/// A child of each creature with the next, or with a relative, as most have in a world.
fn birth(n: usize, dnas: &[Dna], rules: &Rules) -> Value {
    let mut dice = Dice::new(3, n as u64, 0, 0);
    let mine = &dnas[n];
    let theirs = if n % 2 == 0 { inherit(mine, 2.0, false, rules, &mut dice) } else { dnas[(n + 1) % dnas.len()].clone() };
    let alike = mating::likeness(mine, &theirs, rules);
    let mixed = mating::mix(mine, &theirs, rules, &mut dice);
    let child = inherit(&mixed, [0.45, 1.0, 2.0][n % 3], n % 4 == 0, rules, &mut dice);
    let wired = first_wires(&child, 3, rules, &mut dice);
    let new: Vec<_> = wired.iter().filter(|g| !child.contains(g)).collect();
    json!({"likeness": alike, "chance": mating::chance(alike, rules), "mixed": mixed, "child": child, "first_wires": new})
}

/// What a family is called as it splits into species.
fn naming(start: &[f64], n: u64, rules: &Rules) -> Value {
    let (mut species, mut family) = (names::Species::default(), vec![(split(start), None::<String>)]);
    for i in 0..80 {
        let mut dice = Dice::new(4, n, i, 0);
        let parent = family.len() - 1 - dice.below(family.len().min(12));
        let (dna, called) = &family[parent];
        let dna = inherit(dna, 1.0, false, rules, &mut dice);
        let name = species.classify(&Design::new(dna.clone(), rules), called.as_deref(), rules);
        family.push((dna, Some(name)));
    }
    json!(family.into_iter().filter_map(|f| f.1).collect::<Vec<_>>())
}

fn everything(dnas: &[Dna], rules: &Rules) -> Value {
    let creature = |(n, dna): (usize, &Dna)| json!({"dna": dna, "body": body(dna, rules), "mind": mind(dna, &mut Dice::new(2, n as u64, 0, 0), rules), "birth": birth(n, dnas, rules)});
    let s = &rules.starters;
    let starts = [&s.soaker, &s.plant, &s.ancestor];
    let names: Vec<Value> = starts.iter().enumerate().map(|(n, start)| naming(start, n as u64, rules)).collect();
    json!({
        "lists": lists(),
        "names": names,
        "creatures": dnas.iter().enumerate().map(creature).collect::<Vec<_>>(),
    })
}

/// Where two values differ.
fn differences(now: &Value, before: &Value, at: String, found: &mut Vec<String>) {
    match (now, before) {
        (Value::Object(a), Value::Object(b)) if a.keys().eq(b.keys()) => {
            a.iter().for_each(|(k, v)| differences(v, &b[k], format!("{at}/{k}"), found))
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            a.iter().zip(b).enumerate().for_each(|(i, (a, b))| differences(a, b, format!("{at}/{i}"), found))
        }
        _ if now == before => {}
        _ => {
            let short = |v: &Value| v.to_string().chars().take(100).collect::<String>();
            found.push(format!("{at}: {}, but it was {}", short(now), short(before)));
        }
    }
}

#[test]
fn dna_makes_what_it_did() {
    let rules = Rules::usual();
    let before: Value = serde_json::from_slice(&std::fs::read(PATH).unwrap()).unwrap();
    let creatures = before["creatures"].as_array().unwrap();
    let dnas: Vec<Dna> = creatures.iter().map(|c| serde_json::from_value(c["dna"].clone()).unwrap()).collect();

    let mut seen = HashSet::new();
    for dna in &dnas {
        let c = Design::new(dna.clone(), &rules);
        seen.extend(c.parts.iter().map(|p| KINDS[p.kind as usize]));
        seen.extend(c.parts.iter().filter(|p| p.kind == Kind::Gland).map(|p| SECRETIONS[(p.hue * 6.0 + 0.5) as usize % 6]));
        seen.insert(c.marking.map_or("plain", |m| m.name()));
    }
    let markings: HashSet<_> = MARKINGS.iter().map(|m| m.map_or("plain", |m| m.name())).collect();
    assert_eq!(
        seen.len(),
        KINDS.len() + SECRETIONS.len() + markings.len(),
        "no creature has some of the parts, glands or markings. They have {seen:?}"
    );

    // By way of text, as numbers without a fraction may be read back as another sort.
    let now: Value = serde_json::from_str(&everything(&dnas, &rules).to_string()).unwrap();
    if std::env::var_os("RECORD").is_some() {
        let lines = |v: &Value| v.as_array().unwrap().iter().map(Value::to_string).collect::<Vec<_>>().join(",\n");
        let text = format!(
            "{{\"lists\":{},\n\"names\":[\n{}],\n\"creatures\":[\n{}]}}\n",
            now["lists"],
            lines(&now["names"]),
            lines(&now["creatures"])
        );
        std::fs::write(PATH, text).unwrap();
        return;
    }
    let mut found = vec![];
    differences(&now, &before, String::new(), &mut found);
    assert!(
        found.is_empty(),
        "{} differences. If they are meant to be, see the top of this file. The first are:\n{}",
        found.len(),
        found[..found.len().min(15)].join("\n")
    );
}
