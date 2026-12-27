//! Part of the 0.1 rules: sensing, thinking, moving, light, broth, upkeep, breath, thirst and healing. Nobody is born, eaten or dies.
use crate::maths::*;
use serde::Deserialize;

pub const CELL: f64 = 50.0;
const TILE: f64 = 25.0;
const NONE: u32 = u32::MAX;
const SENSES: usize = 40;
const SLOTS: usize = 21;
const ACTIONS: usize = 9;
const MOTION_MEMORY: i64 = 40;

#[derive(Deserialize)]
pub struct Saved {
    pub name: String, pub tick: u64, pub width: f64, pub height: f64, pub wraps: bool, pub light: f64, pub daylight: f64, pub sight: f64,
    pub columns: usize, pub rows: usize, pub depth: Vec<f64>, pub rock: Vec<f64>, pub moisture: Vec<f64>, pub fertility: Vec<f64>,
    pub broth: Vec<f64>, pub currents: Vec<[f64; 4]>, pub blooms: Vec<[f64; 4]>,
    pub creatures: Vec<Creature>, pub remains: Vec<Remains>,
    pub expected: Vec<(usize, Vec<f64>, i64, i64, [f64; ACTIONS])>,
}

/// One creature as exported. What never changes here is kept apart from what does, in `Life`.
#[derive(Deserialize, Clone)]
pub struct Creature {
    // body
    mass: f64, v_health: f64, leafiness: f64, woody: f64, leafage: f64, buried: f64, digest_leaf: f64, digest_flesh: f64, flesh_jaws: f64,
    bite: f64, attack: f64, bitter: f64, fussy: f64, tolerant_gut: f64, masked: f64, lure: f64, stink: f64, light: f64, roots: f64, soak: f64,
    sealed: f64, tank: f64, speed: f64, swim: f64, grip: f64, breathe_air: f64, breathe_water: f64, metabolic_pace: f64, muscle_power: f64,
    energy_store: f64, hearing: f64, vision_range: f64, smell_range: f64, smell_sides: f64, smell_leaf: f64, smell_flesh: f64,
    feels_current: f64, leaf_focus: f64, height: f64,
    radius: f64, hue: f64, color: usize, tiny: f64, upkeep: f64, leaf_upkeep: f64, build_cost: f64, breed_at: f64,
    appetite: f64, thirst: f64, is_plant: bool, camouflaged: bool, dazzles: bool, simple: bool, can_act: bool,
    // nerves
    plan: Vec<(usize, f64, usize, Vec<(usize, f64)>)>, outputs: Vec<(usize, usize, f64)>, state: Vec<f64>, touches: bool, bites: bool,
    eyes: Vec<(i64, i64, [f64; 12])>,
    // life
    id: u64, x: f64, y: f64, facing: f64, age: i64, health: f64, last_health: f64, ache: f64, energy: f64, lost: f64, water: f64, fed: f64,
    earned: f64, income: f64, usual_income: f64, last_moved: i64, last_smell: f64, pace: f64, calling: bool, clicking: bool, clinging: bool,
    held: bool, dormant: bool, activity: f64, bitten_at: i64, seized: f64, lifespan: f64, bleeding: f64, venom: f64, parentage: Vec<u64>,
    eaten: f64, bitten_by: i64, young: Vec<i64>, parents: Vec<i64>, adult_cost: f64, choking: f64,
}

#[derive(Deserialize, Clone)]
pub struct Remains {
    x: f64, y: f64, radius: f64, hue: f64, color: usize, is_plant: bool, v_health: f64, health: f64, mass: f64, leafiness: f64, woody: f64,
}

/// What a creature changes about itself. Only its owner writes to it, so everyone can live at once.
#[derive(Clone, PartialEq, Debug)]
pub struct Life {
    x: f64, y: f64, facing: f64, age: i64, health: f64, last_health: f64, ache: f64, energy: f64, lost: f64, water: f64, fed: f64, eaten: f64,
    earned: f64, income: f64, usual_income: f64, last_moved: i64, last_smell: f64, pace: f64, calling: bool, clicking: bool, clinging: bool,
    held: bool, choking: f64, bleeding: f64, venom: f64, state: [f64; SLOTS],
    // what it does to the ground, settled after everyone has lived
    tile: u32, soaks: f64, stirs: f64, enriches: f64, bites: u32,
}

/// All that others can notice of a creature or remains, as it was when the tick began.
#[derive(Clone, Copy, Default)]
struct Seen {
    loudness: f64, scent: f64, stink: f64, leafy_scent: f64, visible: f64, digest_flesh: f64, hue: f64, food: f64, leafy: f64, leafiness: f64,
    mass: f64, tiny: f64, bitter: f64, masked: f64, hungry: f64,
    slot: u32, attacker: u32, color: u8, is_plant: bool, dead: bool, moving: bool, calling: bool, dazzles: bool, hidden: bool, stripped: bool, starved: bool,
}
/// Where it is. The first thing anyone asks, so it is kept by itself.
#[derive(Clone, Copy, Default)]
struct Spot { x: f64, y: f64, radius: f64 }

/// Which ways of speeding up the senses are in use. None changes what anyone does.
#[derive(Clone, Copy, PartialEq, PartialOrd)]
pub enum Mode { Table, Arcs, Reject, Needed }

/// What a creature's eyes see, and which of its senses its nerves listen to.
struct Sight {
    table: Vec<f64>, arcs: Vec<Arc>, farthest: [f64; 12],
    still: bool, moving: bool, family: bool, hears: bool, smells: bool, danger: bool, eyed: bool, used: [bool; SENSES],
}
struct Arc { from: i64, wide: i64, reach: [f64; 12] }

impl Sight {
    fn new(c: &Creature, mode: Mode) -> Self {
        let arcs: Vec<Arc> = c.eyes.iter().map(|&(from, wide, reach)| Arc { from, wide, reach }).collect();
        let mut farthest = [0.0f64; 12];
        for a in &arcs { for k in 0..12 { farthest[k] = farthest[k].max(a.reach[k]) } }
        let mut used = [false; SENSES];
        for &(s, _) in c.plan.iter().flat_map(|p| &p.3) { if s < SENSES { used[s] = true } }
        for &(s, _, _) in &c.outputs { if s < SENSES { used[s] = true } }
        let any = |from: usize, to: usize| mode < Mode::Needed || used[from..=to].contains(&true);
        let mut s = Sight {
            table: vec![], farthest, still: any(7, 8), moving: any(9, 11), family: any(12, 13), hears: any(26, 30), smells: any(23, 25), danger: any(14, 15),
            eyed: !arcs.is_empty(), arcs, used,
        };
        if mode == Mode::Table && s.eyed {
            s.table = (0..12 * 360).map(|i| s.farther(i / 360, (i % 360) as i64)).collect();
        }
        s
    }
    /// How far it sees this color, in this whole degree from straight ahead.
    #[inline(always)]
    fn farther(&self, color: usize, degree: i64) -> f64 {
        self.arcs.iter().filter(|a| (degree - a.from).rem_euclid(360) < a.wide).fold(0.0, |far, a| far.max(a.reach[color]))
    }
}

#[derive(Default)]
struct Out { senses: Option<Vec<f64>>, actions: [f64; ACTIONS], touched: i64, family: i64 }

pub struct World {
    pub saved: Saved,
    bodies: Vec<Creature>, sights: Vec<Sight>, families: Vec<([u32; 8], [u32; 2])>,
    pub lives: Vec<Life>,
    columns: i64, rows: i64, pub tick: u64, seed: u64,
    mode: Mode,
    // made afresh each tick
    starts: Vec<u32>, order: Vec<u32>, place: Vec<u32>, spots: Vec<Spot>, seen: Vec<Seen>, caught: Vec<f64>, cells: Vec<u32>,
    broth_left: Vec<f64>, broth_shares: Vec<f64>,
    pub spent: [f64; 3],
    pub looked: std::sync::atomic::AtomicU64, pub count_looks: bool, still: bool,
}

struct Raw(*mut Life);
unsafe impl Sync for Raw {}
impl Raw { unsafe fn at(&self, i: usize) -> &mut Life { &mut *self.0.add(i) } }

impl World {
    pub fn new(saved: Saved, mode: Mode) -> Self {
        let bodies = saved.creatures.clone();
        let sights = bodies.iter().map(|c| Sight::new(c, mode)).collect();
        let slot = |i: &i64| if *i < 0 { NONE } else { *i as u32 };
        let families = bodies.iter().map(|c| {
            let (mut young, mut parents) = ([NONE; 8], [NONE; 2]);
            c.young.iter().map(slot).zip(&mut young).for_each(|(from, to)| *to = from);
            c.parents.iter().map(slot).zip(&mut parents).for_each(|(from, to)| *to = from);
            (young, parents)
        }).collect();
        let lives = bodies.iter().map(|c| Life {
            x: c.x, y: c.y, facing: c.facing, age: c.age, health: c.health, last_health: c.last_health, ache: c.ache, energy: c.energy, lost: c.lost,
            water: c.water, fed: c.fed, eaten: c.eaten, earned: c.earned, income: c.income, usual_income: c.usual_income, last_moved: c.last_moved,
            last_smell: c.last_smell, pace: c.pace, calling: c.calling, clicking: c.clicking, clinging: c.clinging, held: c.held,
            choking: c.choking, bleeding: c.bleeding, venom: c.venom, state: c.state.clone().try_into().unwrap(),
            tile: 0, soaks: 0.0, stirs: 0.0, enriches: 0.0, bites: 0,
        }).collect();
        assert!(saved.wraps, "only worlds that wrap");
        let tiles = saved.depth.len();
        World {
            columns: (saved.width / CELL) as i64, rows: (saved.height / CELL) as i64, tick: saved.tick, seed: 1, bodies, sights, families, lives,
            mode, starts: vec![], order: vec![], place: vec![], spots: vec![], seen: vec![], caught: vec![], cells: vec![],
            broth_left: vec![1.0; tiles], broth_shares: vec![0.0; tiles], spent: [0.0; 3], looked: 0.into(), count_looks: false, still: false, saved,
        }
    }

    fn tile(&self, x: f64, y: f64) -> usize {
        let (c, r) = (self.saved.columns as i64, self.saved.rows as i64);
        ((y / TILE).floor() as i64).rem_euclid(r) as usize * c as usize + ((x / TILE).floor() as i64).rem_euclid(c) as usize
    }

    fn see(c: &Creature, l: &Life, slot: usize) -> Seen {
        let edible = if c.leafage > 0.0 { (1.0 - l.lost / c.leafage).max(0.0) } else { 0.0 };
        let foliage = if c.leafage > 0.0 { 0.2 + 0.8 * edible } else { 0.0 };
        let safe = if l.held { c.buried } else { 0.0 };
        let above = (l.health / c.v_health - safe).max(0.0) / (1.0 - safe);
        let stripped = c.is_plant && c.tiny < 0.5 && edible < 0.1;
        let moving = l.age - l.last_moved < MOTION_MEMORY;
        let whole = if c.is_plant { if l.lost != 0.0 && c.leafage != 0.0 { foliage } else { 1.0 } } else { 1.0 + 3.0 * l.lost.min(1.0) };
        let steps = if l.pace > 0.0 { l.pace / 1.5 * cbrt(c.mass / 4.0) } else { 0.0 };
        let mut food = 1.0;
        if !c.is_plant { food = 1.0 - c.woody }
        else if edible == 0.0 { food = (0.3 + 0.7 * c.tiny) * (1.0 - c.woody / (1.0 - c.leafage)).max(0.0) }
        if above < 0.01 { food = 0.0 }
        Seen {
            loudness: (steps + 1.5 * l.calling as u8 as f64 + l.clicking as u8 as f64).min(2.5),
            scent: c.mass * (1.0 - c.masked) * (1.0 + c.lure + 2.0 * c.stink) * whole, stink: c.stink,
            leafy_scent: if c.is_plant { 1.0 } else { c.lure },
            visible: if c.camouflaged { if moving { 0.85 } else { 0.55 } } else if c.dazzles { 1.25 } else { 1.0 },
            digest_flesh: c.digest_flesh, hue: c.hue, food, leafy: if c.is_plant { 1.0 } else { c.leafiness }, leafiness: c.leafiness,
            mass: c.mass, tiny: c.tiny, bitter: c.bitter, masked: c.masked, hungry: (1.0 - l.energy / c.build_cost).clamp(0.0, 1.0),
            slot: slot as u32, attacker: if c.bitten_by >= 0 && l.age - c.bitten_at <= 30 { c.bitten_by as u32 } else { NONE },
            color: c.color as u8, is_plant: c.is_plant, dead: false, moving, calling: l.calling, dazzles: c.dazzles,
            hidden: above < 0.1 || stripped, stripped, starved: false,
        }
    }

    /// Sort everything by grid square, note what can be seen of it, and share out each square's light.
    fn prepare(&mut self) {
        let squares = (self.columns * self.rows) as usize;
        let n = self.lives.len();
        let square = |x: f64, y: f64| ((y / CELL) as i64 * self.columns + (x / CELL) as i64) as u32;
        self.cells.clear();
        self.cells.extend(self.lives.iter().map(|l| square(l.x, l.y)).chain(self.saved.remains.iter().map(|r| square(r.x, r.y))));
        self.starts.clear();
        self.starts.resize(squares + 1, 0);
        for &c in &self.cells { self.starts[c as usize + 1] += 1 }
        for i in 0..squares { self.starts[i + 1] += self.starts[i] }
        let total = self.cells.len();
        self.order.resize(total, 0);
        self.place.resize(total, 0);
        let mut next = self.starts.clone();
        for (i, &c) in self.cells.iter().enumerate() {
            let at = &mut next[c as usize];
            self.order[*at as usize] = i as u32;
            self.place[i] = *at;
            *at += 1;
        }
        self.spots.clear();
        self.seen.clear();
        for &i in &self.order {
            let i = i as usize;
            if i < n {
                let (c, l) = (&self.bodies[i], &self.lives[i]);
                self.spots.push(Spot { x: l.x, y: l.y, radius: c.radius });
                self.seen.push(Self::see(c, l, i));
            } else {
                let r = &self.saved.remains[i - n];
                self.spots.push(Spot { x: r.x, y: r.y, radius: r.radius });
                self.seen.push(Seen {
                    scent: r.mass, leafy_scent: r.is_plant as u8 as f64, visible: 1.0, digest_flesh: 9.0, hue: r.hue, food: 1.0 - r.woody,
                    leafy: if r.is_plant { 1.0 } else { r.leafiness }, leafiness: r.leafiness, mass: r.mass, slot: i as u32, attacker: NONE,
                    color: r.color as u8, is_plant: r.is_plant, dead: true, starved: r.health <= 0.0, ..Default::default()
                });
            }
        }
        self.caught.clear();
        for s in 0..squares {
            let (mut area, mut claims, mut litter) = (0.0, 0.0, 0.0);
            for &i in &self.order[self.starts[s] as usize..self.starts[s + 1] as usize] {
                let i = i as usize;
                if i >= n { let r = &self.saved.remains[i - n]; litter += r.mass * (r.health / r.v_health).max(0.0) }
                else if self.bodies[i].light > 0.0 { let (w, c) = self.claim(i); area += w; claims += c }
            }
            self.caught.push(self.saved.light * area / (area + 8.0 + litter * 0.3) / if claims > 0.0 { claims } else { 1.0 });
        }
    }

    fn anchored(&self, c: &Creature, l: &Life) -> bool { c.roots > 0.0 && self.saved.depth[self.tile(l.x, l.y)] < 0.5 }

    /// (leaves at work, how much of the light they claim)
    fn claim(&self, i: usize) -> (f64, f64) {
        let (c, l) = (&self.bodies[i], &self.lives[i]);
        let works = c.light * c.appetite * c.activity;
        let tall = if c.height > 0.0 && self.anchored(c, l) { 1.0 + 3.0 * c.height } else { 1.0 };
        (works, works * c.leaf_focus * (0.25 + 0.75 * l.age as f64 / 300.0).min(1.0) * tall)
    }

    /// Run a tick. `spread` calls what it is given for every chunk number, on as many threads as it likes.
    pub fn step(&mut self, chunk: usize, spread: impl FnOnce(usize, &(dyn Fn(usize) + Sync))) {
        self.tick += 1;
        let start = std::time::Instant::now();
        self.prepare();
        let ready = start.elapsed();
        let lives = Raw(self.lives.as_mut_ptr());
        let (n, total) = (self.lives.len(), self.order.len());
        let world = &*self;
        spread(total.div_ceil(chunk), &|k| {
            for &i in &world.order[k * chunk..((k + 1) * chunk).min(total)] {
                // Each creature is in `order` once, so no two threads get the same one, and what others see of it is in `seen`.
                if (i as usize) < n { world.live(i as usize, unsafe { lives.at(i as usize) }) }
            }
        });
        let lived = start.elapsed();
        self.settle();
        for (sum, took) in self.spent.iter_mut().zip([ready, lived - ready, start.elapsed() - lived]) { *sum += took.as_secs_f64() * 1e3 }
    }

    /// What everyone did to the ground, in order of id.
    fn settle(&mut self) {
        let s = &mut self.saved;
        for l in &self.lives {
            let t = l.tile as usize;
            if l.soaks > 0.0 { self.broth_left[t] *= 1.0 - l.soaks; self.broth_shares[t] += l.soaks }
        }
        for (l, c) in self.lives.iter_mut().zip(&self.bodies) {
            let t = l.tile as usize;
            if l.soaks > 0.0 {
                let taken = s.broth[t] * (1.0 - self.broth_left[t]) * l.soaks / self.broth_shares[t];
                l.eaten += taken;
                l.energy = (l.energy + taken).min(c.build_cost * c.energy_store);
            }
        }
        for l in &mut self.lives {
            let t = l.tile as usize;
            if self.broth_shares[t] > 0.0 { s.broth[t] *= self.broth_left[t]; self.broth_left[t] = 1.0; self.broth_shares[t] = 0.0 }
            if s.depth[t] > 0.0 { s.broth[t] = (s.broth[t] + l.stirs).min(3.0) }
            s.fertility[t] = (s.fertility[t] + l.enriches).clamp(0.0, 1.0);
            (l.soaks, l.stirs, l.enriches) = (0.0, 0.0, 0.0);
        }
    }

    fn gain(c: &Creature, l: &mut Life, amount: f64) { l.eaten += amount; l.energy = (l.energy + amount).min(c.build_cost * c.energy_store) }

    fn live(&self, i: usize, l: &mut Life) {
        let c = &self.bodies[i];
        let s = &self.saved;
        l.age += 1;
        let ticks = if l.held { 4 } else { 1 };
        if l.held && l.age % 4 != 0 { return }
        let t = ticks as f64;
        let tile = self.tile(l.x, l.y);
        let depth = s.depth[tile];
        l.tile = tile as u32;
        if c.light > 0.0 {
            // Light, as it was shared out in this square when the tick began.
            let tall = if c.height > 0.0 && c.roots > 0.0 && depth < 0.5 { 1.0 + 3.0 * c.height } else { 1.0 };
            let claim = c.light * c.appetite * c.activity * c.leaf_focus * (0.25 + 0.75 * (l.age - 1) as f64 / 300.0).min(1.0) * tall;
            let mut share = self.caught[self.cells[i] as usize] * claim * t;
            let drunk = if depth > 0.0 { l.water = c.tank; 1.0 } else {
                let change = c.roots * 0.15 * s.moisture[tile] - c.light * 0.004 * c.thirst * c.activity;
                l.water = (l.water + change * t).clamp(0.0, c.tank);
                (l.water / c.tank * 3.0).min(1.0)
            };
            if l.water == 0.0 && c.roots == 0.0 { l.health -= 0.02 * c.v_health * c.activity }
            let mut rich = s.fertility[tile];
            if l.fed > 0.0 { rich += (1.0 - rich) * l.fed / (l.fed + 0.05 * c.adult_cost) }
            if depth > 0.0 && c.roots > 0.0 && depth < 0.5 { rich += (1.0 - rich) * c.roots / (c.roots + 1.0) * (1.0 - depth / 0.5) }
            if l.lost > 0.0 { share *= if c.leafage > 0.0 { 0.2 + 0.8 * (1.0 - l.lost / c.leafage).max(0.0) } else { 0.0 } }
            let bright = if depth > 0.0 { 1.0 - 0.6 * depth } else { 1.5 };
            let grown = share * drunk * (0.3 + 1.1 * rich) * bright * (1.0 - 0.3 * (1.0 - c.leaf_focus));
            let leaked = if depth > 0.0 { grown * 0.05 } else { 0.0 };
            l.stirs += leaked;
            l.enriches -= grown * 0.003;
            Self::gain(c, l, grown - leaked);
            l.fed = (l.fed - grown * 0.6).max(0.0);
        }
        if l.age % 4 == 0 { l.held = c.roots > 0.0 && depth < 0.5 }
        let mut need = if l.held { l.health / c.v_health } else { 1.0 };
        if l.lost > 0.0 && c.light > 0.0 {
            let foliage = if c.leafage > 0.0 { 0.2 + 0.8 * (1.0 - l.lost / c.leafage).max(0.0) } else { 0.0 };
            need = need * (1.0 - c.leaf_upkeep) + foliage * c.leaf_upkeep;
        }
        l.energy -= c.upkeep * c.activity * need * t;
        let wet = (depth * 2.0).min(1.0);
        l.choking = 1.0 - (c.breathe_air * (1.0 - wet) + c.breathe_water * wet);
        if l.choking > 0.0 { l.health -= l.choking * 0.03 * c.v_health * c.metabolic_pace * c.activity * t }
        if !c.is_plant {
            if depth > 0.0 { l.water = c.tank } else {
                let m = cbrt(c.mass);
                let skin = m * m * (1.0 - c.sealed) * c.thirst * c.activity;
                l.water = (l.water - 0.026 * skin * (1.0 - 0.7 * s.moisture[tile]) * t).max(0.0);
                if l.water == 0.0 { l.health -= 0.02 * c.v_health * c.activity * t }
            }
            if l.age % 4 < ticks {
                let mut worst = 0.0f64;
                for b in &s.blooms {
                    let (dx, dy) = self.away(l.x, l.y, b[0], b[1]);
                    worst = worst.max((1.0 - (dx * dx + dy * dy) / (b[2] * b[2])) * b[3]);
                }
                if worst > 0.0 { l.health -= 0.012 * worst * (1.0 - c.tolerant_gut) * c.v_health * c.activity * 4.0 }
            }
        }
        let vigor = 1.0 - 0.5 * ((l.age as f64 / c.lifespan - 0.6).max(0.0) / 0.4).min(1.0);
        if l.bleeding > 0.0 || l.venom > 0.0 {
            l.health -= (l.bleeding + l.venom) * t;
            l.bleeding *= 0.97; l.venom *= 0.985;
            if l.bleeding + l.venom < c.v_health * 0.0005 { l.bleeding = 0.0; l.venom = 0.0 }
        } else if l.health < c.v_health && l.energy > c.build_cost * 0.1 {
            let healed = (c.v_health * 0.01 * if c.is_plant { 1.0 } else { vigor } * c.metabolic_pace * c.activity * t).min(c.v_health - l.health);
            l.health += healed;
            l.lost = (l.lost - healed / c.v_health).max(0.0);
            l.energy -= healed / c.v_health * c.build_cost;
        }
        // Nobody dies here, as the crowd has to stay the same size to be timed.
        l.health = l.health.max(c.v_health * 0.05);
        l.energy = l.energy.max(c.build_cost * 0.05);

        if depth > 0.0 && c.soak > 0.0 {
            let share = (0.2 * c.soak * c.activity).min(0.5);
            l.soaks = if ticks == 1 { share } else { 1.0 - (1.0 - share).powi(4) };
        }
        let rooted = c.roots > 0.0 && depth < 0.5;
        let dice = Dice::new(self.seed, self.tick, c.id);
        // Everyone decides from where they were, and only then is carried off and moves.
        let mut go_to = None;
        if c.can_act && !c.dormant {
            if !c.simple {
                let out = self.act(i, l, ticks, depth, dice, false);
                go_to = Some((out.0, out.1));
            } else if l.age % 4 == 0 {
                let (pain, gaining) = (Self::pain(c, l, 4), Self::gaining(l, 4));
                l.pace = 0.0;
                if !l.clinging && !rooted {
                    let mood = tanh(3.0 * gaining - 2.0 * (pain + l.choking));
                    let tumble = (0.1 - mood).clamp(0.0, 1.0);
                    let turn = if tumble > 0.0 { dice.gauss(3) * 60.0 * tumble * 2.0 } else { 0.0 };
                    go_to = Some((l.facing + turn, (0.2 - 0.6 * mood).clamp(0.0, 1.0) * self.top_speed(c, l, depth, s.rock[tile])));
                }
            } else if l.pace > 0.0 && !l.clinging { go_to = Some((l.facing, l.pace)) }
            if c.bite > 0.0 && !c.bites && l.age % 4 == 0 { self.sip(i, l) }
        }
        if depth > 0.0 && !l.clinging && !rooted {
            let flow = &s.currents[tile];
            if flow[0] != 0.0 || flow[1] != 0.0 || flow[2] != 0.0 || flow[3] != 0.0 {
                let (across, down) = Self::flow(flow, l.x, l.y);
                let (x, y) = (wrap(l.x + across, s.width), wrap(l.y + down, s.height));
                if s.depth[self.tile(x, y)] > 0.0 {
                    (l.x, l.y) = (x, y);
                    if !c.can_act { l.facing = wrap(degrees(across, down), 360.0) }
                }
            }
        }
        if let Some((heading, distance)) = go_to { self.swim(c, l, heading, distance, depth, vigor) }
    }

    fn flow(f: &[f64; 4], x: f64, y: f64) -> (f64, f64) {
        (f[0] + (f[1] - f[0]) * (x % TILE) / TILE, f[2] + (f[3] - f[2]) * (y % TILE) / TILE)
    }

    fn away(&self, x: f64, y: f64, to_x: f64, to_y: f64) -> (f64, f64) {
        let (w, h) = (self.saved.width, self.saved.height);
        let short = |d: f64, span: f64| if d > span / 2.0 { d - span } else if d < -span / 2.0 { d + span } else { d };
        (short(to_x - x, w), short(to_y - y, h))
    }

    fn load(c: &Creature, l: &Life) -> f64 { 1.0 + 0.1 * (l.energy / c.build_cost - 4.0).max(0.0) }

    fn top_speed(&self, c: &Creature, l: &Life, depth: f64, rock: f64) -> f64 {
        let land = c.speed * if rock > 0.0 { 0.2 + 0.8 * c.grip } else { 1.0 };
        let wet = (depth * 2.0).min(1.0);
        (land * (1.0 - wet) + c.swim * wet) / Self::load(c, l)
    }

    fn swim(&self, c: &Creature, l: &mut Life, mut heading: f64, mut distance: f64, depth: f64, vigor: f64) {
        distance *= vigor * if c.seized > 0.0 && l.age - c.bitten_at <= 4 { 1.0 - c.seized } else { 1.0 };
        let (mut sin, mut cos) = sin_cos(heading.to_radians());
        if depth > 0.0 && distance != 0.0 && c.speed == 0.0 && self.saved.depth[self.tile(l.x + cos * distance * 4.0, l.y + sin * distance * 4.0)] == 0.0 {
            heading += 180.0; distance = 0.0; sin = -sin; cos = -cos;
        }
        l.facing = wrap(heading, 360.0);
        l.x = wrap(l.x + cos * distance, self.saved.width);
        l.y = wrap(l.y + sin * distance, self.saved.height);
        l.energy -= distance * c.mass * Self::load(c, l) * c.muscle_power * 0.004;
        l.pace = distance;
        if distance > 0.05 { l.last_moved = l.age }
    }

    fn pain(c: &Creature, l: &mut Life, ticks: i64) -> f64 {
        let hurt = ((l.last_health - l.health).max(0.0) / c.v_health * 10.0).min(1.0);
        if l.age % 4 < ticks { l.last_health = l.health; l.ache *= 0.4 }
        l.ache = l.ache.max(hurt);
        l.ache
    }

    fn gaining(l: &mut Life, ticks: i64) -> f64 {
        if l.age % 4 < ticks {
            let gained = (l.eaten - l.earned) / 4.0;
            l.earned = l.eaten;
            l.income += (gained - l.income) * 0.1 * 4.0;
            l.usual_income += (gained - l.usual_income) * 0.02 * 4.0;
        }
        let both = l.income + l.usual_income;
        if both > 1e-9 { (l.income - l.usual_income) / both } else { 0.0 }
    }

    /// Call `with` for everything in the grid squares within `reach`, with how far off it is, the short way round.
    #[inline(always)]
    fn around(&self, x: f64, y: f64, reach: f64, mut with: impl FnMut(usize, f64, f64, f64, f64)) {
        let (left, right) = (((x - reach) / CELL).floor() as i64, ((x + reach) / CELL).floor() as i64);
        let (top, bottom) = (((y - reach) / CELL).floor() as i64, ((y + reach) / CELL).floor() as i64);
        debug_assert!(right - left < self.columns && bottom - top < self.rows);
        let mut looks = 0;
        for gx in left..=right {
            let shift_x = gx.div_euclid(self.columns) as f64 * self.saved.width - x;
            let column = gx.rem_euclid(self.columns);
            for gy in top..=bottom {
                let shift_y = gy.div_euclid(self.rows) as f64 * self.saved.height - y;
                let square = (gy.rem_euclid(self.rows) * self.columns + column) as usize;
                let (from, to) = (self.starts[square] as usize, self.starts[square + 1] as usize);
                looks += to - from;
                for (at, spot) in self.spots[from..to].iter().enumerate() {
                    let (dx, dy) = (spot.x + shift_x, spot.y + shift_y);
                    with(from + at, dx, dy, dx * dx + dy * dy, spot.radius);
                }
            }
        }
        if self.count_looks { self.looked.fetch_add(looks as u64, std::sync::atomic::Ordering::Relaxed); }
    }

    fn worth(c: &Creature, o: &Seen) -> f64 {
        let gut = (1.0 - 0.8 * c.leafiness) * (1.0 - 0.35 * c.tolerant_gut) * o.food;
        let digestion = gut * (c.digest_leaf * o.leafy + c.digest_flesh * (1.0 - o.leafy));
        let (mut hold, mut cuts) = (1.0, 1.0);
        if !o.is_plant && !o.dead {
            let size = o.mass / (c.mass * (1.0 + 0.5 * c.attack));
            if size > 1.0 { hold = o.leafiness + (1.0 - o.leafiness) / (size * size) }
            let sharp = 0.2 + 1.8 * c.flesh_jaws;
            cuts = sharp.max(sharp + (1.0 - sharp) * o.tiny.max(o.leafiness));
        }
        digestion * hold * cuts * (1.0 - c.fussy * o.bitter)
    }

    fn sated(c: &Creature, l: &Life) -> bool { l.energy >= c.build_cost * c.energy_store * 0.9 }

    fn close_kin(&self, c: &Creature, other: u32) -> bool {
        let Some(o) = self.bodies.get(other as usize) else { return false };
        o.parentage.contains(&c.id) || c.parentage.contains(&o.id) || c.parentage.iter().any(|p| o.parentage.contains(p))
    }

    fn sip(&self, i: usize, l: &mut Life) {
        let c = &self.bodies[i];
        let (waits, sated) = (c.light > 0.0 || self.anchored(c, l), Self::sated(c, l));
        let (mut best, mut richest) = (None, 0.0);
        self.around(l.x, l.y, c.radius + 15.0, |at, _, _, gap, radius| {
            let touch = c.radius + radius + 0.5;
            if gap > touch * touch { return }
            let o = &self.seen[at];
            if o.slot as usize == i || o.starved || self.close_kin(c, o.slot) || sated && !o.is_plant && !o.dead { return }
            let mut worth = Self::worth(c, o);
            if waits && !o.is_plant && !o.dead {
                let size = o.mass / (c.mass * (1.0 + 0.5 * c.attack) * 0.5);
                if size > 1.0 { worth /= size * size * size }
            }
            if worth > richest { best = Some(o); richest = worth }
        });
        l.clinging = best.is_some_and(|o| !o.stripped) && (c.swim > 0.0 || c.speed > 0.0);
        l.bites += best.is_some() as u32;
    }

    /// Sense, think, and return (heading, distance). `check` also keeps what it sensed and did.
    fn act(&self, i: usize, l: &mut Life, ticks: i64, depth: f64, dice: Dice, check: bool) -> (f64, f64, Out) {
        let c = &self.bodies[i];
        let (senses, touched, family) = self.sense(i, l, ticks, depth, dice);
        let mut values = [0.0; SENSES + SLOTS];
        values[..SENSES].copy_from_slice(&senses);
        values[SENSES..].copy_from_slice(&l.state);
        for (slot, bias, kind, inputs) in &c.plan {
            let v = bias + inputs.iter().map(|&(s, w)| values[s] * w).sum::<f64>();
            values[SENSES + slot] = match kind { 0 => tanh(v), 1 => v.clamp(0.0, 3.0), _ => (v > 0.0) as u8 as f64 };
        }
        l.state.copy_from_slice(&values[SENSES..]);
        let mut a = [0.0; ACTIONS];
        for &(s, t, w) in &c.outputs { a[t] += values[s] * w }
        a[0] = tanh(a[0]);
        a[1] = a[1].clamp(0.0, 1.0);
        a[8] = a[8].clamp(0.0, 1.0);
        for v in &mut a[2..8] { *v = (*v > 0.0) as u8 as f64 }
        (l.calling, l.clicking) = (a[6] > 0.0, a[7] > 0.0);
        l.energy -= (a[6] + a[7]) * 0.25 * c.upkeep * ticks as f64;
        let mut go = a[1];
        if self.anchored(c, l) { go = 0.0 }
        else if l.clinging { go = (go - (0.2 - 0.6 * l.state[0]).clamp(0.0, 1.0)).max(0.0) }
        let mut heading = l.facing + a[0] * 60.0;
        if a[8] > 0.0 && l.age % 4 < ticks { heading += dice.gauss(3) * 60.0 * a[8] * 2.0 }
        let target = if a[2] > 0.0 && touched != NONE { touched } else if a[3] > 0.0 { family } else { NONE };
        if target != NONE && c.bite > 0.0 {
            let o = &self.seen[target as usize];
            if o.is_plant || o.dead || !Self::sated(c, l) { l.bites += 1 }
        }
        let slot = |at: u32| if at == NONE { -1 } else { self.seen[at as usize].slot as i64 };
        let out = if check { Out { senses: Some(senses.to_vec()), actions: a, touched: slot(touched), family: slot(family) } } else { Out::default() };
        (heading, go * self.top_speed(c, l, depth, self.saved.rock[self.tile(l.x, l.y)]), out)
    }

    fn sense(&self, i: usize, l: &mut Life, ticks: i64, depth: f64, dice: Dice) -> ([f64; SENSES], u32, u32) {
        let (c, s) = (&self.bodies[i], &self.saved);
        let sight = &self.sights[i];
        let facing = l.facing;
        let looks = sight.eyed && (sight.still || sight.moving || sight.family);
        let (smells, hears) = (c.smell_range > 0.0 && sight.smells, c.hearing > 0.0 && sight.hears);
        let widest = (if looks { c.vision_range } else { 0.0 }).max(if smells { c.smell_range } else { 0.0 }).max(c.radius * 2.0).max(if hears { c.hearing * 2.5 } else { 0.0 });
        let far = (f64::INFINITY, 0.0, NONE);
        let (mut still, mut moving, mut family) = (far, far, far);
        let (mut touched, mut touched_family, mut touched_gap) = (NONE, NONE, f64::INFINITY);
        let (mut taste, mut bitter, mut scent, mut across, mut along) = (0.0, 0.0, 0.0, 0.0, 0.0);
        let (mut sound, mut echo, mut alarm) = ((0.0, 0.0), (0.0, 0.0), 0.0f64);
        let sided = c.smell_sides > 0.0;
        let widest2 = widest * widest;
        if c.touches || looks || smells || hears {
            self.around(l.x, l.y, widest + 15.0, |at, dx, dy, gap, radius| {
                let contact = c.radius + radius + 0.5;
                if gap > widest2 && gap > contact * contact { return }
                let o = &self.seen[at];
                if o.slot as usize == i || o.starved { return }
                let hue = (c.hue - o.hue).abs();
                let kin = c.is_plant == o.is_plant && (c.digest_flesh - o.digest_flesh).abs() <= 0.1 && hue.min(1.0 - hue) < 0.08;
                if gap <= contact * contact {
                    if kin { if gap < touched_gap { touched_family = at as u32; touched_gap = gap } }
                    else {
                        let worth = Self::worth(c, o);
                        if worth > taste { touched = at as u32; taste = worth; bitter = o.bitter }
                    }
                }
                if smells && gap < c.smell_range * c.smell_range {
                    let away = gap.sqrt();
                    let near = 1.0 - away / c.smell_range;
                    let strength = o.scent * near * (1.0 - 2.5 * o.stink * near);
                    let reeks = c.smell_leaf * strength * o.leafy_scent + c.smell_flesh * strength * (1.0 - o.leafy_scent);
                    scent += reeks;
                    if gap > 0.0 && sided { across += reeks * dx / away; along += reeks * dy / away }
                }
                if hears {
                    let away = gap.sqrt();
                    let carries = c.hearing * o.loudness;
                    if away < carries {
                        let close = 1.0 - away / carries;
                        if kin { if o.calling { alarm = alarm.max(close) } }
                        else if close > sound.0 { sound = (close, degrees(dx, dy)) }
                    }
                    if l.clicking && !kin && !o.is_plant && 1.0 - away / c.hearing > echo.0 { echo = (1.0 - away / c.hearing, degrees(dx, dy)) }
                }
                if !looks { return }
                let (nearest, needed) = if kin { (&mut family, sight.family) } else if o.moving { (&mut moving, sight.moving) } else { (&mut still, sight.still) };
                if !needed || gap >= nearest.0 || o.hidden { return }
                // The arctangent is the dear part, so first rule out what is too far for its color in any direction.
                if self.mode >= Mode::Reject { let far = sight.farthest[o.color as usize] * (o.visible * s.sight); if gap > far * far * 1.000001 { return } }
                let direction = degrees(dx, dy);
                let degree = ((direction - facing) as i64).rem_euclid(360);
                let limit = if self.mode == Mode::Table { sight.table[o.color as usize * 360 + degree as usize] } else { sight.farther(o.color as usize, degree) };
                let limit = limit * (o.visible * s.sight);
                if gap.sqrt() > limit { return }
                *nearest = (gap, direction, at as u32);
            });
        }
        let mut danger = (0.0, 0.0);
        if !s.blooms.is_empty() && (sight.eyed && sight.danger || smells) {
            let mut foul = 0.0;
            for b in &s.blooms {
                let (dx, dy) = self.away(l.x, l.y, b[0], b[1]);
                let distance = (dx * dx + dy * dy).sqrt();
                let (edge, reach) = ((distance - b[2]).max(0.0), c.vision_range * s.sight);
                if edge < reach && 1.0 - edge / reach > danger.0 {
                    let on = side(degrees(dx, dy) - facing);
                    if edge == 0.0 || sight.farther(0, (on as i64).rem_euclid(360)) > 0.0 {
                        danger = (1.0 - edge / reach, on / 180.0);
                    }
                }
                if edge < c.smell_range { foul += 80.0 * b[3] * (1.0 - edge / c.smell_range) * (1.0 + (1.0 - distance / b[2]).max(0.0)) / 2.0 }
            }
            scent -= foul;
        }
        if smells && c.soak > 0.0 {
            let (reach, keen) = (c.smell_range / 2.0, (c.smell_leaf + c.smell_flesh) * 8.0 / 4.0);
            let at = |dx: f64, dy: f64| keen * s.broth[self.tile(l.x + dx, l.y + dy)];
            let (east, west, south, north) = (at(reach, 0.0), at(-reach, 0.0), at(0.0, reach), at(0.0, -reach));
            scent += east + west + south + north;
            across += east - west;
            along += south - north;
        }
        let smell_side = if sided && (across != 0.0 || along != 0.0) { side(degrees(across, along) - facing) } else { 0.0 };
        let look = |found: (f64, f64, u32), dazzled: bool| {
            if found.2 == NONE { return (0.0, 0.0) }
            let mut direction = found.1;
            let o = &self.seen[found.2 as usize];
            if dazzled && o.dazzles { direction += self.dazzle(i, found.2, dice) }
            ((1.0 - found.0.sqrt() / c.vision_range).max(0.0), side(direction - facing) / 180.0)
        };
        let heard = |v: (f64, f64)| (v.0, if v.0 > 0.0 { side(v.1 - facing) / 180.0 } else { 0.0 });
        let smell = scent / (scent.abs() + 60.0);
        let smell_change = ((smell - l.last_smell) * 20.0).clamp(-1.0, 1.0);
        if l.age % 4 < ticks { l.last_smell = smell }
        let (sin, cos) = sin_cos(facing.to_radians());
        let ahead = self.tile(l.x + cos * 30.0, l.y + sin * 30.0);
        let size = if moving.2 == NONE { 0.0 } else { let m = self.seen[moving.2 as usize].mass; (m - c.mass) / (m + c.mass) };
        let (st, mo, fa) = (look(still, false), look(moving, true), look(family, false));
        let kin = self.sense_kin(i, l);
        let (so, ec) = (heard(sound), heard(echo));
        let mut current = (0.0, 0.0);
        if c.feels_current > 0.0 {
            let (a, d) = Self::flow(&s.currents[self.tile(l.x, l.y)], l.x, l.y);
            if a != 0.0 || d != 0.0 { current = (((a * a + d * d).sqrt() / 0.25).min(1.0) * c.feels_current, side(degrees(-a, -d) - facing) / 180.0) }
        }
        let noise = if self.still { 0.0 } else { dice.gauss(1) };
        let hunger = (1.0 - l.energy / (c.build_cost * c.breed_at)).max(0.0);
        let pain = Self::pain(c, l, ticks);
        let gaining = Self::gaining(l, ticks);
        ([1.0, noise, hunger, pain, (touched != NONE) as u8 as f64, taste, bitter, st.0, st.1, mo.0, mo.1, size, fa.0, fa.1, danger.0, danger.1,
          kin[0], kin[1], kin[2], kin[3], kin[4], kin[5], kin[6], smell, smell_change, smell_side / 180.0, so.0, so.1, alarm, ec.0, ec.1,
          s.daylight, l.choking, depth, (s.depth[ahead] - depth).max(0.0), (depth - s.depth[ahead]).max(0.0), current.0, current.1, s.rock[ahead], gaining],
         touched, touched_family)
    }

    fn sense_kin(&self, i: usize, l: &Life) -> [f64; 7] {
        let mut values = [0.0; 7];
        let (young, parents) = &self.families[i];
        let find = |slot: u32| self.place[slot as usize] as usize;
        let gap = |slot: u32| { let o = &self.spots[find(slot)]; let (dx, dy) = self.away(l.x, l.y, o.x, o.y); (dx * dx + dy * dy, dx, dy) };
        let near = |slot: u32| {
            let (gap, dx, dy) = gap(slot);
            let reach = 150.0 * (1.0 - self.seen[find(slot)].masked);
            let away = gap.sqrt();
            if away >= reach { (0.0, 0.0) } else { (1.0 - away / reach, side(degrees(dx, dy) - l.facing) / 180.0) }
        };
        let mut attacker = self.seen[find(i as u32)].attacker;
        let mut closest = (f64::INFINITY, NONE);
        for &y in young.iter().filter(|y| **y != NONE) {
            let g = gap(y).0;
            if g < closest.0 { closest = (g, y) }
            let theirs = self.seen[find(y)].attacker;
            if theirs != NONE { values[3] = 1.0; if attacker == NONE { attacker = theirs } }
        }
        if closest.1 != NONE { (values[0], values[1]) = near(closest.1); values[2] = self.seen[find(closest.1)].hungry }
        if attacker != NONE { values[4] = near(attacker).1 }
        let mut best: Option<(f64, f64)> = None;
        for &p in parents.iter().filter(|p| **p != NONE) { let v = near(p); if best.is_none_or(|b| v > b) { best = Some(v) } }
        if let Some(b) = best { (values[5], values[6]) = b }
        values
    }

    fn dazzle(&self, i: usize, target: u32, dice: Dice) -> f64 {
        let at = self.spots[target as usize];
        let mut crowd = 0;
        self.around(at.x, at.y, 50.0, |k, _, _, gap, _| {
            let o = &self.seen[k];
            crowd += (gap < 2500.0 && o.dazzles && o.moving && k != target as usize && o.slot as usize != i) as i32;
        });
        if crowd > 0 && !self.still { dice.gauss(2) * 70.0 * (crowd as f64 / 3.0).min(1.0) } else { 0.0 }
    }

    /// Compare what everyone senses and does with what Python found. Returns (compared, wrong, largest gap, descriptions).
    pub fn check(&mut self) -> (usize, usize, f64, Vec<String>) {
        self.still = true;
        self.prepare();
        let n = self.lives.len();
        let (mut compared, mut wrong, mut worst, mut notes) = (0, 0, 0.0f64, vec![]);
        for (i, senses, touched, family, actions) in &self.saved.expected {
            let mut l = self.lives[*i].clone();
            let depth = self.saved.depth[self.tile(l.x, l.y)];
            let ticks = if l.held { 4 } else { 1 };
            let out = self.act(*i, &mut l, ticks, depth, Dice::new(0, 0, 0), true).2;
            let mine = out.senses.unwrap();
            let used = &self.sights[*i].used;
            for (k, (a, b)) in mine.iter().zip(senses).chain(out.actions.iter().zip(actions)).enumerate() {
                if self.mode == Mode::Needed && k < SENSES && !used[k] { continue }       // nothing listens to it, so it isn't worked out
                compared += 1;
                let gap = (a - b).abs() / b.abs().max(1.0);
                if gap > 1e-9 { wrong += 1; if notes.len() < 12 { notes.push(format!("creature {i} value {k}: {a} here, {b} in Python")) } } else { worst = worst.max(gap) }
            }
            // What touches it only matters to nerves that work the mouth or feel touch.
            if (self.mode < Mode::Needed || self.bodies[*i].touches) && (out.touched, out.family) != (*touched, *family) {
                wrong += 1;
                notes.push(format!("creature {i} touches {} and {}, in Python {touched} and {family} ({n} creatures)", out.touched, out.family));
            }
        }
        self.still = false;
        (compared, wrong, worst, notes)
    }

    pub fn thinkers(&self) -> usize { self.bodies.iter().filter(|c| c.can_act && !c.dormant && !c.simple).count() }
    pub fn bites(&self) -> u64 { self.lives.iter().map(|l| l.bites as u64).sum() }

    /// A number that differs if anything at all about anyone does.
    pub fn print(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        for l in &self.lives { for v in [l.x, l.y, l.facing, l.energy, l.health, l.water, l.state[0]] { h = (h ^ v.to_bits()).wrapping_mul(0x100_0000_01b3).rotate_left(23) } }
        for v in &self.saved.broth { h = (h ^ v.to_bits()).wrapping_mul(0x100_0000_01b3).rotate_left(23) }
        h
    }
}

/// The same world `by` times across and down, for a bigger one just as crowded.
pub fn repeat(mut s: Saved, by: usize) -> Saved {
    if by == 1 { return s }
    let (columns, rows) = (s.columns, s.rows);
    fn lay<T: Clone>(from: &[T], columns: usize, rows: usize, by: usize) -> Vec<T> {
        (0..rows * by).flat_map(|r| (0..columns * by).map(move |c| (r % rows) * columns + c % columns)).map(|i| from[i].clone()).collect()
    }
    s.depth = lay(&s.depth, columns, rows, by); s.rock = lay(&s.rock, columns, rows, by); s.moisture = lay(&s.moisture, columns, rows, by);
    s.fertility = lay(&s.fertility, columns, rows, by); s.broth = lay(&s.broth, columns, rows, by); s.currents = lay(&s.currents, columns, rows, by);
    let (creatures, remains, blooms, n) = (s.creatures.clone(), s.remains.clone(), s.blooms.clone(), s.creatures.len() as i64);
    let ids = creatures.iter().map(|c| c.id).max().unwrap() + 1;
    for k in 1..by * by {
        let (dx, dy, first, id) = ((k % by) as f64 * s.width, (k / by) as f64 * s.height, k as i64 * n, k as u64 * ids);
        let move_on = |i: &mut i64| if *i >= 0 { *i += first };
        s.creatures.extend(creatures.iter().cloned().map(|mut c| {
            c.x += dx; c.y += dy; c.id += id;
            c.parentage.iter_mut().for_each(|p| *p += id);
            move_on(&mut c.bitten_by); c.young.iter_mut().for_each(move_on); c.parents.iter_mut().for_each(move_on);
            c
        }));
        s.remains.extend(remains.iter().cloned().map(|mut r| { r.x += dx; r.y += dy; r }));
        s.blooms.extend(blooms.iter().map(|b| [b[0] + dx, b[1] + dy, b[2], b[3]]));
    }
    s.columns *= by; s.rows *= by; s.width *= by as f64; s.height *= by as f64;
    s.expected.clear();
    s
}
