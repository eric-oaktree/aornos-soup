//! Checks the port against Python, on examples that `uv run engine/export.py` writes. Needed for as long as Python has the rules.
use engine::body::{self, Kind, KINDS, MARKINGS, SECRETIONS, SIDES};
use engine::chance::Chance;
use engine::creature::{kinds, Design, Form};
use engine::genome::{mutability, split, Dna, FIELDS};
use engine::nerves::{first_wires, inherit, Nerves, ACTIONS, ACTIVATIONS, FEELS, SENSES, SLOTS};
use engine::partmap::REGION_ORDER;
use engine::rules::Rules;
use engine::{mating, names};
use serde_json::Value;
use std::collections::HashSet;
use std::sync::LazyLock;

static EXAMPLES: LazyLock<Value> = LazyLock::new(|| {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/examples.json");
    let file = std::fs::read(path).expect("run `uv run engine/export.py` first, which writes the examples");
    serde_json::from_slice(&file).unwrap()
});

/// Counts what it compares, so that a check can't pass by comparing nothing.
#[derive(Default)]
struct Check {
    compared: usize,
    wrong: usize,
    widest: f64,
}

impl Check {
    fn is(&mut self, good: bool, what: impl Fn() -> String) {
        self.compared += 1;
        if !good {
            self.wrong += 1;
            if self.wrong <= 10 {
                println!("{}", what());
            }
        }
    }
    fn near(&mut self, mine: f64, python: &Value, what: impl Fn() -> String) {
        let theirs = match python {
            Value::Bool(b) => *b as u8 as f64,
            v => v.as_f64().unwrap_or(f64::NAN),
        };
        let gap = (mine - theirs).abs() / theirs.abs().max(1.0);
        let near = if cfg!(feature = "system-maths") { gap == 0.0 } else { gap < 1e-11 };
        if near {
            self.widest = self.widest.max(gap);
        }
        self.is(near, || format!("{}: {mine}, in Python {theirs}", what()));
    }
    fn all(&mut self, mine: &[f64], python: &Value, what: impl Fn() -> String) {
        let theirs = python.as_array().unwrap();
        self.is(mine.len() == theirs.len(), || format!("{}: {} of them, in Python {}", what(), mine.len(), theirs.len()));
        mine.iter().zip(theirs).enumerate().for_each(|(i, (a, b))| self.near(*a, b, || format!("{} {i}", what())));
    }
    fn done(self, what: &str, least: usize) {
        println!("{what}: {} values compared, {} wrong, widest gap among the rest {:.1e}", self.compared, self.wrong, self.widest);
        assert_eq!(self.wrong, 0);
        assert!(self.compared >= least, "only {} values compared", self.compared);
    }
}

fn list(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap()
}
fn numbers(v: &Value) -> Vec<f64> {
    list(v).iter().map(|v| v.as_f64().unwrap()).collect()
}
fn dna(v: &Value) -> Dna {
    split(&numbers(v))
}

#[test]
fn lists_are_in_the_same_order() {
    let lists = &EXAMPLES["lists"];
    let same = |name: &str, mine: Vec<&str>| assert_eq!(lists[name], serde_json::json!(mine), "{name}");
    same("fields", FIELDS.to_vec());
    same("kinds", KINDS.to_vec());
    same("sides", SIDES.to_vec());
    same("region_order", REGION_ORDER.iter().map(|k| KINDS[*k as usize]).collect());
    same("secretions", SECRETIONS.to_vec());
    same("senses", SENSES.to_vec());
    same("actions", ACTIONS.to_vec());
    same("prefixes", names::PREFIXES.iter().map(|p| p.0).collect());
    same("varieties", names::VARIETIES.to_vec());
    assert_eq!(lists["markings"], serde_json::json!(MARKINGS.map(|m| m.map(|m| m.name()))));
    assert_eq!(lists["activations"], serde_json::json!(ACTIVATIONS.map(|a| format!("{a:?}").to_lowercase())));
    let organs = lists["organs"].as_object().unwrap();
    assert_eq!(organs.len(), names::ORGANS.len());
    names::ORGANS.iter().for_each(|(kind, stem)| assert_eq!(organs[KINDS[*kind as usize]], *stem));
    let feels = lists["feels"].as_object().unwrap();
    assert_eq!(feels.len(), FEELS.len());
    for (kind, senses) in FEELS {
        assert_eq!(feels[KINDS[kind as usize]], serde_json::json!(senses.iter().map(|s| SENSES[*s]).collect::<Vec<_>>()));
    }
}

#[test]
fn bodies_are_the_same() {
    let (rules, mut check) = (Rules::usual(), Check::default());
    let mut seen = HashSet::new();
    for (n, was) in list(&EXAMPLES["creatures"]).iter().enumerate() {
        let c = Design::new(dna(&was["dna"]), &rules);
        let parts: Vec<f64> = (c.parts.iter())
            .flat_map(|p| [p.kind as u8 as f64, p.x, p.y, p.angle, p.length, p.width, p.hue, p.side as f64, p.gene as f64, p.marking])
            .collect();
        let theirs = Value::Array(list(&was["parts"]).iter().flat_map(list).cloned().collect());
        check.all(&parts, &theirs, || format!("creature {n}, parts"));
        check.all(&c.plan.map(f64::from), &was["plan"], || format!("creature {n}, plan"));
        check.near(mutability(&c.dna), &was["mutability"], || format!("creature {n}, mutability"));

        let hides = c.marking.is_some_and(|m| m.camouflages());
        let born = [
            ("spacing", c.spacing),
            ("seed_range", c.seed_range),
            ("years", c.years),
            ("longevity", c.longevity),
            ("appetite", c.appetite),
            ("thirst", c.thirst),
            ("tiny", c.tiny),
            ("adult_cost", c.adult_cost),
            ("breed_at", c.breed_at),
            ("can_act", c.can_act as u8 as f64),
            ("simple", c.simple as u8 as f64),
            ("camouflaged", hides as u8 as f64),
            ("dazzles", (c.marking.is_some() && !hides) as u8 as f64),
            ("hue", c.hue),
            ("color", c.color as f64),
        ];
        assert_eq!(born.len(), was["born"].as_object().unwrap().len());
        born.iter().for_each(|(what, mine)| check.near(*mine, &was["born"][what], || format!("creature {n}, {what}")));

        let (name, marking) = (names::name(&c), c.marking.map(|m| m.name()));
        check.is(was["name"] == name, || format!("creature {n} is {name}, in Python {}", was["name"]));
        check.is(was["variety"] == names::variety(c.hue), || format!("creature {n}, variety"));
        check.is(was["marking"] == serde_json::json!(marking), || format!("creature {n}, marking"));

        for sized in list(&was["sizes"]) {
            let f = Form::new(&c, sized["size"].as_f64().unwrap(), &rules);
            let of = |what: &str| format!("creature {n} at size {}, {what}", f.size);
            let mine = [
                ("scale", f.scale),
                ("radius", f.radius),
                ("build_cost", f.build_cost),
                ("upkeep", f.upkeep),
                ("leaf_upkeep", f.leaf_upkeep),
                ("is_plant", f.is_plant as u8 as f64),
                ("grown", (f.size == 1.0) as u8 as f64),
            ];
            mine.iter().for_each(|(what, mine)| check.near(*mine, &sized[what], || of(what)));
            let (mine, theirs) = (serde_json::to_value(f.vitals).unwrap(), sized["vitals"].as_object().unwrap());
            assert!(mine.as_object().unwrap().keys().all(|k| theirs.contains_key(k)));
            theirs.iter().for_each(|(what, v)| check.near(mine[what].as_f64().unwrap_or(f64::NAN), v, || of(what)));

            let layout: Vec<f64> = (f.layout.mouths.iter().flat_map(|m| [m.x, m.y, m.gape, m.share, m.points]))
                .chain(f.layout.stings.iter().chain(&f.layout.threads).flatten().copied())
                .chain([f.layout.span])
                .collect();
            check.all(&layout, &sized["layout"], || of("layout"));
            check.is(f.sight.is_blind() == sized["sight"].is_null(), || of("blindness"));
            for (color, row) in sized["sight"].as_array().into_iter().flatten().enumerate() {
                let far: Vec<f64> =
                    (list(row).iter()).flat_map(|run| vec![run[0].as_f64().unwrap(); run[1].as_u64().unwrap() as usize]).collect();
                assert_eq!(far.len(), 360);
                let most = serde_json::json!(far.iter().fold(0.0, |a: f64, b| a.max(*b)));
                check.near(f.sight.farthest[color], &most, || of("farthest"));
                far.iter().enumerate().for_each(|(d, far)| {
                    check.near(f.sight.reach(color, d as i32), &serde_json::json!(far), || of(&format!("sight of color {color} at {d}")))
                });
            }
        }
        seen.extend(c.parts.iter().map(|p| format!("part {}", KINDS[p.kind as usize])));
        seen.extend(c.parts.iter().filter(|p| p.kind == Kind::Gland).map(|p| format!("gland {}", (p.hue * 6.0 + 0.5) as usize % 6)));
        seen.insert(format!("marking {:?}", c.marking));
        seen.insert(format!("prefix {}", names::PREFIXES.iter().find(|p| name.starts_with(p.0)).map_or("Proto", |p| p.0)));
        seen.insert(format!("kinds {}", kinds(&c.plan) != body::Kinds::default()));
    }
    let wanted = KINDS.len() + SECRETIONS.len() + MARKINGS.len() + names::PREFIXES.len() + 1 + 1;
    let mut sorted: Vec<_> = seen.iter().cloned().collect();
    sorted.sort();
    assert_eq!(seen.len(), wanted, "the examples leave something out. They have {sorted:?}");
    check.done("bodies", 1_000_000);
}

#[test]
fn nerves_are_the_same() {
    let (rules, mut check) = (Rules::usual(), Check::default());
    for (n, was) in list(&EXAMPLES["creatures"]).iter().enumerate() {
        let nerves = Nerves::new(&dna(&was["dna"]), &rules);
        let of = |what: &str| format!("creature {n}, {what}");
        let flat = |v: &Value| Value::Array(list(v).iter().flat_map(list).cloned().collect());
        let place = |a| ACTIVATIONS.iter().position(|b| *b == a).unwrap() as f64;
        let neurons: Vec<f64> = nerves.neurons.iter().flat_map(|n| [n.slot as f64, n.bias, place(n.activation)]).collect();
        check.all(&neurons, &flat(&was["neurons"]), || of("neurons"));
        let wires: Vec<f64> = nerves.wires.iter().flat_map(|w| [w.0 as f64, w.1 as f64, w.2]).collect();
        check.all(&wires, &flat(&was["wires"]), || of("wires"));
        check.near(nerves.cost as f64, &was["cost"], || of("cost"));
        check.is(was["bites"] == nerves.bites, || of("bites"));
        check.is(was["touches"] == nerves.touches, || of("touches"));
        check.is(was["steers"] == nerves.steers, || of("steers"));
        let mut memory = [0.0; SLOTS];
        for thought in list(&was["thoughts"]) {
            let d = nerves.think(&numbers(&thought["senses"]).try_into().unwrap(), &mut memory);
            let [bite, family, feed, defend, call, click] =
                [d.bite, d.bite_family, d.feed_young, d.defend, d.call, d.click].map(|b| b as u8 as f64);
            check.all(&[d.turn, d.go, bite, family, feed, defend, call, click, d.tumble], &thought["actions"], || of("actions"));
            check.all(&memory, &thought["state"], || of("memory"));
        }
    }
    check.done("nerves", 50_000);
}

/// Dice that roll what Python rolled.
struct Tape {
    rolls: std::vec::IntoIter<f64>,
}

impl Chance for Tape {
    fn unit(&mut self) -> f64 {
        self.rolls.next().unwrap_or(f64::NAN)
    }
    fn bell(&mut self) -> f64 {
        self.unit() * 6.0 - 3.0
    }
}

#[test]
fn children_are_the_same() {
    let (rules, mut check) = (Rules::usual(), Check::default());
    for (n, was) in list(&EXAMPLES["births"]).iter().enumerate() {
        let of = |what: &str| format!("birth {n}, {what}");
        let mut rng = Tape { rolls: numbers(&was["rolls"]).into_iter() };
        let (mine, theirs) = (dna(&was["mine"]), dna(&was["theirs"]));
        let alike = mating::likeness(&mine, &theirs, &rules);
        check.near(alike, &was["likeness"], || of("likeness"));
        check.near(mating::chance(alike, &rules), &was["chance"], || of("chance"));
        let mixed = mating::mix(&mine, &theirs, &rules, &mut rng);
        check.all(&mixed.concat(), &was["mixed"], || of("mixed DNA"));
        let child = inherit(&mixed, was["rate"].as_f64().unwrap(), was["stressed"].as_bool().unwrap(), &rules, &mut rng);
        check.all(&child.concat(), &was["child"], || of("child's DNA"));
        check.all(&first_wires(&child, 3, &rules, &mut rng).concat(), &was["wired"], || of("DNA with first wires"));
        check.is(rng.rolls.len() == 0, || of("rolls left over"));
    }
    check.done("births", 300_000);
}

#[test]
fn species_are_the_same() {
    let (rules, mut check, mut species) = (Rules::usual(), Check::default(), names::Species::default());
    let mut given: Vec<String> = vec![];
    for (n, was) in list(&EXAMPLES["naming"]).iter().enumerate() {
        let parent = was["parent"].as_u64().map(|p| given[p as usize].clone());
        let name = species.classify(&Design::new(dna(&was["dna"]), &rules), parent.as_deref(), &rules);
        check.is(was["species"] == name, || format!("creature {n} is {name}, in Python {}", was["species"]));
        given.push(was["species"].as_str().unwrap().to_string());
        if let Some(kept) = was.get("kept") {
            species.keep(&list(kept).iter().map(|k| k.as_str().unwrap()).collect());
        }
    }
    println!("{} different names", given.iter().collect::<HashSet<_>>().len());
    check.done("species", 700);
}
