//! The engine of 0.2.0. So far it has everything that DNA decides: bodies, what they can do, nerves, children and names.
pub mod body;
pub mod chance;
pub mod creature;
pub mod genome;
pub mod maths;
pub mod mating;
pub mod metabolism;
pub mod names;
pub mod nerves;
pub mod rules;

impl rules::Rules {
    /// The rules as they are in Python.
    pub fn usual() -> Self {
        serde_json::from_str(include_str!("../rules.json")).expect("rules.json was written by export.py")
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
