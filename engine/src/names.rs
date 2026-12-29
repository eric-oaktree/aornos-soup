//! Mock-Latin names, and which creatures share one.
use crate::body::{Kind, Kinds, Vitals};
use crate::creature::{kinds, Design};
use crate::genome::{Dna, Gene};
use crate::mating::{chance, likeness};
use crate::rules::Rules;
use std::collections::{HashMap, HashSet};

type Test = fn(&Design, &Vitals) -> bool;
/// The start of a name is the first of these that fits.
pub const PREFIXES: [(&str, Test); 16] = [
    ("Amphi", |_, v| !v.is_plant() && v.breathe_air.min(v.breathe_water) > 0.8 && v.speed.min(v.swim) > 0.3),
    ("Dendro", |_, v| v.woody > 0.25),
    ("Toxo", |_, v| v.poison > 1.0),
    ("Theco", |_, v| v.armor > 2.0),
    ("Lepido", |_, v| v.scales > 0.0 && v.sealed > 0.25),
    ("Acantho", |_, v| v.attack > 5.0),
    ("Onycho", |_, v| v.grip > 0.3),
    ("Kerato", |_, v| v.smell_range > 0.0),
    ("Myria", |c, _| c.plan[Kind::Limb as usize] > 7),
    ("Poly", |c, _| c.plan[Kind::Limb as usize] > 3),
    ("Mega", |_, v| v.vision_range > 130.0),
    ("Oxy", |_, v| v.attack > 0.0),
    ("Rhizo", |_, v| v.roots > 4.0),
    ("Macro", |_, v| v.light > 45.0),
    ("Titano", |_, v| v.mass > 20.0),
    ("Micro", |_, v| v.mass < 4.0),
];
/// The middle of a name lists its parts.
pub const ORGANS: [(Kind, &str); 22] = [
    (Kind::Flagellum, "flagell"),
    (Kind::Fin, "pinn"),
    (Kind::Limb, "ped"),
    (Kind::Claw, "ungul"),
    (Kind::Gill, "branchi"),
    (Kind::Mouth, "stom"),
    (Kind::Filter, "ethm"),
    (Kind::Spike, "spin"),
    (Kind::Eye, "ocul"),
    (Kind::Antenna, "antenn"),
    (Kind::Leaf, "foli"),
    (Kind::Root, "radic"),
    (Kind::Wood, "lign"),
    (Kind::Scales, "squam"),
    (Kind::Gland, "glandul"),
    (Kind::Armor, "loric"),
    (Kind::Ear, "aur"),
    (Kind::Whisker, "vibriss"),
    (Kind::Tentacle, "tentacul"),
    (Kind::Threads, "hyph"),
    (Kind::Fruit, "carp"),
    (Kind::Holdfast, "hapt"),
];
/// A species comes in varieties, named for their color.
pub const VARIETIES: [&str; 8] = ["ruber", "flavus", "viridis", "thalassinus", "caeruleus", "cyaneus", "violaceus", "roseus"];

pub fn variety(hue: f64) -> &'static str {
    VARIETIES[(hue * VARIETIES.len() as f64) as usize % VARIETIES.len()]
}

/// The end of the first word, which is what it could live by, and the parts that this already tells of.
fn ending(kinds: Kinds) -> (&'static str, Kinds) {
    use Kind::*;
    match (kinds.has(Leaf), kinds.has(Mouth)) {
        (true, true) => ("monas", Kinds::of(&[Leaf])),
        (true, false) if kinds.has(Root) => ("phyton", Kinds::of(&[Leaf, Root])),
        (true, false) => ("phycus", Kinds::of(&[Leaf])),
        (false, false) => ("bacter", Kinds::default()),
        (false, true) if kinds.has(Fin) && !kinds.has(Limb) => ("ichthys", Kinds::default()),
        (false, true) => ("therium", Kinds::default()),
    }
}

/// The name of a body: its most striking feature with what it could live by, then its parts.
///
/// Color, markings and diet are left out, as they vary within a species.
pub fn name(c: &Design) -> String {
    let prefix = PREFIXES.iter().find(|(_, fits)| fits(c, &c.adult)).map_or("Proto", |(word, _)| word);
    let kinds = kinds(&c.plan);
    let (suffix, implied) = ending(kinds);
    let stems: Vec<&str> = ORGANS.iter().filter(|(kind, _)| kinds.has(*kind) && !implied.has(*kind)).map(|(_, stem)| *stem).collect();
    if stems.is_empty() {
        format!("{prefix}{suffix} simplex")
    } else {
        format!("{prefix}{suffix} {}atus", stems.join("o"))
    }
}

/// The name without the word that tells it from others of the same body.
pub fn body_of(species: &str) -> &str {
    species.match_indices(' ').nth(1).map_or(species, |(at, _)| &species[..at])
}

/// The species there are: for each body, the names of those with it, each with the DNA of its first member, which all others are held
/// against.
#[derive(Clone, Debug, Default)]
pub struct Species(HashMap<String, Vec<(String, Dna)>>);

impl Species {
    /// The species of a newborn: its parent's, unless its body is another or it couldn't breed with the first of them. It may still be
    /// one that is known already, and has evolved again.
    pub fn classify(&mut self, c: &Design, parent: Option<&str>, rules: &Rules) -> String {
        let body = name(c);
        let types = self.0.entry(body.clone()).or_default();
        let fits = |first: &[Gene]| chance(likeness(&c.dna, first, rules), rules);
        let parent = parent.filter(|p| body_of(p) == body);
        if let Some(own) = parent {
            match types.iter().find(|(label, _)| label == own) {
                None => {
                    types.push((own.to_string(), c.dna.clone()));
                    return own.to_string();
                }
                Some((_, first)) if fits(first) >= rules.museum.apart => return own.to_string(),
                _ => {}
            }
        }
        // The one it fits best, and the oldest of those that it fits equally well.
        let mut best: Option<(&str, f64)> = None;
        for (label, first) in types.iter().filter(|(label, _)| parent != Some(label)) {
            let fit = fits(first);
            if best.is_none_or(|(_, most)| fit > most) {
                best = Some((label, fit));
            }
        }
        if let Some((label, _)) = best.filter(|(_, fit)| *fit >= rules.museum.apart) {
            return label.to_string();
        }
        let taken = |label: &str| types.iter().any(|(known, _)| known == label);
        let mut label = body.clone();
        if !types.is_empty() {
            let color = variety(c.hue);
            label = format!("{body} {color}");
            let mut n = 1;
            while taken(&label) {
                n += 1;
                label = format!("{body} {color}-{n}");
            }
        }
        types.push((label.clone(), c.dna.clone()));
        label
    }

    /// For each body, the species with it.
    pub fn known(&self) -> impl Iterator<Item = (&String, &Vec<(String, Dna)>)> {
        self.0.iter()
    }

    /// Put one back that was known in a saved world.
    pub fn remember(&mut self, body: &str, name: &str, first: Dna) {
        self.0.entry(body.to_string()).or_default().push((name.to_string(), first));
    }

    /// Drop those that have died out and left no fossils, so a long run stays small.
    pub fn keep(&mut self, names: &HashSet<&str>) {
        self.0.retain(|_, types| {
            types.retain(|(label, _)| names.contains(label.as_str()));
            !types.is_empty()
        });
    }
}
