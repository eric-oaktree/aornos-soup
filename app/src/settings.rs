//! The settings that a person can choose for a new world.
use engine::settings::{Settings, Start};
use serde_json::{json, Value};
use std::collections::HashMap;

/// The largest whole number a web page can hold exactly.
const MAX_SEED: u64 = (1 << 53) - 1;
const STARTS: [(&str, Start); 3] = [("origins", Start::Origins), ("blank", Start::Blank), ("classic", Start::Classic)];
/// Half and twice the area of medium.
const SIZES: [(&str, [f64; 2]); 3] = [("small", [1000.0, 700.0]), ("medium", [1400.0, 1000.0]), ("large", [2000.0, 1400.0])];
/// Least and most a side can be, and the step between.
const LENGTHS: [f64; 3] = [600.0, 3000.0, 50.0];

struct Range {
    name: &'static str,
    /// Least, most and step.
    limits: [f64; 3],
    label: &'static str,
    about: &'static str,
}
#[rustfmt::skip]
const RANGES: [Range; 8] = [
    Range { name: "water", limits: [0.3, 0.95, 0.05], label: "Water", about: "Share of the world under the sea." },
    Range { name: "tide", limits: [0.0, 0.1, 0.01], label: "Tides", about: "How much more or less is under water at high and low tide." },
    Range { name: "vents", limits: [1.0, 20.0, 1.0], label: "Broth vents", about: "Places where food wells up in a medium world. Bigger ones have more." },
    Range { name: "blooms", limits: [0.0, 20.0, 1.0], label: "Poison blooms",
        about: "Toxic patches that drift over land and sea in a medium world. They hurt animals, but can be seen and smelled." },
    Range { name: "light", limits: [0.5, 2.0, 0.1], label: "Light", about: "Compared with usual. More feeds more plants, and all that eats them." },
    Range { name: "seasons", limits: [0.0, 0.9, 0.1], label: "Seasons", about: "How much brighter summer is than average, and winter darker." },
    Range { name: "nights", limits: [0.0, 1.0, 0.1], label: "Nights", about: "How dark they get. At 0 it is always day." },
    Range { name: "mutation", limits: [0.25, 3.0, 0.25], label: "Mutation",
        about: "How often children differ from their parents. Lines still evolve rates of their own." },
];

/// What `make` knows, but for the size and the walls.
pub const NAMES: [&str; 10] = ["seed", "start", "water", "tide", "vents", "blooms", "light", "seasons", "nights", "mutation"];

/// The width and height that a name or something like `1200x800` stands for.
pub fn size(text: &str) -> Result<[String; 2], String> {
    if let Some((_, [width, height])) = SIZES.iter().find(|(name, _)| *name == text) {
        return Ok([width.to_string(), height.to_string()]);
    }
    let (width, height) = text.split_once('x').ok_or("the size has to be small, medium, large, or a width and height such as 1200x800")?;
    Ok([width.into(), height.into()])
}

fn slot<'a>(s: &'a mut Settings, name: &str) -> &'a mut f64 {
    match name {
        "water" => &mut s.water,
        "tide" => &mut s.tide,
        "vents" => &mut s.vents,
        "blooms" => &mut s.blooms,
        "light" => &mut s.light,
        "seasons" => &mut s.seasons,
        "nights" => &mut s.nights,
        "mutation" => &mut s.mutation,
        "width" => &mut s.width,
        "height" => &mut s.height,
        _ => unreachable!("only asked for names in this file"),
    }
}

/// Any seed from 1 to 999,999.
fn any_seed() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    1 + std::collections::hash_map::RandomState::new().build_hasher().finish() % 999_999
}

/// Settings from what a form or the command line says. What is left out is as usual, and a missing seed is picked at random.
pub fn make(values: &HashMap<String, String>, usual: &Settings) -> Result<Settings, String> {
    let given = |name: &str| values.get(name).map(|v| v.trim()).filter(|v| !v.is_empty());
    let known = |name: &str| ["seed", "start", "wrap", "width", "height"].contains(&name) || RANGES.iter().any(|r| r.name == name);
    if let Some(name) = values.keys().find(|name| !known(name)) {
        return Err(format!("there is no setting called {name}"));
    }
    let mut made = Settings { seed: any_seed(), ..usual.clone() };
    if let Some(seed) = given("seed") {
        made.seed =
            seed.parse().ok().filter(|s| *s <= MAX_SEED).ok_or(format!("the seed has to be a whole number from 0 to {MAX_SEED}"))?;
    }
    if let Some(start) = given("start") {
        made.start = STARTS.iter().find(|(name, _)| *name == start).ok_or("a world starts from origins, blank or classic")?.1;
    }
    if let Some(wrap) = given("wrap") {
        made.wrap = wrap.parse().map_err(|_| "wrap has to be true or false")?;
    }
    let number = |name: &str| given(name).map(|v| v.parse::<f64>().map_err(|_| format!("{name} has to be a number"))).transpose();
    for name in ["width", "height"] {
        if let Some(side) = number(name)? {
            let [least, most, step] = LENGTHS;
            if !(least..=most).contains(&side) || side % step != 0.0 {
                return Err(format!("the {name} has to be from {least} to {most}, in steps of {step}"));
            }
            *slot(&mut made, name) = side;
        }
    }
    for Range { name, limits: [least, most, _], label, .. } in &RANGES {
        if let Some(value) = number(name)? {
            if !(least..=most).contains(&&value) {
                return Err(format!("{label} has to be from {least} to {most}"));
            }
            *slot(&mut made, name) = if ["vents", "blooms"].contains(name) { value.trunc() } else { value };
        }
    }
    Ok(made)
}

/// What the page needs to set up a new world.
pub fn options(now: &Settings, usual: &Settings) -> Value {
    let mut usual = usual.clone();
    let form: Vec<Value> = RANGES
        .iter()
        .map(|r| {
            let [least, most, step] = r.limits;
            json!({"name": r.name, "least": least, "most": most, "step": step, "label": r.label, "about": r.about, "usual": *slot(&mut usual, r.name)})
        })
        .collect();
    let sizes: serde_json::Map<String, Value> = SIZES.iter().map(|(name, size)| (name.to_string(), json!(size))).collect();
    json!({"form": form, "sizes": sizes, "lengths": LENGTHS, "now": now})
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::rules::Rules;

    fn from(pairs: &[(&str, &str)]) -> Result<Settings, String> {
        make(&pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect(), &Rules::usual().usual)
    }

    #[test]
    fn every_range_has_a_name() {
        assert_eq!(RANGES.map(|r| r.name), NAMES[2..]);
    }

    #[test]
    fn settings_are_checked() {
        let s = from(&[("seed", "7"), ("water", "0.5"), ("width", "2000"), ("wrap", "false"), ("tide", "")]).unwrap();
        assert_eq!((s.seed, s.water, s.width, s.wrap, s.tide), (7, 0.5, 2000.0, false, 0.04));
        for bad in [
            ("seed", "-1"),
            ("seed", "9007199254740992"),
            ("water", "2"),
            ("water", "NaN"),
            ("width", "1010"),
            ("start", "x"),
            ("wrap", "?"),
            ("x", "1"),
        ] {
            assert!(from(&[bad]).is_err(), "{bad:?}");
        }
    }
}
