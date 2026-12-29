//! Reading the worlds that 0.1 saved, to compare what becomes of them. The app will never need this.
use crate::genome::split;
use crate::living::{Creature, Link, Mark, Remains, Role};
use crate::mersenne::Mersenne;
use crate::nerves::Memory;
use crate::rules::Rules;
use crate::settings::Settings;
use crate::terrain::Terrain;
use crate::world::World;
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::Arc;

/// Id, parent, when it was born, where it came from, and the place of its species.
type Line = (u64, Option<usize>, i64, serde_json::Value, Option<usize>);

#[derive(Deserialize)]
struct Saved {
    settings: Settings,
    dice: Mersenne,
    tick: i64,
    lit: bool,
    light_found: Option<i64>,
    births: i64,
    paired: i64,
    #[serde(default)]
    wear: Vec<HashMap<String, f64>>,
    terrain: Terrain,
    creatures: Vec<Body>,
    remains: Vec<Dead>,
    niches: Vec<(Role, bool, Vec<f64>, usize)>,
    /// Name, and the rest.
    species: Vec<(String, serde_json::Value, serde_json::Value, serde_json::Value, serde_json::Value)>,
    lines: Vec<Line>,
    fossils: Vec<(usize, Fossil)>,
    types: serde_json::Map<String, serde_json::Value>,
    #[serde(rename = "museum dice")]
    museum_dice: Mersenne,
}

#[derive(Deserialize)]
struct Fossil {
    name: String,
}

#[derive(Deserialize)]
struct Eaten {
    light: f64,
    plants: f64,
    #[serde(default)]
    fruit: f64,
    animals: f64,
    remains: f64,
    broth: f64,
}

#[derive(Deserialize)]
struct Body {
    id: u64,
    dna: Vec<f64>,
    size: f64,
    nerves: Vec<f64>,
    line: usize,
    parents: Vec<u64>,
    young: Vec<u64>,
    bitten_by: Option<u64>,
    x: f64,
    y: f64,
    facing: f64,
    generation: i64,
    age: i64,
    children: i64,
    eaten: Eaten,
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
    pace: f64,
    calling: bool,
    clicking: bool,
    choking: f64,
    parentage: Vec<u64>,
    bitten_at: i64,
    health: f64,
    last_health: f64,
    ache: f64,
    ordeal: f64,
    energy: f64,
    lifespan: f64,
    next_breeding: i64,
    bleeding: f64,
    venom: f64,
    seized: f64,
    wounded_by: Vec<u64>,
    #[serde(default)]
    ripe: f64,
    #[serde(default)]
    carrier: Option<u64>,
    #[serde(default)]
    carried_at: i64,
    #[serde(default)]
    worn: f64,
    #[serde(default)]
    reeling: f64,
    /// Each with its age when it last saw it.
    #[serde(default)]
    minding: [(Option<Place>, i64); 2],
    #[serde(default)]
    bored: Vec<(Place, i64)>,
}

/// 0 for a creature or 1 for remains, and its place in the list of those.
type Place = (usize, usize);

#[derive(Deserialize)]
struct Dead {
    x: f64,
    y: f64,
    facing: f64,
    radius: f64,
    color: usize,
    hue: f64,
    is_plant: bool,
    build_cost: f64,
    energy: f64,
    health: f64,
    lost: f64,
    vitals: Flesh,
    #[serde(default)]
    hunters: Vec<u64>,
}

#[derive(Deserialize)]
struct Flesh {
    health: f64,
    mass: f64,
    leafiness: f64,
    /// Which older saves lack.
    green: Option<f64>,
    woody: f64,
}

/// The world in the JSON of a save, without its first line and once it is unpacked.
pub fn read(json: &str, rules: Rules) -> Result<World, serde_json::Error> {
    let saved: Saved = serde_json::from_str(json)?;
    let rules = Arc::new(rules);
    let names: Vec<Arc<str>> = saved.species.iter().map(|s| s.0.as_str().into()).collect();
    let kind = |line: usize| saved.lines[line].4.map_or("".into(), |s| names[s].clone());
    let mut w = World::bare(saved.settings, false, rules.clone(), saved.dice, saved.terrain);
    (w.births, w.paired, w.lit, w.light_found) = (saved.births, saved.paired, saved.lit, saved.light_found);
    w.tick = saved.tick;
    w.museum_rng = saved.museum_dice;
    for (mine, patch) in w.wear.iter_mut().zip(saved.wear) {
        mine.extend(patch.into_iter().map(|(kind, worn)| (kind.as_str().into(), worn)));
    }
    // Those that the save has bodies for are grown first, and take as many ids.
    let top = saved.lines.iter().map(|l| l.0).max().unwrap_or(0);
    w.next_id = (saved.creatures.len() as u64 + 1).max(top + 1);

    let slots: HashMap<u64, usize> = saved.creatures.iter().enumerate().map(|(slot, b)| (b.id, slot)).collect();
    let links = |ids: &[u64]| ids.iter().filter_map(|id| slots.get(id).map(|slot| Link { slot: *slot, id: *id })).collect();
    let ids: Vec<u64> = saved.creatures.iter().map(|b| b.id).collect();
    let mark = |(sort, at): Place| if sort == 0 { Mark::Living(Link { slot: at, id: ids[at] }) } else { Mark::Dead(at as u64 + 1) };
    for b in saved.creatures {
        let mut memory = Memory::default();
        memory.copy_from_slice(&b.nerves);
        let born = Creature::new(b.id, split(&b.dna), Some(b.size), &rules);
        w.living.push(w.bodies.len());
        w.bodies.push(Creature {
            memory,
            species: kind(b.line),
            x: b.x,
            y: b.y,
            facing: b.facing,
            generation: b.generation,
            age: b.age,
            children: b.children,
            eaten: [b.eaten.light, b.eaten.plants, b.eaten.fruit, b.eaten.animals, b.eaten.remains, b.eaten.broth],
            lost: b.lost,
            leafy_line: b.leafy_line,
            first_leaf: b.first_leaf,
            held: b.held,
            clinging: b.clinging,
            habit: b.habit,
            grows_at: b.grows_at,
            dormant: b.dormant,
            activity: b.activity,
            rest_until: b.rest_until,
            energy_then: b.energy_then,
            earned: b.earned,
            income: b.income,
            usual_income: b.usual_income,
            last_moved: b.last_moved,
            water: b.water,
            last_smell: b.last_smell,
            fed: b.fed,
            strain: b.strain,
            ordeal: b.ordeal,
            pace: b.pace,
            calling: b.calling,
            clicking: b.clicking,
            choking: b.choking,
            ache: b.ache,
            parentage: b.parentage,
            parents: links(&b.parents),
            young: links(&b.young),
            bitten_by: b.bitten_by.and_then(|id| links(&[id]).pop()),
            bitten_at: b.bitten_at,
            health: b.health,
            last_health: b.last_health,
            energy: b.energy,
            lifespan: b.lifespan,
            next_breeding: b.next_breeding,
            bleeding: b.bleeding,
            venom: b.venom,
            seized: b.seized,
            wounded_by: b.wounded_by,
            ripe: b.ripe,
            carrier: b.carrier.and_then(|id| links(&[id]).pop()),
            carried_at: b.carried_at,
            worn: b.worn,
            reeling: b.reeling,
            minding: b.minding.map(|(at, seen)| (at.map(mark), seen)),
            bored: b.bored.into_iter().map(|(at, until)| (mark(at), until)).collect(),
            ..born
        });
    }
    w.next_dead = saved.remains.len() as u64 + 1;
    w.remains = (saved.remains.into_iter().zip(1..))
        .map(|(r, id)| Remains {
            id,
            x: r.x,
            y: r.y,
            facing: r.facing,
            radius: r.radius,
            color: r.color,
            hue: r.hue,
            is_plant: r.is_plant,
            build_cost: r.build_cost,
            energy: r.energy,
            health: r.health,
            lost: r.lost,
            full_health: r.vitals.health,
            mass: r.vitals.mass,
            leafiness: r.vitals.leafiness,
            green: r.vitals.green.unwrap_or(r.vitals.leafiness),
            woody: r.vitals.woody,
            hunters: r.hunters,
        })
        .collect();
    w.niches = saved.niches.iter().map(|(role, water, dna, line)| (*role, *water, split(dna), kind(*line), saved.lines[*line].0)).collect();
    // Of the fossils only their names matter here, and of the family tree that everyone is in it.
    let nameless = crate::living::Role::Plant;
    let someone = Creature::new(0, split(&rules.starters.first_cells), None, &rules);
    let fossil = |f: Fossil| crate::museum::Fossil {
        species: f.name.as_str().into(),
        ..crate::museum::Fossil::new(&someone, nameless, "", "".into(), 0)
    };
    w.fossils = saved.fossils.into_iter().map(|(_, f)| Arc::new(fossil(f))).collect();
    let mut alive: Vec<(u64, i64, Arc<str>)> = w.bodies.iter().map(|c| (c.id, w.tick - c.age, c.species.clone())).collect();
    alive.sort_by_key(|c| c.0);
    for (id, born, species) in alive {
        w.family.add(id, 0, born, &species, || "0.1".into());
    }
    for (body, types) in &saved.types {
        for (label, dna) in types.as_object().into_iter().flatten() {
            w.species.remember(body, label, split(&serde_json::from_value::<Vec<f64>>(dna.clone())?));
        }
    }
    Ok(w)
}
