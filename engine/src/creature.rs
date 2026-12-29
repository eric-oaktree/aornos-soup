//! What DNA makes of a creature: its `Design`, which never changes, and its `Form`, which does as it grows.
//!
//! What happens to it in the world will be kept apart from both, as it changes every tick.
use crate::body::{self, bounds, grow, marking_of, plan, Kind, Marking, Part, Sight, Vitals, COLORS, KINDS};
use crate::genome::{Dna, HUE, KIND, MIRROR, POSITION};
use crate::maths::{cos, degrees, direction, hypot, pow, side, sin};
use crate::metabolism::{traits, Traits};
use crate::nerves::Nerves;
use crate::rules::Rules;

#[derive(Clone, Debug, PartialEq)]
pub struct Design {
    pub dna: Dna,
    /// At full size.
    pub parts: Vec<Part>,
    pub plan: [u8; KINDS.len()],
    pub traits: Traits,
    pub nerves: Nerves,
    /// What it can do full-grown, which is also what it is named for.
    pub adult: Vitals,
    pub adult_cost: f64,
    /// Near 1 for a speck, 0 for most animals, whatever its age.
    pub tiny: f64,
    /// The energy it needs to breed, in multiples of its build cost.
    pub breed_at: f64,
    /// The space its seeds need, and how far they fly.
    pub spacing: f64,
    pub seed_range: f64,
    /// How long it can live, compared with the usual, and typically does, in ticks.
    pub years: f64,
    pub longevity: f64,
    /// How fast it takes in food of any kind, light included.
    pub appetite: f64,
    pub thirst: f64,
    pub marking: Option<Marking>,
    pub hue: f64,
    pub color: usize,
    pub can_act: bool,
    /// With only innate nerves and no nose, all it can feel is how it is doing.
    pub simple: bool,
}

impl Design {
    /// The DNA must have at least one gene.
    pub fn new(dna: Dna, rules: &Rules) -> Self {
        let (r, root) = (&rules.creatures, dna[0]);
        let parts = grow(&dna, rules);
        let traits = traits(&dna, rules);
        let nerves = Nerves::new(&dna, rules);
        let adult = Vitals::new(&parts, &Sight::new(&parts, rules), &traits, rules);
        let tiny = 1.0 / (1.0 + pow(adult.mass / r.speck, 4.0));
        // Some values that mean nothing for a root trunk set how a plant spreads and how long it can live.
        let years = pow(r.life_reach, 2.0 * root[KIND] - 1.0);
        let moves = adult.speed != 0.0 || adult.swim != 0.0;
        Design {
            plan: plan(&parts),
            adult_cost: adult.mass * r.build_cost * (1.0 - r.speck_saves * tiny),
            tiny,
            // It must at least afford the child.
            breed_at: traits.breeding_reserve.max(1.0 + traits.child_energy),
            spacing: 2.0 * r.sprout_gap * root[POSITION],
            seed_range: r.scatter * pow(r.seed_reach, 2.0 * root[MIRROR] - 1.0),
            years,
            longevity: r.lifespan * years / pow(traits.metabolic_pace, rules.metabolism.pace_ages),
            appetite: pow(traits.metabolic_pace, rules.metabolism.pace_feeds),
            thirst: pow(traits.metabolic_pace, rules.metabolism.pace_thirst),
            marking: marking_of(parts[0].marking, rules),
            hue: root[HUE],
            color: (root[HUE] * COLORS as f64) as usize,
            can_act: moves || nerves.grown && adult.bite != 0.0,
            simple: !nerves.grown && adult.smell_range == 0.0,
            parts,
            traits,
            nerves,
            adult,
            dna,
        }
    }
}

/// A body at some share of its full weight. Every part is there from the start, but small.
#[derive(Clone, Debug, PartialEq)]
pub struct Form {
    pub size: f64,
    /// Bodies are flat, so weight goes with the square of length.
    pub scale: f64,
    pub vitals: Vitals,
    pub sight: Sight,
    /// In world units.
    pub radius: f64,
    pub build_cost: f64,
    pub upkeep: f64,
    /// The share of that which goes to its leaves, and so is saved while they are gone.
    pub leaf_upkeep: f64,
    pub is_plant: bool,
    pub layout: Layout,
}

/// Where the parts that feed it are, in world units from its middle, as if it faced along x.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    pub mouths: Vec<Jaws>,
    pub stings: Vec<Line>,
    pub threads: Vec<Line>,
    /// How far out the farthest tip of either of those is.
    pub span: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jaws {
    pub x: f64,
    pub y: f64,
    /// Half its width.
    pub gape: f64,
    /// Its share of all the jaws of its body.
    pub share: f64,
    /// The way it points, in degrees.
    pub points: f64,
}

/// From base to tip.
pub type Line = [f64; 4];

/// Something as seen from the middle of a body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub distance: f64,
    /// In degrees, whichever way the body faces.
    pub direction: f64,
    pub radius: f64,
}

impl Spot {
    /// Its place as if the body faced along x.
    fn seen(self, facing: f64) -> (f64, f64) {
        let turned = (self.direction - facing).to_radians();
        (cos(turned) * self.distance, sin(turned) * self.distance)
    }
}

/// How close to a part something has to be to touch it.
fn within(from: (f64, f64), to: (f64, f64), reach: f64) -> bool {
    hypot(from.0 - to.0, from.1 - to.1) <= reach
}

impl Layout {
    fn new(parts: &[Part], x: f64, y: f64, scale: f64) -> Self {
        let at = |spot: (f64, f64)| ((spot.0 - x) * scale, (spot.1 - y) * scale);
        let mouths = || parts.iter().filter(|p| p.kind == Kind::Mouth);
        let total: f64 = mouths().map(|p| p.length * p.width).sum();
        let total = if total > 0.0 { total } else { 1.0 };
        let jaws = |p: &Part| {
            let (x, y) = at(p.along(1.0));
            Jaws { x, y, gape: p.width * scale / 2.0, share: p.length * p.width / total, points: degrees(p.angle) }
        };
        let lines = |kind: Kind| -> Vec<Line> {
            let line = |p: &Part| {
                let (from, to) = (at((p.x, p.y)), at(p.along(1.0)));
                [from.0, from.1, to.0, to.1]
            };
            parts.iter().filter(|p| p.kind == kind).map(line).collect()
        };
        let (stings, threads) = (lines(Kind::Tentacle), lines(Kind::Threads));
        let span = stings.iter().chain(&threads).fold(0.0, |far: f64, l| far.max(hypot(l[2], l[3])));
        Layout { mouths: mouths().map(jaws).collect(), stings, threads, span }
    }

    /// The share of its jaws that touch something.
    pub fn mouthing(&self, spot: Spot, facing: f64, rules: &Rules) -> f64 {
        if self.mouths.is_empty() {
            return 0.0;
        }
        let at = spot.seen(facing);
        let on = |m: &&Jaws| within(at, (m.x, m.y), spot.radius + m.gape + rules.creatures.touch);
        self.mouths.iter().filter(on).fold(0.0, |total, m| total + m.share).min(1.0)
    }

    /// How far its nearest mouth is from something, as (gap, direction in degrees). The gap is 0 if a mouth is on it.
    pub fn short_of(&self, spot: Spot, facing: f64, rules: &Rules) -> (f64, f64) {
        let (x, y) = spot.seen(facing);
        let mut nearest: Option<(f64, f64)> = None;
        for m in &self.mouths {
            let gap = (hypot(x - m.x, y - m.y) - spot.radius - m.gape - rules.creatures.touch).max(0.0);
            let found = (gap, direction(x - m.x, y - m.y) + facing);
            if nearest.is_none_or(|least| found < least) {
                nearest = Some(found);
            }
        }
        nearest.unwrap_or((0.0, spot.direction))
    }

    /// How far to turn, in degrees, to point the handiest mouth in this direction.
    pub fn turn_to(&self, direction: f64, facing: f64) -> f64 {
        let mut least: Option<f64> = None;
        for turn in self.mouths.iter().map(|m| side(direction - facing - m.points)) {
            if least.is_none_or(|l| turn.abs() < l.abs()) {
                least = Some(turn);
            }
        }
        least.unwrap_or(0.0)
    }
}

/// The share of these parts that touch something.
pub fn entangles(lines: &[Line], spot: Spot, facing: f64, rules: &Rules) -> f64 {
    if lines.is_empty() {
        return 0.0;
    }
    let (x, y) = spot.seen(facing);
    let touches = |[from_x, from_y, to_x, to_y]: &&Line| {
        let (across, up) = (to_x - from_x, to_y - from_y);
        let long = across * across + up * up;
        let along = ((x - from_x) * across + (y - from_y) * up) / if long != 0.0 { long } else { 1.0 };
        let along = along.clamp(0.0, 1.0);
        hypot(x - from_x - across * along, y - from_y - up * along) <= spot.radius + rules.creatures.touch
    };
    lines.iter().filter(touches).count() as f64 / lines.len() as f64
}

impl Form {
    pub fn new(design: &Design, size: f64, rules: &Rules) -> Self {
        let (r, m) = (&rules.creatures, &rules.metabolism);
        let scale = size.sqrt();
        let parts: Vec<Part> = design.parts.iter().map(|p| if size == 1.0 { *p } else { p.scaled(scale) }).collect();
        let sight = Sight::new(&parts, rules);
        let v = if size == 1.0 { design.adult } else { Vitals::new(&parts, &sight, &design.traits, rules) };
        let [left, top, right, bottom] = bounds(&parts);
        let basic = r.base_upkeep * v.mass / (v.mass + r.base_mass) + v.upkeep * r.upkeep_rate + design.nerves.cost as f64 * r.nerve_upkeep;
        let leaf_upkeep = v.leafage * v.mass * rules.body.upkeep[Kind::Leaf as usize] / 10.0 * r.upkeep_rate / basic;
        let spared = if design.years > 1.0 { (r.wood_lasts * v.woody + r.roots_last * v.buried).min(1.0) } else { 0.0 };
        let upkeep = basic
            * if design.marking.is_some() { 1.0 + r.pigment } else { 1.0 }
            * pow(design.years, r.repair * (1.0 - spared))
            * (v.traits.metabolic_pace
                * (1.0 + m.store_upkeep * (v.traits.energy_store / m.store - 1.0))
                * (1.0 + m.dormant_upkeep * v.traits.dormancy));
        Form {
            size,
            scale,
            radius: ((right - left).max(bottom - top) / 2.0 * r.scale * 0.8).max(3.0),
            build_cost: v.mass * r.build_cost * (1.0 - r.speck_saves * design.tiny),
            upkeep,
            leaf_upkeep,
            is_plant: v.is_plant(),
            layout: Layout::new(&parts, (left + right) / 2.0, (top + bottom) / 2.0, r.scale),
            sight,
            vitals: v,
        }
    }
}

/// The kinds of part it has.
pub fn kinds(plan: &[u8; KINDS.len()]) -> body::Kinds {
    body::Kinds(plan.iter().enumerate().filter(|(_, count)| **count > 0).fold(0, |set, (i, _)| set | 1 << i))
}
