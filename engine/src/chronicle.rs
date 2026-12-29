//! What really happened in a world, beside what its fossils show: counts over time, when each ability first appeared, and the record
//! holders, most of which never became fossils.
//!
//! None of it changes what happens in the world.
use crate::body::Kind;
use crate::creature::Design;
use crate::living::{Creature, Role, Source};
use crate::museum::Fossil;
use crate::rules::Rules;
use crate::world::World;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;

type Has = fn(&Creature, &Rules) -> bool;
type Measure = fn(&Creature) -> f64;

fn ate(c: &Creature, source: Source) -> f64 {
    c.eaten[source as usize]
}

fn has(c: &Creature, kind: Kind) -> bool {
    c.design.plan[kind as usize] > 0
}

/// What to look out for the first of.
pub const ABILITIES: [(&str, Has); 47] = [
    ("a mouth", |c, _| c.vitals().bite > 0.0),
    ("a meal of living plants", |c, _| ate(c, Source::Plants) > 0.0),
    ("a meal of living animals", |c, _| ate(c, Source::Animals) > 0.0),
    ("a meal of remains", |c, _| ate(c, Source::Remains) > 0.0),
    ("leaves", |c, _| c.vitals().light > 0.0),
    ("a mouth, in a line that never had leaves", |c, _| !c.leafy_line && c.vitals().bite > 0.0),
    ("an eater with no leaves", |c, _| c.vitals().bite > 0.0 && c.vitals().light == 0.0),
    ("roots", |c, _| c.vitals().roots > 0.0),
    ("a body that can swim", |c, _| c.vitals().swim > 0.3),
    ("a body that can walk", |c, _| c.vitals().speed > 0.3),
    ("eyes", |c, _| c.vitals().vision_range > 0.0),
    ("a sense of smell", |c, _| c.vitals().smell_range > 0.0),
    ("spikes", |c, _| c.vitals().attack > 0.0),
    ("armor", |c, _| c.vitals().armor > 0.0),
    ("wood", |c, _| c.vitals().woody > 0.0),
    ("scales", |c, _| c.vitals().scales > 0.0),
    ("poison", |c, _| c.vitals().poison > 0.0),
    ("an antidote", |c, _| c.vitals().antidote > 0.0),
    ("a bitter bluff", |c, _| bluffs(c)),
    ("a scent mask", |c, _| c.vitals().masked > 0.0),
    ("a scent lure", |c, _| c.vitals().lure > 0.0),
    ("a stink", |c, _| c.vitals().stink > 0.0),
    ("ears", |c, _| c.vitals().hearing > 0.0),
    ("whiskers", |c, _| has(c, Kind::Whisker)),
    ("tentacles", |c, _| c.vitals().sting > 0.0),
    ("threads that live on the dead", |c, _| c.vitals().threads > 0.0),
    ("a holdfast", |c, _| has(c, Kind::Holdfast)),
    ("fruit", |c, _| c.vitals().fruit > 0.0),
    ("seeds carried by an animal", |c, _| c.carrier.is_some()),
    ("a nose for direction", |c, _| c.vitals().smell_sides > 0.0),
    ("an alarm call", |c, _| c.calling),
    ("echolocation", |c, _| c.clicking && c.vitals().hearing > 0.0),
    ("a fast metabolism", |c, _| c.design.traits.metabolic_pace >= 1.4),
    ("a slow metabolism", |c, _| c.design.traits.metabolic_pace <= 0.7),
    ("a big store of energy", |c, _| c.design.traits.energy_store >= 6.0),
    ("a child of two parents", |c, _| c.parentage.len() > 1),
    ("dormancy", |c, _| c.dormant),
    ("a kind that lives 5,000 ticks", |c, _| c.design.longevity >= 5000.0),
    ("nerves of its own that move the body", |c, _| c.design.can_act && c.design.nerves.steers),
    ("nerves of its own that work the mouth", |c, _| c.design.nerves.bites && c.vitals().bite > 0.0),
    ("a mixed feeder", |c, rules| c.role(rules) == Role::Mixed),
    ("a grazer", |c, rules| c.role(rules) == Role::Grazer),
    ("a hunter", |c, rules| c.role(rules) == Role::Hunter),
    ("a scavenger", |c, rules| c.role(rules) == Role::Scavenger),
    ("a broth feeder", |c, rules| c.role(rules) == Role::Soaker),
    ("a fruit eater", |c, rules| c.role(rules) == Role::Fruiter),
    ("more than one neuron", |c, _| c.design.nerves.neurons.len() > 1),
];

/// What records are kept of.
pub const FEATS: [(&str, Measure); 8] = [
    ("most children", |c| c.children as f64),
    ("longest life", |c| c.age as f64),
    ("largest body", |c| c.vitals().mass),
    ("most energy from living plants", |c| ate(c, Source::Plants)),
    ("most energy from living animals", |c| ate(c, Source::Animals)),
    ("most energy from remains", |c| ate(c, Source::Remains)),
    ("most energy from fruit", |c| ate(c, Source::Fruit)),
    ("most energy from broth", |c| ate(c, Source::Broth)),
];

fn bluffs(c: &Creature) -> bool {
    c.vitals().bitter > 0.0 && c.vitals().poison == 0.0
}

/// The state of a world in numbers, each with its name. All but the first few are counts of the living unless they say otherwise.
pub fn sample(w: &World) -> Vec<(&'static str, f64)> {
    let rules = &*w.rules;
    let living: Vec<&Creature> = w.living.iter().map(|i| &w.bodies[*i]).collect();
    let plants: Vec<&Creature> = living.iter().copied().filter(|c| c.role(rules).lives_on_light()).collect();
    let count = |is: &dyn Fn(&Creature) -> bool| living.iter().filter(|c| is(c)).count() as f64;
    let mean = |some: &[&Creature], value: &dyn Fn(&Creature) -> f64| {
        if some.is_empty() {
            0.0
        } else {
            some.iter().map(|c| value(c)).sum::<f64>() / some.len() as f64
        }
    };
    let way = |role: Role| count(&|c| c.role(rules) == role);
    let earned: Vec<f64> = (0..6).map(|source| living.iter().map(|c| c.eaten[source]).sum()).collect();
    let total = earned.iter().sum::<f64>().max(f64::MIN_POSITIVE);
    let from = |source: Source| 100.0 * earned[source as usize] / total;
    let trait_ = |value: fn(&Design) -> f64| mean(&living, &|c| value(&c.design));
    let (rooted, rootless): (Vec<&Creature>, Vec<&Creature>) = living.iter().partition(|c| c.vitals().roots > 0.0);
    let dead = |value: &dyn Fn(f64, f64) -> f64| w.remains.iter().map(|r| value(r.mass * r.left(), r.woody)).sum::<f64>();
    let t = &w.terrain;
    let marked = |hides: bool| count(&|c| c.design.marking.is_some_and(|m| m.camouflages() == hides));
    let found = vec![
        ("tick", w.tick as f64),
        ("alive", living.len() as f64),
        ("plants", way(Role::Plant)),
        ("mixed feeders", way(Role::Mixed)),
        ("grazers", way(Role::Grazer)),
        ("hunters", way(Role::Hunter)),
        ("scavengers", way(Role::Scavenger)),
        ("broth feeders", way(Role::Soaker)),
        ("fruit eaters", way(Role::Fruiter)),
        ("in water", count(&|c| t.depth[t.tile(c.x, c.y, rules)] > 0.0)),
        ("never leafy", count(&|c| !c.leafy_line)),
        ("mouths", count(&|c| c.vitals().bite > 0.0)),
        ("leafy mouths", count(&|c| c.vitals().bite > 0.0 && c.vitals().light > 0.0)),
        ("swimmers", count(&|c| c.vitals().swim > 0.3)),
        ("rooted", rooted.len() as f64),
        ("steering", count(&|c| c.design.can_act && c.design.nerves.steers)),
        ("eyed", count(&|c| c.vitals().vision_range > 0.0)),
        ("eared", count(&|c| c.vitals().hearing > 0.0)),
        ("woody", count(&|c| c.vitals().woody > 0.0)),
        ("scaly", count(&|c| c.vitals().scales > 0.0)),
        ("poisonous", count(&|c| c.vitals().poison > 0.0)),
        ("bluffing", count(&bluffs)),
        ("spotted", marked(true)),
        ("striped", marked(false)),
        ("young", count(&|c| !c.grown())),
        ("dormant", count(&|c| c.dormant)),
        ("mean mass", mean(&living, &|c| c.vitals().mass)),
        ("mean genes", mean(&living, &|c| c.design.dna.len() as f64)),
        ("% from light", from(Source::Light)),
        ("% from plants", from(Source::Plants)),
        ("% from fruit", from(Source::Fruit)),
        ("% from animals", from(Source::Animals)),
        ("% from remains", from(Source::Remains)),
        ("% from broth", from(Source::Broth)),
        ("% births with two parents", 100.0 * w.paired as f64 / w.births.max(1) as f64),
        ("dead mass", dead(&|mass, _| mass)),
        ("dead wood", dead(&|mass, woody| mass * woody)),
        ("fertility", t.fertility.iter().sum::<f64>() / t.fertility.len() as f64),
        ("broth", t.broth.iter().sum()),
        ("daylight", w.daylight()),
        ("plant spacing", mean(&plants, &|c| c.design.spacing)),
        ("seed range", mean(&plants, &|c| c.design.seed_range)),
        ("rooted lifespan", mean(&rooted, &|c| c.design.longevity)),
        ("other lifespan", mean(&rootless, &|c| c.design.longevity)),
        ("metabolic pace", trait_(|d| d.traits.metabolic_pace)),
        ("muscle power", trait_(|d| d.traits.muscle_power)),
        ("energy store", trait_(|d| d.traits.energy_store)),
        ("breeding reserve", trait_(|d| d.traits.breeding_reserve)),
        ("child energy", trait_(|d| d.traits.child_energy)),
        ("dormancy", trait_(|d| d.traits.dormancy)),
        ("birth size", trait_(|d| d.traits.birth_size)),
    ];
    found.into_iter().map(|(name, value)| (name, (value * 100.0).round() / 100.0)).collect()
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chronicle {
    /// The tick of the first look, later than the start for a world saved before there were chronicles.
    pub since: Option<i64>,
    /// Ticks between the samples kept, or 0 before the first.
    gap: i64,
    /// What `sample` told, name by name, each value with its tick.
    pub samples: Vec<(i64, BTreeMap<String, f64>)>,
    /// Of each ability seen, the tick it was first seen, and the tick when a whole group first had it.
    pub firsts: BTreeMap<String, (i64, Option<i64>)>,
    /// Of each of `FEATS`, the best few with their scores. They are kept as if they were fossils.
    pub champions: BTreeMap<String, Vec<(f64, Arc<Fossil>)>>,
    /// When a way of life had died out and wanderers came, with its role and whether it lives in water.
    pub arrivals: Vec<(i64, Role, bool)>,
}

impl Chronicle {
    /// Note the state of the world.
    pub fn look(&mut self, w: &World) {
        let r = &w.rules.chronicle;
        self.since.get_or_insert(w.tick);
        for (ability, has) in ABILITIES {
            let seen = self.firsts.get(ability).copied();
            if seen.is_some_and(|(_, group)| group.is_some()) {
                continue;
            }
            let count = w.living.iter().filter(|i| has(&w.bodies[**i], &w.rules)).count();
            if count > 0 {
                let group = (count >= r.group as usize).then_some(w.tick);
                self.firsts.insert(ability.into(), (seen.map_or(w.tick, |s| s.0), group));
            }
        }
        self.gap = self.gap.max(r.every as i64);
        if w.tick % self.gap == 0 {
            self.samples.push((w.tick, sample(w).into_iter().map(|(name, value)| (name.to_string(), value)).collect()));
            if self.samples.len() > r.max_samples as usize {
                self.gap *= 2;
                self.samples.retain(|(tick, _)| tick % self.gap == 0);
            }
        }
    }

    /// See whether a creature that just died, or is still alive at the end, holds a record.
    pub fn consider(&mut self, c: &Creature, tick: i64, rules: &Rules) {
        let most = rules.chronicle.champions as usize;
        for (feat, measure) in FEATS {
            let score = measure(c);
            let beaten = self.champions.get(feat).is_some_and(|best| best.len() >= most && score <= best[best.len() - 1].0);
            if score <= 0.0 || beaten {
                continue;
            }
            let best = self.champions.entry(feat.into()).or_default();
            let at = best.partition_point(|(other, _)| *other >= score);
            best.insert(at, (score, Arc::new(Fossil::new(c, c.role(rules), "", String::new(), tick))));
            best.truncate(most);
        }
    }

    /// All that is known up to this moment. Those still alive can hold records too.
    pub fn up_to_now(&self, w: &World) -> Chronicle {
        let mut now = self.clone();
        w.living.iter().for_each(|i| now.consider(&w.bodies[*i], w.tick, &w.rules));
        now.samples.retain(|(tick, _)| *tick < w.tick);
        now.samples.push((w.tick, sample(w).into_iter().map(|(name, value)| (name.to_string(), value)).collect()));
        now
    }
}
