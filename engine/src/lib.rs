//! The engine of 0.2.0. It has two ticks: `World::step` does what 0.1 did, one creature at a time, and is only for tests, and `World::step_together` has everyone act
//! at once, on as many threads as `World::use_threads` allows.
pub mod body;
pub mod chance;
pub mod chronicle;
pub mod creature;
pub mod genome;
pub mod health;
pub mod keep;
pub mod living;
pub mod look;
pub mod maths;
pub mod mating;
pub mod mersenne;
pub mod metabolism;
pub mod museum;
pub mod names;
pub mod nerves;
pub mod partmap;
pub mod rules;
pub mod settings;
pub mod terrain;
pub mod threads;
mod tuning;
pub mod world;

impl rules::Rules {
    /// The rules as they are in `rules.json`.
    pub fn usual() -> Self {
        let mut rules: Self =
            serde_json::from_str(include_str!("../rules.json")).expect("rules.json has a value for everything in rules.rs");
        rules.map = partmap::Map::new(&rules.partmap);
        rules
    }
}

/// Where a word is in a list. Used for constants, so a word that isn't there is an error when building.
pub(crate) const fn place(list: &[&str], word: &str) -> usize {
    let mut i = 0;
    while i < list.len() {
        let (a, b) = (list[i].as_bytes(), word.as_bytes());
        let mut k = 0;
        while k < a.len() && a.len() == b.len() && a[k] == b[k] {
            k += 1;
        }
        if k == b.len() && a.len() == b.len() {
            return i;
        }
        i += 1;
    }
    panic!("no such word")
}
