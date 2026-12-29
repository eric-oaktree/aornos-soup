//! The map of body parts: what kind of part a gene makes, and how far it is developed.
//!
//! Each gene has a place on a square, which is divided into a region for every kind of part. A part is full size around the middle of its
//! region and next to nothing at the border, so to become something else it first dwindles, and then starts again as the least of its new
//! kind. The square has no edges: whatever goes off one side comes back on the other. Genes that aren't body parts are not on it.
//!
//! A place belongs to the region whose site is nearest, by squared distance less the region's weight.
use crate::body::{Kind, Kind::*, KINDS};
use crate::maths::{hypot, wrap as around};
use crate::rules::{Partmap, Rules};

/// The kinds in the order that places are compared with them.
#[rustfmt::skip]
pub const REGION_ORDER: [Kind; KINDS.len()] = [
    Trunk, Holdfast, Tentacle, Filter, Flagellum, Leaf, Gill, Fin, Threads, Spike, Scales, Limb, Whisker, Fruit, Gland, Mouth, Ear, Claw,
    Root, Antenna, Wood, Armor, Eye,
];

/// Across, from where body parts begin up to 1, and up, from 0 to 1.
pub type Place = (f64, f64);

/// What follows from the regions, worked out once. Both are in `REGION_ORDER`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Map {
    /// The lines round each region, as (normal across, normal up, distance) from its site: inside, a step times the normal is less.
    borders: Vec<Vec<(f64, f64, f64)>>,
    /// How far the middle of each is from its nearest border.
    deepest: Vec<f64>,
}

impl Map {
    pub fn new(r: &Partmap) -> Self {
        let lines = |mine: &[f64; 5]| {
            let mut lines = vec![];
            for other in &r.regions {
                let (across, up) = way((mine[0], mine[1]), (other[0], other[1]), r);
                for over in [-r.wide, 0.0, r.wide] {
                    for along in [-r.high, 0.0, r.high] {
                        let apart = hypot(across + over, up + along);
                        if apart > 1e-9 {
                            let far = (apart * apart - other[2] + mine[2]) / 2.0 / apart;
                            lines.push(((across + over) / apart, (up + along) / apart, far));
                        }
                    }
                }
            }
            lines
        };
        let mut map = Map { borders: r.regions.iter().map(lines).collect(), deepest: vec![] };
        map.deepest = (0..r.regions.len()).map(|region| map.depth(region, middle(region, r), r)).collect();
        map
    }

    /// How far a place in this region is from the nearest border.
    fn depth(&self, region: usize, at: Place, r: &Partmap) -> f64 {
        let (x, y) = way(site(region, r), at, r);
        self.borders[region].iter().map(|(across, up, far)| far - x * across - y * up).fold(f64::INFINITY, f64::min)
    }

    /// A place at the border of a region, moved just inside.
    fn inside(&self, region: usize, (x, y): Place, r: &Partmap) -> Place {
        let (across, up) = way((x, y), middle(region, r), r);
        let (mut least, mut most) = (0.0, 1.0); // share of the way to the middle
        for _ in 0..20 {
            let half = (least + most) / 2.0;
            if self.depth(region, (x + across * half, y + up * half), r) < r.edge {
                least = half;
            } else {
                most = half;
            }
        }
        wrap((x + across * most, y + up * most), r)
    }
}

/// The place on the map that this comes to, once whatever is over an edge has come back on the other side.
pub fn wrap((x, y): Place, r: &Partmap) -> Place {
    let (x, y) = (r.left + around(x - r.left, r.wide), around(y, r.high));
    (if x < 1.0 { x } else { r.left }, if y < 1.0 { y } else { 0.0 }) // rounding can leave either right at the edge
}

/// Across and up from one place to another, the short way round.
fn way(start: Place, end: Place, r: &Partmap) -> Place {
    let (across, up) = (end.0 - start.0, end.1 - start.1);
    (across - r.wide * (across / r.wide).round_ties_even(), up - r.high * (up / r.high).round_ties_even())
}

fn site(region: usize, r: &Partmap) -> Place {
    (r.regions[region][0], r.regions[region][1])
}
fn middle(region: usize, r: &Partmap) -> Place {
    (r.regions[region][3], r.regions[region][4])
}

fn region_at((x, y): Place, r: &Partmap) -> Option<usize> {
    if x < r.left {
        return None;
    }
    let (mut best, mut least) = (None, f64::INFINITY);
    for (region, [to_x, to_y, weight, ..]) in r.regions.iter().enumerate() {
        let (across, up) = ((x - to_x).abs(), (y - to_y).abs());
        let (across, up) = (across.min(r.wide - across), up.min(r.high - up));
        let gap = across * across + up * up - weight;
        if gap < least {
            (best, least) = (Some(region), gap);
        }
    }
    best
}

/// The kind of part that a gene at this place makes, or none for one that isn't on the map.
pub fn part_at(at: Place, rules: &Rules) -> Option<Kind> {
    region_at(at, &rules.partmap).map(|region| REGION_ORDER[region])
}

/// The length and width of a part from this place, as a share of full size.
pub fn development(at: Place, rules: &Rules) -> f64 {
    let r = &rules.partmap;
    let region = region_at(at, r).expect("only parts develop");
    let depth = rules.map.depth(region, at, r).max(0.0) / rules.map.deepest[region];
    r.rudiment + (1.0 - r.rudiment) * (depth / r.full_from).min(1.0)
}

/// Where a gene that moved from `old` to another region at `new` stops: at the border it came in by.
pub fn enter(old: Place, new: Place, rules: &Rules) -> Place {
    let r = &rules.partmap;
    let (region, (across, up)) = (region_at(new, r), way(old, new, r));
    let (mut out, mut into) = (0.0, 1.0);
    for _ in 0..30 {
        let half = (out + into) / 2.0;
        if region_at(wrap((old.0 + across * half, old.1 + up * half), r), r) == region {
            into = half;
        } else {
            out = half;
        }
    }
    rules.map.inside(region.expect("parts stay on the map"), (old.0 + across * into, old.1 + up * into), r)
}

/// The place at the nearest border of the region that this place is in, where a part starts that never was.
pub fn outermost(at: Place, rules: &Rules) -> Place {
    let r = &rules.partmap;
    let region = region_at(at, r).expect("only parts are on the map");
    let from = way(site(region, r), at, r);
    let (mut nearest, mut least) = ((0.0, 0.0, 0.0), f64::INFINITY);
    for line in &rules.map.borders[region] {
        let gap = line.2 - from.0 * line.0 - from.1 * line.1;
        if gap < least {
            (nearest, least) = (*line, gap);
        }
    }
    rules.map.inside(region, (at.0 + nearest.0 * least, at.1 + nearest.1 * least), r)
}
