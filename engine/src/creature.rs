//! What DNA makes of a creature: its `Design`, which never changes, and its `Form`, which does as it grows.
//!
//! What happens to it in the world will be kept apart from both, as it changes every tick.
use crate::body::{self, bounds, grow, marking_of, plan, Kind, Marking, Part, Sight, Vitals, COLORS, KINDS};
use crate::genome::{Dna, HUE, KIND, MIRROR, POSITION};
use crate::maths::pow;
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
            sight,
            vitals: v,
        }
    }
}

/// The kinds of part it has.
pub fn kinds(plan: &[u8; KINDS.len()]) -> body::Kinds {
    body::Kinds(plan.iter().enumerate().filter(|(_, count)| **count > 0).fold(0, |set, (i, _)| set | 1 << i))
}
