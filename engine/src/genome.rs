//! DNA: a list of genes, each of which is a few values from 0 up to 1. Every possible list is a valid creature.
use crate::body::Kind;
use crate::chance::Chance;
use crate::maths::{pow, wrap};
use crate::partmap::{self, enter, outermost, part_at, Place};
use crate::rules::Rules;

/// What each value of a gene means. A body part's place on the map of parts goes by its kind and across.
pub const FIELDS: [&str; 10] = ["kind", "attach", "position", "angle", "length", "width", "mirror", "repeat", "hue", "across"];
pub const KIND: usize = 0;
pub const ATTACH: usize = 1;
pub const POSITION: usize = 2;
pub const ANGLE: usize = 3;
pub const LENGTH: usize = 4;
pub const WIDTH: usize = 5;
pub const MIRROR: usize = 6;
pub const REPEAT: usize = 7;
pub const HUE: usize = 8;
pub const ACROSS: usize = 9;

pub type Gene = [f64; FIELDS.len()];
pub type Dna = Vec<Gene>;

const BELOW_ONE: f64 = 1.0 - 1e-9;

/// Genes from a flat list. A part of a gene left over at the end is ignored.
pub fn split(flat: &[f64]) -> Dna {
    flat.as_chunks().0.to_vec()
}

pub fn is_nerve(g: &Gene, rules: &Rules) -> bool {
    g[KIND] < rules.genome.nerve_below
}

pub fn is_metabolism(g: &Gene, rules: &Rules) -> bool {
    rules.genome.nerve_below <= g[KIND] && g[KIND] < rules.genome.metabolism_below
}

/// Whether a gene makes a body part. The first in DNA is the root trunk, whatever its values.
pub fn is_part(g: &Gene, rules: &Rules) -> bool {
    g[KIND] >= rules.genome.metabolism_below
}

/// Where a gene is on the map of parts.
pub fn place(g: &Gene) -> Place {
    (g[KIND], g[ACROSS])
}

fn put(g: &mut Gene, at: Place) {
    (g[KIND], g[ACROSS]) = at;
}

/// How fast this lineage mutates, from 1/4 to 4 times normal. It is read from a value that means nothing for a root.
pub fn mutability(dna: &[Gene]) -> f64 {
    dna.first().map_or(1.0, |root| pow(4.0, 2.0 * root[ATTACH] - 1.0))
}

pub fn random_gene(rng: &mut impl Chance) -> Gene {
    std::array::from_fn(|_| rng.unit())
}

fn nudge(value: f64, slot: usize, rules: &Rules, rng: &mut impl Chance) -> f64 {
    let mut value = value + rules.genome.point_size * rng.bell();
    if slot == ANGLE || slot == HUE {
        value = wrap(value, 1.0); // these go round in a circle
    } else if value < 0.0 {
        value = -value;
    } else if value >= 1.0 {
        value = 2.0 - value;
    }
    value.clamp(0.0, BELOW_ONE)
}

/// A run of 1 to 3 neighboring genes, so that a limb can be copied with its claw.
fn pick_run(genes: &[Gene], rng: &mut impl Chance) -> (usize, usize) {
    let size = (1 + rng.below(3)).min(genes.len());
    let start = rng.below(genes.len() - size + 1);
    (start, start + size)
}

/// Whether a run is left alone for holding nerve or metabolism genes. The first gene is never either.
fn spared(genes: &[Gene], (start, end): (usize, usize), rules: &Rules, rng: &mut impl Chance) -> bool {
    genes[start.max(1).min(end)..end].iter().any(|g| g[KIND] < rules.genome.metabolism_below) && rng.unit() >= rules.genome.nerve_run_rate
}

/// Put a new mouth at the front end of what it grows on, pointing ahead.
fn face_forward(g: &mut Gene, rules: &Rules, rng: &mut impl Chance) {
    if part_at(place(g), rules) == Some(Kind::Mouth) && rng.unit() < rules.genome.front {
        g[POSITION] = rng.between(0.85, 1.0);
        g[ANGLE] = rng.between(0.45, 0.55);
    }
}

/// A mutated copy. `rate` scales every chance.
pub fn mutate(dna: &[Gene], rate: f64, rules: &Rules, rng: &mut impl Chance) -> Dna {
    let r = &rules.genome;
    let [duplicate, delete, shift, insert] = r.structural_rates;
    let mut genes = dna.to_vec();
    let mut root_at = (!dna.is_empty()).then_some(0); // where the root itself has got to, as opposed to copies of it
    let rate = rate * mutability(dna);

    if !genes.is_empty() && rng.unit() < duplicate * rate {
        let (start, end) = pick_run(&genes, rng);
        if !spared(&genes, (start, end), rules, rng) {
            let run = genes[start..end].to_vec();
            genes.splice(end..end, run); // which comes after the root
        }
    }
    if genes.len() > 1 && rng.unit() < delete * rate {
        let run = pick_run(&genes, rng);
        if !spared(&genes, run, rules, rng) {
            genes.drain(run.0..run.1);
            root_at = (run.0 > 0).then_some(0);
        }
        if genes.is_empty() {
            genes.push(dna[0]); // never delete everything
        }
    }
    if genes.len() > 1 && rng.unit() < shift * rate {
        let from = rng.below(genes.len());
        let moved = genes.remove(from);
        let to = rng.below(genes.len() + 1);
        genes.insert(to, moved);
        root_at = root_at.map(|_| if from == 0 { to } else { (to == 0) as usize });
    }
    let mut fresh = vec![false; genes.len()]; // parts that start at a border, and stay there for now
    if rng.unit() < insert * rate {
        let mut new = random_gene(rng);
        if is_part(&new, rules) {
            let at = outermost(place(&new), rules);
            put(&mut new, at);
        }
        let at = rng.below(genes.len() + 1);
        genes.insert(at, new);
        fresh.insert(at, true);
        root_at = root_at.map(|root| root + (at <= root) as usize);
    }
    genes.truncate(r.max_genes as usize);
    let mut root = dna.first().copied();
    for i in 1..genes.len() {
        // The place of a copy of the root meant something else until now.
        if Some(genes[i]) == root && is_part(&genes[i], rules) {
            let at = outermost(place(&genes[i]), rules);
            put(&mut genes[i], at);
            fresh[i] = true;
            if root_at == Some(i) {
                root = Some(genes[i]); // in 0.1, copies further on are then no longer known for what they are
            }
        }
    }

    for (i, g) in genes.iter_mut().enumerate() {
        let (part, old, sort) = (i > 0 && is_part(g, rules), place(g), (is_nerve(g, rules), is_metabolism(g, rules)));
        // The first values of a nerve gene say what is plugged into what, so they change less often. A metabolism gene
        // has only its kind protected, as every other value of it is a trait.
        let steady = match i {
            0 => 0,
            _ if is_nerve(g, rules) => 3,
            _ if is_metabolism(g, rules) => 1,
            _ => 0,
        };
        for (slot, value) in g.iter_mut().enumerate() {
            let roll = rng.unit() / if slot < steady { rate * r.wiring_rate } else { rate };
            if part && (slot == KIND || slot == ACROSS) {
                if roll < r.drift_rate && !fresh[i] {
                    *value += r.drift_size * rng.bell(); // the map has no edges, so this can go over one
                }
            } else if roll < r.reset_rate {
                *value = rng.unit();
            } else if roll < r.reset_rate + r.point_rate {
                *value = nudge(*value, slot, rules, rng);
            }
        }
        if !part {
            if i > 0 && (is_nerve(g, rules), is_metabolism(g, rules)) != sort {
                g[KIND] = old.0; // nerves, metabolism and body parts never turn into one another
            }
            continue;
        }
        put(g, partmap::wrap(place(g), &rules.partmap));
        if part_at(place(g), rules) != part_at(old, rules) {
            put(g, enter(old, place(g), rules)); // a new kind of part starts from next to nothing
            face_forward(g, rules, rng);
        } else if fresh[i] {
            face_forward(g, rules, rng);
        }
    }
    genes
}
