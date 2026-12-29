//! Worlds as plain data, to save them and go on later exactly as if they had never stopped.
//!
//! Bodies and nerves are grown again from DNA, so only what has happened to a creature is kept. This knows nothing of files: see `app`.
use crate::chronicle::Chronicle;
use crate::genome::Dna;
use crate::living::{Creature, Link, Mark, Remains, Role};
use crate::mersenne::Mersenne;
use crate::museum::{Family, Fossil};
use crate::nerves::Memory;
use crate::partmap::Map;
use crate::rules::Rules;
use crate::settings::Settings;
use crate::terrain::Terrain;
use crate::world::{Niche, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Raise this when a change to the logic of the simulation means that older saves would go on differently. The numbers in the rules are
/// part of a save, so a change to those doesn't matter.
pub const FORMAT: u32 = 2;

/// Makes `Life`, which has all that a creature is made of but its design and form. Those follow from its DNA and size.
macro_rules! life {
    ($($name:ident: $type:ty,)*) => {
        #[derive(Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Life {
            /// Its place in `World::bodies`, which others know it by.
            slot: usize,
            dna: Dna,
            size: f64,
            species: String,
            $($name: $type,)*
        }
        impl Life {
            fn of(slot: usize, c: &Creature) -> Self {
                // All fields are named, so that a new one can't be forgotten here.
                let Creature { design, form, species, $($name,)* } = c.clone();
                Life { slot, dna: design.dna, size: form.size, species: species.to_string(), $($name,)* }
            }
            fn born_again(self, rules: &Rules) -> Creature {
                let Creature { design, form, .. } = Creature::new(self.id, self.dna, Some(self.size), rules);
                Creature { design, form, species: self.species.into(), $($name: self.$name,)* }
            }
        }
    };
}
life! {
    id: u64,
    memory: Memory,
    x: f64,
    y: f64,
    facing: f64,
    generation: i64,
    age: i64,
    children: i64,
    eaten: [f64; 6],
    lost: f64,
    leafy_line: bool,
    first_leaf: bool,
    held: bool,
    clinging: bool,
    habit: Option<Role>,
    grows_at: i64,
    dormant: bool,
    activity: f64,
    rest_until: i64,
    energy_then: f64,
    earned: f64,
    income: f64,
    usual_income: f64,
    last_moved: i64,
    water: f64,
    last_smell: f64,
    fed: f64,
    strain: f64,
    ordeal: f64,
    pace: f64,
    calling: bool,
    clicking: bool,
    choking: f64,
    ache: f64,
    parentage: Vec<u64>,
    parents: Vec<Link>,
    young: Vec<Link>,
    bitten_by: Option<Link>,
    bitten_at: i64,
    health: f64,
    last_health: f64,
    energy: f64,
    lifespan: f64,
    next_breeding: i64,
    bleeding: f64,
    venom: f64,
    seized: f64,
    wounded_by: Vec<u64>,
    worn: f64,
    ripe: f64,
    carrier: Option<Link>,
    carried_at: i64,
    reeling: f64,
    minding: [(Option<Mark>, i64); 2],
    bored: Vec<(Mark, i64)>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kept {
    rules: Rules,
    settings: Settings,
    own_dice: bool,
    dice: Mersenne,
    museum_dice: Mersenne,
    tick: i64,
    births: i64,
    paired: i64,
    lit: bool,
    light_found: Option<i64>,
    next_id: u64,
    next_dead: u64,
    terrain: Terrain,
    /// Those alive, in turn.
    creatures: Vec<Life>,
    /// Empty places, in the order that they became so.
    free: Vec<usize>,
    remains: Vec<Remains>,
    wear: Vec<BTreeMap<String, f64>>,
    /// For each body, the names of the species with it, each with the DNA of its first member.
    species: BTreeMap<String, Vec<(String, Dna)>>,
    fossils: Vec<Arc<Fossil>>,
    family: Family,
    /// Which the first saves of this format lack.
    #[serde(default)]
    chronicle: Chronicle,
    niches: Vec<Niche>,
}

impl World {
    /// All that is needed to go on from here, as JSON.
    pub fn to_json(&self) -> Vec<u8> {
        let kept = Kept {
            rules: (*self.rules).clone(),
            settings: self.settings.clone(),
            own_dice: self.own_dice,
            dice: self.rng.clone(),
            museum_dice: self.museum_rng.clone(),
            tick: self.tick,
            births: self.births,
            paired: self.paired,
            lit: self.lit,
            light_found: self.light_found,
            next_id: self.next_id,
            next_dead: self.next_dead,
            terrain: self.terrain.clone(),
            creatures: self.living.iter().map(|slot| Life::of(*slot, &self.bodies[*slot])).collect(),
            free: self.free.clone(),
            remains: self.remains.clone(),
            wear: self.wear.iter().map(|patch| patch.iter().map(|(kind, worn)| (kind.to_string(), *worn)).collect()).collect(),
            species: self.species.known().map(|(body, types)| (body.clone(), types.clone())).collect(),
            fossils: self.fossils.clone(),
            family: self.family.clone(),
            chronicle: self.chronicle.clone(),
            niches: self.niches.clone(),
        };
        serde_json::to_vec(&kept).expect("it is all plain data")
    }

    /// The world that `to_json` was asked for. It runs on one thread until told otherwise.
    pub fn from_json(json: &[u8]) -> Result<World, String> {
        let mut kept: Kept = serde_json::from_slice(json).map_err(|why| format!("it can’t be read ({why})"))?;
        kept.rules.map = Map::new(&kept.rules.partmap);
        let rules = Arc::new(kept.rules);
        let slots = kept.creatures.len() + kept.free.len();
        let mut filled = vec![false; slots];
        for slot in kept.creatures.iter().map(|c| c.slot).chain(kept.free.iter().copied()) {
            if slot >= slots || std::mem::replace(&mut filled[slot], true) {
                return Err("its creatures are not where they should be".into());
            }
        }
        let placed = |id: u64| kept.family.line(id).is_some();
        if !kept.family.sound() || !kept.creatures.iter().map(|c| c.id).chain(kept.fossils.iter().map(|f| f.id)).all(placed) {
            return Err("its family tree has gaps".into());
        }
        if kept.creatures.iter().any(|c| c.dna.is_empty()) {
            return Err("a creature has no DNA".into());
        }
        let plain = kept.terrain.plain;
        let mut w = World::bare(kept.settings, plain, rules.clone(), kept.dice, kept.terrain);
        if w.wear.len() != kept.wear.len() {
            return Err("its ground has another size".into());
        }
        (w.own_dice, w.museum_rng) = (kept.own_dice, kept.museum_dice);
        (w.tick, w.births, w.paired, w.lit, w.light_found) = (kept.tick, kept.births, kept.paired, kept.lit, kept.light_found);
        (w.next_id, w.next_dead, w.free, w.remains) = (kept.next_id, kept.next_dead, kept.free, kept.remains);
        w.wear = kept.wear.into_iter().map(|patch| patch.into_iter().map(|(kind, worn)| (kind.into(), worn)).collect()).collect();
        for (body, types) in kept.species {
            for (name, first) in types {
                w.species.remember(&body, &name, first);
            }
        }
        (w.fossils, w.family, w.niches, w.chronicle) = (kept.fossils, kept.family, kept.niches, kept.chronicle);
        w.living = kept.creatures.iter().map(|c| c.slot).collect();
        // Nothing has id 0, so nobody takes what stands in an empty place for someone they knew.
        let mut nobody = Creature::new(0, crate::genome::split(&rules.starters.first_cells), Some(1.0), &rules);
        nobody.health = 0.0;
        w.bodies = vec![nobody; slots];
        for life in kept.creatures {
            let slot = life.slot;
            w.bodies[slot] = life.born_again(&rules);
        }
        w.light_up();
        Ok(w)
    }
}
