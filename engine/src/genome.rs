//! DNA: a list of genes, each of which is a few values from 0 up to 1. Every possible list is a valid creature.
use crate::chance::Chance;
use crate::maths::{pow, wrap};
use crate::rules::Rules;

/// What each value of a gene means.
pub const FIELDS: [&str; 9] = ["kind", "attach", "position", "angle", "length", "width", "mirror", "repeat", "hue"];
pub const KIND: usize = 0;
pub const ATTACH: usize = 1;
pub const POSITION: usize = 2;
pub const ANGLE: usize = 3;
pub const LENGTH: usize = 4;
pub const WIDTH: usize = 5;
pub const MIRROR: usize = 6;
pub const REPEAT: usize = 7;
pub const HUE: usize = 8;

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

/// A mutated copy. `rate` scales every chance.
pub fn mutate(dna: &[Gene], rate: f64, rules: &Rules, rng: &mut impl Chance) -> Dna {
    let r = &rules.genome;
    let [duplicate, delete, shift, insert] = r.structural_rates;
    let mut genes = dna.to_vec();
    let rate = rate * mutability(dna);

    if !genes.is_empty() && rng.unit() < duplicate * rate {
        let (start, end) = pick_run(&genes, rng);
        if !spared(&genes, (start, end), rules, rng) {
            let run = genes[start..end].to_vec();
            genes.splice(end..end, run);
        }
    }
    if genes.len() > 1 && rng.unit() < delete * rate {
        let run = pick_run(&genes, rng);
        if !spared(&genes, run, rules, rng) {
            genes.drain(run.0..run.1);
        }
        if genes.is_empty() {
            genes.push(dna[0]); // never delete everything
        }
    }
    if genes.len() > 1 && rng.unit() < shift * rate {
        let moved = genes.remove(rng.below(genes.len()));
        genes.insert(rng.below(genes.len() + 1), moved);
    }
    if rng.unit() < insert * rate {
        let at = rng.below(genes.len() + 1);
        genes.insert(at, random_gene(rng));
    }
    genes.truncate(r.max_genes as usize);

    for (i, g) in genes.iter_mut().enumerate() {
        // The first values of a nerve gene say what is plugged into what, so they change less often. A metabolism gene
        // has only its kind protected, or it would soon turn into something else.
        let steady = match i {
            0 => 0,
            _ if is_nerve(g, rules) => 3,
            _ if is_metabolism(g, rules) => 1,
            _ => 0,
        };
        for (slot, value) in g.iter_mut().enumerate() {
            let roll = rng.unit() / if slot < steady { rate * r.wiring_rate } else { rate };
            if roll < r.reset_rate {
                *value = rng.unit();
            } else if roll < r.reset_rate + r.point_rate {
                *value = nudge(*value, slot, rules, rng);
            }
        }
    }
    genes
}
