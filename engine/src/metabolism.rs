//! How a body runs, as opposed to what it is made of. One gene sets all of it, and each trait gains something and costs something.
//!
//! - Metabolic pace: faster feeds, moves, heals and grows more quickly, but burns energy faster still, needs more air and water, and ages sooner.
//! - Muscle power: stronger is faster and fights harder, but pays more for every step.
//! - Energy store: a bigger one outlasts lean times, but costs upkeep even when empty. What is held beyond an ordinary store is fat: heavy, slow,
//!   and a rich meal.
//! - Breeding reserve: waiting for more energy before breeding is safer, but slower.
//! - Child energy: well-fed newborns survive more often, but fewer can be afforded.
//! - Birth size: big newborns are safer and grow up sooner, but fewer can be afforded.
//! - Dormancy: in hard times it can shut down and wait, burning and aging little. But it can't feed much, flee or breed meanwhile, and staying
//!   ready costs upkeep.
use crate::genome::{is_metabolism, Gene, ANGLE, ATTACH, FIELDS, LENGTH, MIRROR, POSITION, REPEAT, WIDTH};
use crate::maths::{pow, sin};
use crate::rules::Rules;
use serde::Serialize;

/// Multiples of the usual for pace and power, and of the build cost for energy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Traits {
    pub metabolic_pace: f64,
    pub muscle_power: f64,
    pub energy_store: f64,
    pub breeding_reserve: f64,
    pub child_energy: f64,
    pub dormancy: f64,
    pub birth_size: f64,
}

/// The first metabolism gene counts, and any others are spares. Without one, everything is ordinary.
pub fn traits(dna: &[Gene], rules: &Rules) -> Traits {
    let r = &rules.metabolism;
    let found = dna.iter().skip(1).find(|g| is_metabolism(g, rules)).copied().unwrap_or([0.5; FIELDS.len()]);
    let raw = |slot: usize| found[slot] * 2.0 - 1.0;
    let store = r.store * pow(r.store_reach, raw(LENGTH));
    Traits {
        metabolic_pace: pow(r.pace_reach, raw(ATTACH)),
        muscle_power: pow(r.power_reach, raw(POSITION)),
        energy_store: store,
        // Neither can ask for more than the body can hold.
        breeding_reserve: (r.breed_at * pow(r.breed_reach, raw(WIDTH))).min(0.9 * store),
        child_energy: (r.child_energy * pow(r.child_reach, raw(MIRROR))).min(store - 1.2),
        dormancy: raw(REPEAT).max(0.0),
        // Angles go round in a circle, so this one rises and falls instead of jumping from one end to the other.
        birth_size: r.birth_size * pow(r.birth_reach, sin(std::f64::consts::PI * raw(ANGLE))),
    }
}
