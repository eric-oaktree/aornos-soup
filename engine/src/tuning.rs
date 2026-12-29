//! Changing numbers in the rules of one world, to try out balance changes without building anything again.
use crate::body::{KINDS, SECRETIONS, SIDES};
use crate::partmap::{Map, REGION_ORDER};
use crate::rules::Rules;
use serde_json::Value;

/// Numbers that make no difference to a world, so changing one would only mislead.
const IDLE: [&str; 7] = [
    "body.hue_bins",
    "museum.max_fossils",
    "museum.names",
    "world.sample_every",
    "world.max_samples",
    "chronicle.shown",
    "chronicle.max_samples",
];
/// These hold DNA and the usual settings, which have ways of their own to be chosen.
const APART: [&str; 2] = ["starters", "usual"];

const ENDS: [&str; 2] = ["least", "most"];

/// What the places in a list stand for: the list, then the words for each level of it.
fn words(list: &str) -> [Vec<&'static str>; 2] {
    let regions = || REGION_ORDER.iter().map(|kind| KINDS[*kind as usize]).collect();
    match list {
        "body.sizes" => [KINDS.to_vec(), vec!["least_length", "most_length", "least_width", "most_width"]],
        "body.density" | "body.upkeep" => [KINDS.to_vec(), vec![]],
        "body.sides" => [SIDES.to_vec(), KINDS.to_vec()],
        "body.secretions" => [SECRETIONS.to_vec(), vec![]],
        "body.markings" => [vec!["first", "second", "third", "fourth", "fifth", "sixth"], vec![]],
        "genome.structural_rates" => [vec!["duplicate", "delete", "shift", "insert"], vec![]],
        "partmap.regions" => [regions(), vec!["x", "y", "weight", "middle_x", "middle_y"]],
        "terrain.bloom_sizes" | "terrain.pool_sizes" | "terrain.bloom_lasts" => [ENDS.to_vec(), vec![]],
        _ => unreachable!("a test goes through all of them"),
    }
}

/// Every number, as its name, where it is in the JSON, and its value.
fn all(rules: &Rules) -> Vec<(String, String, f64)> {
    let whole = whole(rules);
    let number = |v: &Value| v.as_f64().expect("rules are numbers");
    let mut found = vec![];
    for (group, rules) in whole.as_object().expect("rules come in groups").iter().filter(|(group, _)| !APART.contains(&group.as_str())) {
        for (rule, value) in rules.as_object().expect("rules have names") {
            let (name, at) = (format!("{group}.{}", rule.to_lowercase()), format!("/{group}/{rule}"));
            let Value::Array(list) = value else {
                found.push((name, at, number(value)));
                continue;
            };
            let [outer, inner] = words(&name);
            for ((i, value), word) in list.iter().enumerate().zip(outer) {
                let (name, at) = (format!("{name}.{word}"), format!("{at}/{i}"));
                match value {
                    // What each side job is done by: pairs of a part and how well it does it.
                    Value::Array(pairs) if pairs.iter().all(Value::is_array) => {
                        for (k, pair) in pairs.iter().enumerate() {
                            let kind = pair[0].as_u64().expect("a place in `KINDS`") as usize;
                            found.push((format!("{name}.{}", inner[kind]), format!("{at}/{k}/1"), number(&pair[1])));
                        }
                    }
                    Value::Array(all) => found.extend(
                        all.iter().enumerate().zip(&inner).map(|((k, v), word)| (format!("{name}.{word}"), format!("{at}/{k}"), number(v))),
                    ),
                    _ => found.push((name, at, number(value))),
                }
            }
        }
    }
    found.retain(|(name, ..)| !IDLE.contains(&name.as_str()));
    found
}

fn whole(rules: &Rules) -> Value {
    serde_json::to_value(rules).expect("rules are plain data")
}

impl Rules {
    /// Every number that can be changed, by names such as `world.light` or `body.upkeep.leaf`.
    pub fn numbers(&self) -> Vec<(String, f64)> {
        all(self).into_iter().map(|(name, _, value)| (name, value)).collect()
    }

    /// Change a number. Its name can leave out what comes before a dot, as long as only one number fits.
    pub fn set(&mut self, name: &str, value: f64) -> Result<(), String> {
        let name = name.trim().to_lowercase();
        if !value.is_finite() {
            return Err(format!("{name} has to be a number"));
        }
        let ending = format!(".{name}");
        let fits = |known: &str| known == name || known.ends_with(&ending);
        if let Some(idle) = IDLE.iter().find(|idle| fits(idle)) {
            return Err(format!("{idle} makes no difference to a world"));
        }
        let all = all(self);
        let mut found: Vec<_> = all.iter().filter(|(known, ..)| fits(known)).collect();
        if let Some(exact) = found.iter().find(|(known, ..)| *known == name) {
            found = vec![exact];
        }
        let [(path, at, _)] = found[..] else {
            let near: Vec<_> = if found.is_empty() { all.iter().filter(|(known, ..)| known.contains(&name)).collect() } else { found };
            let list = near.iter().take(8).map(|(known, ..)| known.as_str()).collect::<Vec<_>>().join(", ");
            return Err(match near.len() {
                0 => format!("there is no number called {name} in the rules"),
                1..=8 => format!("which number is {name}? There is {list}"),
                n => format!("which number is {name}? There is {list} and {} more", n - 8),
            });
        };
        let mut rules = whole(self);
        *rules.pointer_mut(at).expect("made by `all`") = value.into();
        let mut changed: Rules = serde_json::from_value(rules).map_err(|why| format!("{path} can’t be {value} ({why})"))?;
        changed.map = Map::new(&changed.partmap);
        *self = changed;
        Ok(())
    }

    /// The numbers that aren't as usual: name, usual value and value here.
    pub fn changes(&self) -> Vec<(String, f64, f64)> {
        let usual = Rules::usual().numbers().into_iter();
        usual.zip(self.numbers()).filter(|((_, was), (_, now))| was != now).map(|((name, was), (_, now))| (name, was, now)).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::body::Kind;
    use crate::settings::Settings;
    use crate::world::World;

    #[test]
    fn every_number_can_be_set_and_nothing_else() {
        let usual = Rules::usual();
        let all = usual.numbers();
        let names: std::collections::HashSet<_> = all.iter().map(|(name, _)| name).collect();
        assert!(all.len() > 300 && names.len() == all.len(), "{}", all.len());
        for (name, value) in &all {
            let mut rules = usual.clone();
            rules.set(name, value + 1.0).unwrap_or_else(|why| panic!("{why}"));
            assert_eq!(rules.changes(), [(name.clone(), *value, value + 1.0)]);
        }
        let mut rules = usual.clone();
        rules.set(" Base_Upkeep ", 0.5).unwrap();
        assert_eq!(rules.creatures.base_upkeep, 0.5);
        rules.set("upkeep.leaf", 3.5).unwrap();
        assert_eq!(rules.body.upkeep[Kind::Leaf as usize], 3.5);
        rules.set("sides.guards.wood", 0.7).unwrap();
        assert!(rules.body.sides[3].contains(&(Kind::Wood as usize, 0.7)));
        for (name, says) in [
            ("nonsense", "no number"),
            ("leaf", "which number"),
            ("upkeep", "which number"),
            ("hue_bins", "no difference"),
            ("world.max_samples", "no difference"),
            ("usual.seed", "no number"),
            ("starters.soaker.0", "no number"),
        ] {
            let why = rules.set(name, 1.0).err().unwrap_or_default();
            assert!(why.contains(says), "{name}: {why}");
        }
        assert!(rules.set("base_upkeep", f64::NAN).is_err());
    }

    #[test]
    fn a_changed_rule_changes_the_world_and_stays_in_its_save() {
        let run = |rules: &Rules| {
            let mut w = World::new(Settings { seed: 5, ..rules.usual.clone() }, false, rules.clone());
            (0..200).for_each(|_| w.step_together());
            w
        };
        let mut rules = Rules::usual();
        let usual = run(&rules);
        rules.set("base_upkeep", 2.0 * rules.creatures.base_upkeep).unwrap();
        let mut dearer = run(&rules);
        assert_ne!(usual.to_json(), dearer.to_json());
        let mut back = World::from_json(&dearer.to_json()).unwrap();
        assert_eq!(back.rules.changes(), rules.changes());
        (0..100).for_each(|_| (back.step_together(), dearer.step_together()).0);
        assert!(back.to_json() == dearer.to_json());
    }
}
