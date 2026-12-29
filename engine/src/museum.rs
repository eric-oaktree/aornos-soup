//! What a world remembers of its dead: fossils, and the family tree that joins them to each other and to the living.
//!
//! None of it changes what happens in the world.
use crate::genome::{split, Dna};
use crate::living::{Creature, Role};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// Most fossils that a world keeps.
pub const MOST_FOSSILS: usize = 10_000;
/// Ticks between the times that the family tree is pruned.
pub const PRUNE_EVERY: i64 = 500;
/// The history of a world is split into this many ages, for thinning.
const AGES: i64 = 100;

/// All that is kept of a dead creature. What its body was like follows from its DNA.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fossil {
    pub id: u64,
    pub species: Arc<str>,
    pub role: Role,
    /// The kind of ground that it was found in.
    pub found: String,
    pub born: i64,
    pub died: i64,
    pub cause: String,
    pub generation: i64,
    pub children: i64,
    pub size: f64,
    /// All it earned from each `Source`.
    pub eaten: [f64; 6],
    /// To six digits, which is plenty to tell what it was like.
    #[serde(with = "digits")]
    pub dna: Dna,
}

impl Fossil {
    pub fn new(c: &Creature, role: Role, found: &str, cause: String, tick: i64) -> Self {
        Fossil {
            id: c.id,
            species: c.species.clone(),
            role,
            found: found.into(),
            born: tick - c.age,
            died: tick,
            cause,
            generation: c.generation,
            children: c.children,
            size: c.form.size,
            eaten: c.eaten,
            dna: digits::rounded(&c.design.dna),
        }
    }
}

/// DNA as text, with six digits for each value and nothing between them. In full it would take three times as much room in a save.
mod digits {
    use super::*;
    use serde::{de::Error, Deserializer, Serializer};

    pub const PARTS: f64 = 1e6;

    pub fn whole(v: f64) -> u32 {
        (v * PARTS).round().clamp(0.0, PARTS - 1.0) as u32
    }

    /// The same DNA as after a save.
    pub fn rounded(dna: &Dna) -> Dna {
        dna.iter().map(|gene| gene.map(|v| whole(v) as f64 / PARTS)).collect()
    }

    pub fn serialize<S: Serializer>(dna: &Dna, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&dna.iter().flatten().map(|v| format!("{:06}", whole(*v))).collect::<String>())
    }

    pub fn deserialize<'a, D: Deserializer<'a>>(from: D) -> Result<Dna, D::Error> {
        let text = String::deserialize(from)?;
        let gene = 6 * crate::genome::FIELDS.len();
        if text.is_empty() || text.len() % gene != 0 || !text.bytes().all(|b| b.is_ascii_digit()) {
            return Err(D::Error::custom("that is not the DNA of a fossil"));
        }
        let value = |at: usize| text[at..at + 6].parse::<u32>().expect("six digits") as f64 / PARTS;
        Ok(split(&(0..text.len()).step_by(6).map(value).collect::<Vec<_>>()))
    }
}

/// Which fossil to do without when there are too many: one from the most crowded age, so that all of history stays represented, and of
/// those one whose species was found just before and just after it. The first and last of a species stay as long as there are others.
pub fn spare(fossils: &[Arc<Fossil>], tick: i64) -> usize {
    let age = |f: &Fossil| f.born * AGES / (tick + 1);
    let mut crowds: HashMap<i64, usize> = HashMap::new();
    fossils.iter().for_each(|f| *crowds.entry(age(f)).or_default() += 1);
    let crowded = crowds.into_iter().max_by_key(|(age, count)| (*count, -age)).map_or(0, |(age, _)| age);

    let mut finds: HashMap<&str, Vec<usize>> = HashMap::new();
    let mut order: Vec<usize> = (0..fossils.len()).collect();
    order.sort_by_key(|i| (fossils[*i].born, fossils[*i].id));
    order.iter().for_each(|i| finds.entry(&fossils[*i].species).or_default().push(*i));
    let between = finds.values().flat_map(|own| {
        // The last to be born need not be the last to die, and either can stand for the end of a species.
        let last = own.iter().copied().max_by_key(|i| (fossils[*i].died, fossils[*i].id));
        own.windows(3).filter(move |w| Some(w[1]) != last).map(|w| (fossils[w[2]].born - fossils[w[0]].born, w[1]))
    });
    let best = between.filter(|(_, i)| age(&fossils[*i]) == crowded).min_by_key(|(gap, i)| (*gap, fossils[*i].id));
    best.map(|(_, i)| i).or_else(|| order.into_iter().find(|i| age(&fossils[*i]) == crowded)).unwrap_or(0)
}

/// The place of a creature in the family tree.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "(u64, u64, i64, u64, usize)", into = "(u64, u64, i64, u64, usize)")]
pub struct Line {
    pub id: u64,
    /// The nearest of its ancestors that is still in the tree, or 0.
    pub parent: u64,
    pub born: i64,
    /// Its place in `Family::splits`, as the id of the first of them.
    pub split: u64,
    /// What the first of its ancestors was, by its place in `Family::origins`.
    pub origin: usize,
}

impl From<(u64, u64, i64, u64, usize)> for Line {
    fn from((id, parent, born, split, origin): (u64, u64, i64, u64, usize)) -> Self {
        Line { id, parent, born, split, origin }
    }
}
impl From<Line> for (u64, u64, i64, u64, usize) {
    fn from(l: Line) -> Self {
        (l.id, l.parent, l.born, l.split, l.origin)
    }
}

/// A child that was of another species than its parent, or was the first of a line. All below it are of that species, up to the next split.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Split {
    /// The child.
    pub id: u64,
    pub species: Arc<str>,
    pub born: i64,
    /// The split before it, or 0.
    pub parent: u64,
    /// What came just before it, for the latest split of those that are alive. Worlds saved before this was kept don't have it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<Before>,
}

/// The parent whose child was the first of another species.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Before {
    /// Of the child.
    pub generation: i64,
    #[serde(with = "digits")]
    pub dna: Dna,
}

impl Before {
    pub fn new(generation: i64, dna: &Dna) -> Self {
        Before { generation, dna: digits::rounded(dna) }
    }
}

/// The family tree. It follows one parent of each creature, and only has those that are alive or fossils, and those in whom their
/// lines meet.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Family {
    /// By id, so parents come before their children.
    pub lines: Vec<Line>,
    /// By id too.
    pub splits: Vec<Split>,
    pub origins: Vec<String>,
}

impl Family {
    pub fn line(&self, id: u64) -> Option<usize> {
        self.lines.binary_search_by_key(&id, |l| l.id).ok()
    }

    pub fn split(&self, id: u64) -> Option<usize> {
        self.splits.binary_search_by_key(&id, |s| s.id).ok()
    }

    /// Add a creature with a higher id than any before it. If its parent isn't known, it is the first of its line, and `origin` tells where that
    /// came from. Returns the split, if this is one.
    pub fn add(&mut self, id: u64, parent: u64, born: i64, species: &Arc<str>, origin: impl FnOnce() -> String) -> Option<&mut Split> {
        let known = self.line(parent).map(|at| self.lines[at].clone());
        let before = known.as_ref().and_then(|p| self.split(p.split)).map(|at| &self.splits[at]);
        let fresh = before.is_none_or(|own| own.species != *species);
        let split = match before {
            Some(own) if !fresh => own.id,
            _ => {
                let parent = before.map_or(0, |s| s.id);
                self.splits.push(Split { id, species: species.clone(), born, parent, before: None });
                id
            }
        };
        let origin = known.as_ref().map(|p| p.origin).unwrap_or_else(|| {
            let origin = origin();
            self.origins.iter().position(|o| *o == origin).unwrap_or_else(|| {
                self.origins.push(origin);
                self.origins.len() - 1
            })
        });
        self.lines.push(Line { id, parent: known.map_or(0, |p| p.id), born, split, origin });
        self.splits.last_mut().filter(|_| fresh)
    }

    /// For each line, the place of its parent.
    pub fn parents(&self) -> Vec<Option<usize>> {
        self.lines.iter().map(|l| self.line(l.parent)).collect()
    }

    /// Leave out all but those in `needed` and those where their lines meet, so a long run stays small.
    pub fn prune(&mut self, needed: &HashSet<u64>) {
        let up = self.parents();
        let needed: Vec<bool> = self.lines.iter().map(|l| needed.contains(&l.id)).collect();
        let mut below = vec![0; up.len()];
        for i in (0..up.len()).rev() {
            if let Some(parent) = up[i].filter(|_| needed[i] || below[i] > 0) {
                below[parent] += 1;
            }
        }
        let stays = |i: usize| needed[i] || below[i] > 1;
        // The nearest at or above each that stays.
        let mut nearest: Vec<Option<usize>> = Vec::with_capacity(up.len());
        for (i, parent) in up.iter().enumerate() {
            nearest.push(if stays(i) { Some(i) } else { parent.and_then(|parent| nearest[parent]) });
        }
        let left = (0..up.len()).filter(|i| stays(*i)).map(|i| {
            let parent = up[i].and_then(|parent| nearest[parent]).map_or(0, |p| self.lines[p].id);
            Line { parent, ..self.lines[i].clone() }
        });
        self.lines = left.collect();
        let mut told = vec![false; self.splits.len()];
        for line in &self.lines {
            let mut at = self.split(line.split);
            while let Some(i) = at.filter(|i| !std::mem::replace(&mut told[*i], true)) {
                at = self.split(self.splits[i].parent);
            }
        }
        let mut told = told.into_iter();
        self.splits.retain(|_| told.next() == Some(true));
    }

    /// Forget what came before each split, but for the latest one of each of the living. Those are all that is ever asked about.
    pub fn forget(&mut self, living: impl Iterator<Item = u64>) {
        let latest: HashSet<u64> = living.filter_map(|id| self.line(id)).map(|at| self.lines[at].split).collect();
        self.splits.iter_mut().filter(|s| !latest.contains(&s.id)).for_each(|s| s.before = None);
    }

    /// Whether everything in it leads somewhere, as in a save that isn't damaged.
    pub fn sound(&self) -> bool {
        self.lines.windows(2).all(|w| w[0].id < w[1].id)
            && self.splits.windows(2).all(|w| w[0].id < w[1].id)
            && self.splits.iter().all(|s| s.parent < s.id && (s.parent == 0 || self.split(s.parent).is_some()))
            && self.lines.iter().all(|l| {
                let rooted = l.parent == 0 || self.line(l.parent).is_some();
                l.parent < l.id && rooted && self.split(l.split).is_some() && l.origin < self.origins.len()
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fossil(id: u64, species: &str, born: i64) -> Arc<Fossil> {
        let (found, cause) = (String::new(), String::new());
        let (species, died) = (species.into(), born + 10);
        Arc::new(Fossil {
            id,
            species,
            role: Role::Plant,
            found,
            born,
            died,
            cause,
            generation: 0,
            children: 0,
            size: 1.0,
            eaten: [0.0; 6],
            dna: vec![[0.5; 10]],
        })
    }

    #[test]
    fn thinning_keeps_every_age_and_the_ends_of_each_species() {
        // Ten times as many were found in the last tenth as in all of the time before, and one species is only known from two finds there.
        let mut fossils: Vec<_> = (0..100).map(|n| fossil(n + 1, ["a", "b"][n as usize % 2], n as i64 * 90)).collect();
        fossils.extend((0..1000).map(|n| fossil(n + 200, "c", 9000 + n as i64)));
        fossils.extend([fossil(5000, "rare", 9500), fossil(5001, "rare", 9501)]);
        while fossils.len() > 300 {
            fossils.remove(spare(&fossils, 10_000));
        }
        assert_eq!(fossils.iter().filter(|f| f.born < 9000).count(), 100, "the old ones are not to blame");
        assert_eq!(fossils.iter().filter(|f| &*f.species == "rare").count(), 2);
        let ids: Vec<u64> = fossils.iter().filter(|f| &*f.species == "c").map(|f| f.id).collect();
        assert!(ids.contains(&200) && ids.contains(&1199), "the first and last");
        let widest = ids.windows(2).map(|w| w[1] - w[0]).max().unwrap();
        assert!(widest <= 12, "evenly spread, but {widest} in a row are gone");
        // Even if every species has only one or two, some have to go.
        let odd: Vec<_> = (0..10).map(|n| fossil(n + 1, &format!("s{n}"), 5)).collect();
        assert_eq!(spare(&odd, 10), 0);
    }

    #[test]
    fn pruning_keeps_those_needed_and_where_they_meet() {
        let mut family = Family::default();
        let [a, b]: [Arc<str>; 2] = ["a".into(), "b".into()];
        // 1 → 2 → 3 → (4 → 5, 6 → 7 → 8), 3 → 9, and 10 on its own
        for (id, parent, species) in
            [(1, 0, &a), (2, 1, &a), (3, 2, &b), (4, 3, &b), (5, 4, &b), (6, 3, &a), (7, 6, &b), (8, 7, &a), (9, 3, &a), (10, 0, &a)]
        {
            if let Some(split) = family.add(id, parent, id as i64, species, || if id == 1 { "one" } else { "two" }.into()) {
                split.before = Some(Before::new(id as i64, &vec![[0.5; 10]]));
            }
        }
        assert!(family.sound());
        family.prune(&[5, 8, 10].into());
        let left: Vec<_> = family.lines.iter().map(|l| (l.id, l.parent, l.split, &*family.origins[l.origin])).collect();
        assert_eq!(left, [(3, 0, 3, "one"), (5, 3, 3, "one"), (8, 3, 8, "one"), (10, 0, 10, "two")]);
        // The whole history of the species stays, though not all who lived it.
        assert_eq!(family.splits.iter().map(|s| (s.id, s.parent)).collect::<Vec<_>>(), [(1, 0), (3, 1), (6, 3), (7, 6), (8, 7), (10, 0)]);
        family.forget([5].into_iter());
        assert_eq!(family.splits.iter().filter(|s| s.before.is_some()).map(|s| s.id).collect::<Vec<_>>(), [3]);
        assert!(family.sound());
    }
}
