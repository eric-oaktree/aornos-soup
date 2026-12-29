//! Two parents: how alike their DNA is, and how to mix it.
//!
//! The two sets of genes are laid side by side, matching what does the same job in both. The child copies one parent's genes and now
//! and then crosses over to the other's, only where they match, so that a claw stays with its limb and a neuron with its wires.
use crate::body::{kind_of, Kind};
use crate::chance::Chance;
use crate::genome::{is_metabolism, is_nerve, Dna, Gene};
use crate::maths::pow;
use crate::nerves::{token, Token};
use crate::rules::Rules;

/// What a gene does, leaving out how well or how much.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Job {
    Root,
    Nerve(Token),
    Metabolism,
    Part(Kind),
}

fn jobs(genes: &[Gene], rules: &Rules) -> Vec<Job> {
    let job = |(i, g): (usize, &Gene)| match i {
        0 => Job::Root,
        _ if is_nerve(g, rules) => Job::Nerve(token(g, rules)),
        _ if is_metabolism(g, rules) => Job::Metabolism,
        _ => Job::Part(kind_of(g, rules).expect("it is on the map")),
    };
    genes.iter().enumerate().map(job).collect()
}

/// The longest run of jobs found in both lists in the same order, as pairs of places.
fn matches(a: &[Job], b: &[Job]) -> Vec<(usize, usize)> {
    let wide = b.len() + 1;
    let mut best = vec![0u16; (a.len() + 1) * wide];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            best[i * wide + j] =
                if a[i] == b[j] { best[(i + 1) * wide + j + 1] + 1 } else { best[(i + 1) * wide + j].max(best[i * wide + j + 1]) };
        }
    }
    let (mut pairs, mut i, mut j) = (vec![], 0, 0);
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            pairs.push((i, j));
            (i, j) = (i + 1, j + 1);
        } else if best[(i + 1) * wide + j] >= best[i * wide + j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    pairs
}

/// The share of two creatures' genes that match, 0 to 1.
pub fn likeness(mine: &[Gene], theirs: &[Gene], rules: &Rules) -> f64 {
    let (a, b) = (jobs(mine, rules), jobs(theirs, rules));
    2.0 * matches(&a, &b).len() as f64 / (a.len() + b.len()) as f64
}

/// How likely two creatures this alike are to have a child when they try.
pub fn chance(alike: f64, rules: &Rules) -> f64 {
    pow(alike, rules.mating.picky)
}

/// DNA made from two parents', before any mutation.
pub fn mix(mine: &[Gene], theirs: &[Gene], rules: &Rules, rng: &mut impl Chance) -> Dna {
    let parents = [mine, theirs];
    let mut pairs = matches(&jobs(mine, rules), &jobs(theirs, rules));
    pairs.push((mine.len(), theirs.len()));
    let mut side = rng.below(2);
    let mut genes = vec![];
    for ends in pairs.windows(2) {
        if rng.unit() < rules.mating.cross_rate {
            side = 1 - side;
        }
        // The matching gene, then whatever this parent has before the next match.
        let [here, after] = [ends[0], ends[1]].map(|(a, b)| if side == 0 { a } else { b });
        genes.extend(&parents[side][here..after]);
    }
    genes
}
