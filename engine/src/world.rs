//! The world, one creature at a time, exactly as in 0.1: light falls, plants grow, animals eat, everything breeds and dies.
//!
//! This is what the tick that uses every core will be compared with. It leaves out what only watches: the family tree, the chronicle, and
//! all of a fossil but its name.
use crate::chance::Chance;
use crate::genome::{Dna, HUE};
use crate::living::{Creature, Link, Remains, Role, Source, Thing};
use crate::maths::{cos, direction, hypot, pow, side, sin, wrap, TAU};
use crate::mating::{chance, likeness, mix};
use crate::mersenne::Mersenne;
use crate::names::{body_of, name, Species};
use crate::nerves::{first_wires, inherit, innate_go, reflex, SENSES};
use crate::rules::Rules;
use crate::settings::{Settings, Start};
use crate::terrain::Terrain;
use std::collections::HashSet;
use std::ops::RangeInclusive;
use std::rc::Rc;

/// Something in a square of the grid, by its place in `bodies` or `remains`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Living(usize),
    Dead(usize),
}

/// Who is where, as things were when the tick began.
#[derive(Clone, Debug, Default)]
struct Grid {
    columns: usize,
    rows: usize,
    squares: Vec<Vec<Item>>,
}

impl Grid {
    fn at(&self, x: i64, y: i64) -> &[Item] {
        if x < self.columns as i64 && y < self.rows as i64 {
            &self.squares[y as usize * self.columns + x as usize]
        } else {
            &[]
        }
    }
}

/// The latest of a way of life to raise two children: its role and whether it lives in water, its DNA and its species.
pub type Niche = (Role, bool, Dna, Rc<str>);

pub struct World {
    pub rules: Rc<Rules>,
    pub settings: Settings,
    pub rng: Mersenne,
    /// Fossils have dice of their own, so that they don't change history.
    pub museum_rng: Mersenne,
    pub terrain: Terrain,
    pub tick: i64,
    pub births: i64,
    pub paired: i64,
    /// Whether anything alive has leaves, and the tick when something first did, if nothing did at the start.
    pub lit: bool,
    pub light_found: Option<i64>,
    /// Creatures are kept in places that are used again once they are gone. `living` has the places of those alive, in turn.
    pub bodies: Vec<Creature>,
    pub living: Vec<usize>,
    pub free: Vec<usize>,
    pub remains: Vec<Remains>,
    pub next_id: u64,
    pub species: Species,
    /// The names of the fossils there are, oldest first.
    pub fossils: Vec<Rc<str>>,
    pub niches: Vec<Niche>,
    // These follow from the settings and the tick.
    origins: bool,
    /// The most creatures there can be.
    most: usize,
    /// How far it is round the world, and half of that. With walls, distances are worked out as if the world were part of one so big
    /// that the other way is never the short one.
    spans: [f64; 4],
    /// Grid squares, on the same terms.
    columns: i64,
    rows: i64,
    usual_light: f64,
    daylight: f64,
    sight: f64,
    light: f64,
    grid: Grid,
}

fn yes(v: bool) -> f64 {
    v as u8 as f64
}

/// A place along a line with a wall at each end, for something that went to `at`.
fn bounce(at: f64, length: f64) -> f64 {
    let at = if at < 0.0 {
        -at
    } else if at >= length {
        2.0 * length - at
    } else {
        at
    };
    at.max(0.0).min(length - 1e-6)
}

/// What a creature senses of those around it.
struct Senses {
    values: [f64; SENSES.len()],
    /// The tastiest stranger that it touches, and the nearest of its family.
    touching: Option<Item>,
    family: Option<Item>,
}

/// The nearest of a sort, as squared distance and direction.
#[derive(Clone, Copy)]
struct Found {
    gap: f64,
    direction: f64,
    who: Option<Item>,
}
const NOBODY: Found = Found { gap: f64::INFINITY, direction: 0.0, who: None };

impl World {
    /// A world that has everything but life. `saves` fills in the rest for one that has gone on for a while.
    pub fn bare(settings: Settings, plain: bool, rules: Rc<Rules>, rng: Mersenne, terrain: Terrain) -> Self {
        let r = &rules.world;
        let origins = settings.start != Start::Classic;
        let mut settings = settings;
        if plain || !origins {
            (settings.seasons, settings.nights) = (0.0, 0.0);
        }
        let (width, height) = (settings.width, settings.height);
        let medium = rules.terrain.width * rules.terrain.height;
        let room = if settings.wrap { 1.0 } else { 4.0 };
        let mut w = World {
            museum_rng: Mersenne::new(settings.seed),
            rng,
            terrain,
            tick: 0,
            births: 0,
            paired: 0,
            lit: false,
            light_found: None,
            bodies: vec![],
            living: vec![],
            free: vec![],
            remains: vec![],
            next_id: 1,
            species: Species::default(),
            fossils: vec![],
            niches: vec![],
            origins,
            most: (r.max_population * width * height / medium).round_ties_even() as usize,
            spans: [width * room, height * room, width * room / 2.0, height * room / 2.0],
            columns: (width * room / r.cell).floor() as i64,
            rows: (height * room / r.cell).floor() as i64,
            usual_light: r.light * settings.light * if origins { r.origins_light } else { 1.0 },
            daylight: 1.0,
            sight: 1.0,
            light: 0.0,
            grid: Grid::default(),
            settings,
            rules: rules.clone(),
        };
        // One more each way, as something can end up exactly at the far edge. Python finds nobody there either.
        w.grid.columns = (width / r.cell).ceil() as usize + 1;
        w.grid.rows = (height / r.cell).ceil() as usize + 1;
        w.grid.squares = vec![vec![]; w.grid.columns * w.grid.rows];
        w.turn();
        w
    }

    pub fn new(settings: Settings, plain: bool, rules: Rules) -> Self {
        let rules = Rc::new(rules);
        let mut rng = Mersenne::new(settings.seed);
        let terrain = Terrain::new(&settings, plain, &rules, &mut rng);
        let area = settings.width * settings.height / (rules.terrain.width * rules.terrain.height);
        let start = settings.start;
        let mut w = World::bare(settings, plain, rules.clone(), rng, terrain);
        let s = &rules.starters;
        // (DNA, how many, whether each gets its own color)
        let founders: Vec<(Dna, f64, bool)> = match start {
            Start::Blank => vec![],
            Start::Origins => vec![(crate::genome::split(&s.first_cells), 150.0, false)],
            Start::Classic => [
                (&s.plant, 260.0, false),
                (&s.water_plant, 120.0, false),
                (&s.ancestor, 100.0, true),
                (&s.fish, 50.0, true),
                (&s.hunter, 8.0, false),
            ]
            .map(|(dna, count, varied)| (crate::genome::split(dna), count, varied))
            .into(),
        };
        for (dna, count, varied) in founders {
            for _ in 0..(count * area).round_ties_even().max(1.0) as usize {
                let mut dna = dna.clone();
                if varied {
                    dna[0][HUE] = w.rng.unit(); // so there are several families from the start
                }
                let grown = if start == Start::Origins {
                    first_wires(&dna, rules.world.first_wires as usize, &rules, &mut w.rng)
                } else {
                    dna.clone()
                };
                let founder = w.add(grown, None);
                w.raise(founder, dna);
            }
        }
        w
    }

    fn vacancy(&mut self, c: Creature) -> usize {
        if let Some(slot) = self.free.pop() {
            self.bodies[slot] = c;
            slot
        } else {
            self.bodies.push(c);
            self.bodies.len() - 1
        }
    }

    fn new_id(&mut self) -> u64 {
        self.next_id += 1;
        self.next_id - 1
    }

    /// Place a new creature somewhere random that suits it, if there is anywhere.
    pub fn add(&mut self, dna: Dna, parent: Option<Rc<str>>) -> usize {
        let rules = self.rules.clone();
        let mut c = Creature::new(self.new_id(), dna, Some(1.0), &rules);
        c.facing = self.rng.between(0.0, 360.0);
        for _ in 0..60 {
            c.x = self.rng.between(0.0, self.settings.width);
            c.y = self.rng.between(0.0, self.settings.height);
            if self.suits(&c) {
                break;
            }
        }
        c.species = self.species.classify(&c.design, parent.as_deref(), &rules).into();
        if parent.is_none() && c.vitals().light > 0.0 {
            self.lit = true; // it was put here, so nothing alive found out how to live on light
        }
        let slot = self.vacancy(c);
        self.welcome(slot);
        slot
    }

    /// A creature's way of life: role, and whether it is built for water.
    fn niche(&self, c: &Creature) -> (Role, bool) {
        let (role, v) = (c.role(&self.rules), c.vitals());
        if role.lives_on_light() {
            (Role::Plant, v.roots == 0.0)
        } else {
            (role, v.breathe_water > v.breathe_air)
        }
    }

    /// Note it as the latest of its way of life to do well.
    fn raise(&mut self, slot: usize, dna: Dna) {
        let c = &self.bodies[slot];
        let (role, water) = self.niche(c);
        let species = c.species.clone();
        match self.niches.iter_mut().find(|n| (n.0, n.1) == (role, water)) {
            Some(known) => (known.2, known.3) = (dna, species),
            None => self.niches.push((role, water, dna, species)),
        }
    }

    /// If a way of life has died out, a few of its last successful kind arrive.
    fn wander_in(&mut self) {
        let alive: Vec<(Role, bool)> = self.living.iter().map(|i| self.niche(&self.bodies[*i])).collect();
        for (role, water, dna, species) in self.niches.clone() {
            if !alive.contains(&(role, water)) {
                for _ in 0..self.rules.world.wanderers as usize {
                    self.add(dna.clone(), Some(species.clone()));
                }
            }
        }
    }

    fn suits(&self, c: &Creature) -> bool {
        let (rules, v) = (&*self.rules, c.vitals());
        let tile = self.tile(c.x, c.y);
        let (depth, rock) = (self.terrain.depth[tile], self.terrain.rock[tile]);
        if c.form.is_plant {
            return (depth > 0.0) != (v.roots > 0.0) && rock == 0.0;
        }
        if c.role(rules) == Role::Soaker && self.origins && self.terrain.broth[tile] < 1.0 {
            return false;
        }
        c.breath(depth) > 0.95 && c.top_speed(depth, rock, rules) > 0.6 * v.speed.max(v.swim)
    }

    fn welcome(&mut self, slot: usize) {
        let r = &self.rules.world;
        let c = &mut self.bodies[slot];
        c.leafy_line |= c.vitals().light > 0.0;
        if c.leafy_line && !self.lit {
            self.lit = true;
            if self.tick != 0 && self.light_found.is_none() {
                self.light_found = Some(self.tick);
            }
        }
        c.lifespan = c.design.longevity * self.rng.between(0.6, 1.4);
        c.next_breeding = 1 + self.rng.below(r.breed_wait as usize) as i64 + (c.design.longevity * r.mature) as i64;
        self.living.push(slot);
    }

    fn tile(&self, x: f64, y: f64) -> usize {
        self.terrain.tile(x, y, &self.rules)
    }

    fn depth_at(&self, x: f64, y: f64) -> f64 {
        self.terrain.depth[self.tile(x, y)]
    }

    /// Set the light for the time of day and year. It averages out to the usual.
    fn turn(&mut self) {
        let (nights, tick) = (self.settings.nights, self.tick as f64);
        self.daylight = Terrain::daylight(tick, nights, &self.rules);
        self.sight = 1.0 - (1.0 - self.rules.world.night_sight) * (1.0 - self.daylight);
        self.light = self.usual_light * self.daylight / (1.0 - nights / 2.0) * Terrain::season(tick, self.settings.seasons, &self.rules);
    }

    fn link(&self, slot: usize) -> Link {
        Link { slot, id: self.bodies[slot].id }
    }

    /// The creature that a link leads to, if it is alive.
    fn follow(&self, link: Link) -> Option<&Creature> {
        Some(&self.bodies[link.slot]).filter(|c| c.id == link.id && c.alive())
    }

    fn thing(&self, item: Item) -> &dyn Thing {
        match item {
            Item::Living(i) => &self.bodies[i],
            Item::Dead(i) => &self.remains[i],
        }
    }

    // --- one tick ---

    pub fn step(&mut self) {
        let rules = self.rules.clone();
        let r = &rules.world;
        self.tick += 1;
        self.turn();
        self.fill_grid();
        let mut order: Vec<usize> = (0..self.remains.len()).collect();
        if self.tick % r.heap_every as i64 == 0 {
            order = self.pile_up();
        }
        if self.tick % rules.terrain.weather_every as i64 == 0 {
            self.terrain.weather(&rules, &mut self.rng);
        }
        self.shine();

        let rooted_every = r.rooted_every as i64;
        let mut newborns = vec![];
        for turn in 0..self.living.len() {
            let i = self.living[turn];
            if !self.bodies[i].alive() {
                continue; // eaten earlier this tick
            }
            self.bodies[i].age += 1;
            let (held, age) = (self.bodies[i].held, self.bodies[i].age);
            if !held || age % rooted_every == 0 {
                self.live(i, if held { rooted_every } else { 1 });
            }
            let c = &self.bodies[i];
            let room = self.living.len() + newborns.len() < self.most;
            if room && fertile(c) && c.energy > c.form.build_cost * c.design.breed_at {
                if let Some(child) = self.breed(i) {
                    newborns.push(child);
                    self.births += 1;
                    self.paired += (self.bodies[child].parentage.len() > 1) as i64;
                }
            }
        }

        // Whatever is left of the dead stays, in the order that piling up left them.
        let mut kept: Vec<Remains> = vec![];
        let mut old: Vec<Option<Remains>> = std::mem::take(&mut self.remains).into_iter().map(Some).collect();
        kept.extend(order.into_iter().filter_map(|i| old[i].take()).filter(|r| r.alive()));
        for i in std::mem::take(&mut self.living) {
            let c = &self.bodies[i];
            if c.alive() && (c.age as f64) < c.lifespan {
                self.living.push(i);
            } else {
                kept.push(Remains::new(c, &rules));
                self.bury(i);
                self.die(i);
            }
        }
        self.remains = kept;
        for child in newborns {
            self.welcome(child);
        }
        if self.tick % r.wander_every as i64 == 0 && !self.origins {
            self.wander_in();
        }
        if self.tick % rules.chronicle.every as i64 == 0 {
            let names: HashSet<&str> =
                self.living.iter().map(|i| &*self.bodies[*i].species).chain(self.fossils.iter().map(|f| &**f)).collect();
            self.species.keep(&names);
        }
    }

    fn fill_grid(&mut self) {
        let rules = self.rules.clone();
        let cell = rules.world.cell;
        let mut grid = std::mem::take(&mut self.grid);
        grid.squares.iter_mut().for_each(Vec::clear);
        let square = |x: f64, y: f64| (y / cell).floor() as usize * grid.columns + (x / cell).floor() as usize;
        for i in &self.living {
            let c = &self.bodies[*i];
            grid.squares[square(c.x, c.y)].push(Item::Living(*i));
        }
        for i in 0..self.remains.len() {
            let rotted = self.remains[i].rot(rules.world.rot);
            let (x, y) = self.remains[i].at();
            self.waste(x, y, rotted);
            if self.origins && self.depth_at(x, y) > 0.0 {
                if let Some((x, y, _, _)) = self.carried(x, y) {
                    (self.remains[i].x, self.remains[i].y) = (x, y);
                }
            }
            let (x, y) = self.remains[i].at();
            grid.squares[square(x, y)].push(Item::Dead(i));
        }
        self.grid = grid;
    }

    /// Merge remains lying on the same tile, the smaller onto the larger. Returns the order they are in from now on.
    fn pile_up(&mut self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.remains.len()).collect();
        order.sort_by(|a, b| self.remains[*b].health.total_cmp(&self.remains[*a].health));
        let mut heaps = vec![usize::MAX; self.terrain.depth.len()];
        let mut left = vec![];
        for i in order {
            if self.remains[i].alive() {
                let tile = self.tile(self.remains[i].x, self.remains[i].y);
                if heaps[tile] == usize::MAX {
                    heaps[tile] = i;
                    left.push(i);
                } else {
                    let more = self.remains[i].clone();
                    self.remains[heaps[tile]].add(&more, &self.rules);
                    self.remains[i].health = 0.0;
                }
            }
        }
        left
    }

    /// Give a dead creature its chance to become a fossil.
    fn bury(&mut self, i: usize) {
        let (r, c) = (&self.rules.museum, &self.bodies[i]);
        if (c.age as f64) < r.min_age {
            return;
        }
        let mut chance = r.dry_chance + (r.wet_chance - r.dry_chance) * self.terrain.moisture[self.tile(c.x, c.y)];
        if !c.role(&self.rules).lives_on_light() {
            chance *= r.animal_bonus;
        }
        if self.museum_rng.unit() < chance {
            if self.fossils.len() >= r.max_fossils as usize {
                self.fossils.remove(self.museum_rng.below(self.fossils.len()));
            }
            self.fossils.push(c.species.clone());
        }
    }

    /// Leave the world, letting go of everyone.
    fn die(&mut self, i: usize) {
        self.leave_home(i);
        let me = self.link(i);
        for child in std::mem::take(&mut self.bodies[i].young) {
            self.bodies[child.slot].parents.retain(|p| *p != me);
        }
        self.bodies[i].id = 0; // so that no link leads here
        self.free.push(i);
    }

    fn leave_home(&mut self, i: usize) {
        let me = self.link(i);
        for parent in std::mem::take(&mut self.bodies[i].parents) {
            self.bodies[parent.slot].young.retain(|child| *child != me);
        }
    }

    /// Everything a creature does in a tick but breed, or in several `ticks` at once if it is rooted.
    fn live(&mut self, i: usize, ticks: i64) {
        let rules = self.rules.clone();
        let r = &rules.world;
        if self.bodies[i].age % r.rooted_every as i64 == 0 {
            self.bodies[i].held = self.anchored(i); // only then, so that no tick is lived twice or left out
        }
        let c = &mut self.bodies[i];
        if c.design.traits.dormancy > 0.0 {
            c.rest(ticks, &rules);
        }
        // A stump has less to keep alive than a whole plant, and lost leaves need no upkeep.
        let mut need = if c.held { c.health / c.vitals().health } else { 1.0 };
        if c.lost != 0.0 && c.vitals().light > 0.0 {
            let leaves = c.form.leaf_upkeep;
            need = need * (1.0 - leaves) + c.foliage(&rules) * leaves;
        }
        c.energy -= c.form.upkeep * c.activity * need * ticks as f64;
        let (x, y) = c.at();
        let tile = self.terrain.tile(x, y, &rules);
        self.breathe(i, tile, ticks);
        let plant = self.bodies[i].form.is_plant;
        if self.origins && !plant {
            self.dry(i, tile, ticks);
        }
        if !self.terrain.blooms.is_empty() && self.bodies[i].age % (r.sicken_every as i64) < ticks && !plant {
            self.sicken(i);
        }
        let c = &mut self.bodies[i];
        if c.bleeding != 0.0 || c.venom != 0.0 {
            c.suffer(ticks, &rules);
        } else {
            c.heal(ticks, &rules);
        }
        if !c.dormant {
            c.grow_up(&rules);
        }
        if c.age % (r.strain_every as i64) < ticks {
            let worse = c.hardship(&rules) - c.strain;
            c.strain += worse * r.strain_every / if worse > 0.0 { r.strain_takes } else { r.strain_lasts };
            c.ordeal = c.ordeal.max(c.strain);
        }
        if !c.parents.is_empty() && c.age as f64 >= r.young_until {
            self.leave_home(i);
        }
        if self.origins {
            self.drift(i);
            self.soak(i, ticks);
        }
        let c = &self.bodies[i];
        if c.design.can_act && !c.dormant {
            if !c.design.simple {
                self.act(i, ticks);
            } else if c.age % r.twitch_every as i64 == 0 {
                self.twitch(i);
            } else if c.pace != 0.0 && !c.clinging {
                let depth = self.depth_at(c.x, c.y);
                self.swim(i, c.facing, c.pace, depth);
            }
        }
        let c = &self.bodies[i];
        if self.origins && c.vitals().bite > 0.0 && !c.dormant && !c.design.nerves.bites && c.age % r.sip_every as i64 == 0 {
            self.sip(i);
        }
    }

    /// Share each square's light by leaf area, so crowding means less for everyone. How much of its share a plant can use depends on the
    /// soil and its water.
    fn shine(&mut self) {
        let rules = self.rules.clone();
        let r = &rules.world;
        self.lit = false;
        let (mut leafy, mut claims) = (vec![], vec![]);
        for square in 0..self.grid.squares.len() {
            leafy.clear();
            claims.clear();
            let (mut area, mut litter) = (0.0, 0.0);
            for item in &self.grid.squares[square] {
                match *item {
                    Item::Dead(i) => litter += self.remains[i].mass * self.remains[i].left(),
                    Item::Living(i) if self.bodies[i].vitals().light > 0.0 => {
                        let c = &self.bodies[i];
                        let v = c.vitals();
                        let working = v.light * c.design.appetite * c.activity;
                        area += working;
                        // Whoever is there first gets the best light, so seeds that sprout in a crowd struggle, and so does whoever
                        // stands under a tree. Mouths cost their owners some of their share, which goes to their neighbors.
                        let settled = (r.seedling + (1.0 - r.seedling) * c.age as f64 / r.established).min(1.0);
                        let tall = if v.height > 0.0 && self.anchored(i) { 1.0 + r.tall * v.height } else { 1.0 };
                        leafy.push(i);
                        claims.push(working * v.leaf_focus * settled * tall);
                    }
                    _ => {}
                }
            }
            if leafy.is_empty() {
                continue;
            }
            self.lit = true;
            let claimed: f64 = claims.iter().sum();
            let caught = self.light * area / (area + r.leaf_half + litter * r.smother) / if claimed != 0.0 { claimed } else { 1.0 };
            for (i, claim) in leafy.iter().zip(&claims) {
                let c = &mut self.bodies[*i];
                let mut ticks = 1.0;
                if c.held {
                    if (c.age + 1) % r.rooted_every as i64 != 0 {
                        continue; // it gets all its light on its turn, which is later this tick
                    }
                    ticks = r.rooted_every;
                }
                let ground = &mut self.terrain;
                let tile = ground.tile(c.x, c.y, &rules);
                let depth = ground.depth[tile];
                let mut share = caught * claim * ticks;
                let drunk = drink(c, depth, ground.moisture[tile], ticks, &rules);
                if c.water == 0.0 && c.vitals().roots == 0.0 {
                    // Nothing holds it up or feeds it water here. With roots it would only stop growing until the rain.
                    c.health -= r.parch * c.vitals().health * c.activity;
                }
                let growth = drunk * (0.3 + 1.1 * richness(c, ground.fertility[tile], depth, &rules));
                if c.lost != 0.0 {
                    share *= c.foliage(&rules);
                }
                let bright = if depth > 0.0 || !self.origins { 1.0 - r.deep_shade * depth } else { r.land_light };
                let grown = share * growth * bright * (1.0 - r.trap_waste * (1.0 - c.vitals().leaf_focus));
                let leaked = if depth > 0.0 && self.origins { grown * r.leak } else { 0.0 };
                ground.stir(tile, leaked, &rules);
                c.earn(grown - leaked, Source::Light);
                ground.enrich(tile, -grown * r.uses_soil);
                c.fed = (c.fed - grown * r.fed_used).max(0.0);
            }
        }
    }

    fn breathe(&mut self, i: usize, tile: usize, ticks: i64) {
        let c = &mut self.bodies[i];
        let breath = c.breath(self.terrain.depth[tile]);
        c.choking = 1.0 - breath;
        if breath < 1.0 {
            let choke = self.rules.world.choke;
            c.health -= c.choking * choke * c.vitals().health * c.design.traits.metabolic_pace * c.activity * ticks as f64;
        }
    }

    /// Animals lose water through their skin on land. Scales hold it in, and food has some.
    fn dry(&mut self, i: usize, tile: usize, ticks: i64) {
        let (r, c) = (&self.rules.world, &mut self.bodies[i]);
        if self.terrain.depth[tile] > 0.0 {
            c.water = c.vitals().tank;
            return;
        }
        let skin = pow(c.vitals().mass, 2.0 / 3.0) * (1.0 - c.vitals().sealed) * c.design.thirst * c.activity;
        c.water = (c.water - r.skin_thirst * skin * (1.0 - r.damp_saves * self.terrain.moisture[tile]) * ticks as f64).max(0.0);
        if c.water == 0.0 {
            c.health -= r.parch * c.vitals().health * c.activity * ticks as f64;
        }
    }

    /// Poison blooms hurt animals, worst in the middle. An antidote saves them, wholly if it is strong.
    fn sicken(&mut self, i: usize) {
        let r = &self.rules.world;
        let mut worst = 0.0f64;
        for bloom in &self.terrain.blooms {
            let c = &self.bodies[i];
            let (dx, dy) = self.gap((c.x, c.y), (bloom.x, bloom.y));
            let deep = 1.0 - (dx * dx + dy * dy) / (bloom.radius * bloom.radius);
            if deep > 0.0 {
                worst = worst.max(deep * bloom.strength(&self.rules));
            }
        }
        if worst != 0.0 {
            let c = &mut self.bodies[i];
            let harm = r.bloom_harm * worst * (1.0 - c.vitals().tolerant_gut);
            c.health -= harm * c.vitals().health * c.activity * r.sicken_every;
        }
    }

    /// Sense, think, then do what its nerves say. Whatever is rooted thinks once in several `ticks`, but does as much.
    fn act(&mut self, i: usize, ticks: i64) {
        let rules = self.rules.clone();
        let r = &rules.world;
        let tile = self.tile(self.bodies[i].x, self.bodies[i].y);
        let (depth, rock) = (self.terrain.depth[tile], self.terrain.rock[tile]);
        let senses = self.sense(i, depth, ticks);
        let attacker = self.attacker(i);
        let anchored = self.anchored(i);
        let c = &mut self.bodies[i];
        let mut d = c.design.nerves.think(&senses.values, &mut c.memory);
        (c.calling, c.clicking) = (d.call, d.click);
        c.energy -= (yes(d.call) + yes(d.click)) * rules.creatures.voice_cost * c.form.upkeep * ticks as f64;
        if anchored {
            d.go = 0.0;
        } else if c.clinging {
            // It stays at a meal unless its own wiring drives it off.
            d.go = (d.go - innate_go(c.memory[0], &rules)).max(0.0);
        }
        let distance = d.go * c.top_speed(depth, rock, &rules);
        let mut heading = c.facing + d.turn * r.max_turn;
        if d.tumble != 0.0 && c.age % (r.twitch_every as i64) < ticks {
            heading += self.rng.bell() * (r.tumble * d.tumble) * r.twitch_every.sqrt();
        }
        self.swim(i, heading, distance, depth);

        let target = match senses.touching {
            Some(stranger) if d.bite => Some(stranger),
            _ if d.bite_family => senses.family,
            _ => None,
        };
        if let Some(target) = target {
            let c = &self.bodies[i];
            if c.vitals().bite > 0.0 && !c.spares(self.thing(target), &rules) {
                self.eat(i, target, ticks as f64);
            }
        }
        if let Some(attacker) = attacker.filter(|a| d.defend && self.touching(i, &self.bodies[a.slot])) {
            // A parent that bit its own young defends them against itself, in 0.1. That is a mistake, to be put right once this no longer
            // has to match.
            let strength = self.bodies[i].strike(ticks, &rules);
            self.bodies[attacker.slot].struck(strength, ticks, &rules);
        }
        if d.feed_young {
            let mut neediest: Option<(f64, usize)> = None;
            for child in &self.bodies[i].young {
                let other = &self.bodies[child.slot];
                let need = other.energy / other.form.build_cost;
                if self.touching(i, other) && neediest.is_none_or(|(least, _)| need < least) {
                    neediest = Some((need, child.slot));
                }
            }
            if let Some((_, child)) = neediest {
                let (c, child) = self.pair(i, child);
                c.feed(child, ticks, &rules);
            }
        }
    }

    fn pair(&mut self, a: usize, b: usize) -> (&mut Creature, &mut Creature) {
        let [a, b] = self.bodies.get_disjoint_mut([a, b]).expect("nothing deals with itself");
        (a, b)
    }

    /// Whether it has roots in the ground, which hold it fast. They can't reach the bottom of deep water.
    fn anchored(&self, i: usize) -> bool {
        let c = &self.bodies[i];
        c.vitals().roots > 0.0 && self.depth_at(c.x, c.y) < self.rules.world.root_reach
    }

    /// Whether it lives by waiting for prey to touch it, instead of chasing any.
    fn waits(&self, i: usize) -> bool {
        self.bodies[i].vitals().light > 0.0 || self.anchored(i)
    }

    /// Bite, keep what it can digest, and leave the rest as droppings.
    fn eat(&mut self, i: usize, target: Item, strength: f64) {
        let rules = self.rules.clone();
        let r = &rules.world;
        let (c, other) = (&self.bodies[i], self.thing(target));
        let mut kept = c.digestion(other, &rules);
        let mut strength = strength;
        if self.waits(i) {
            strength *= c.grip_on(other, &rules);
        }
        let strength = strength * c.willing(other); // bitter food is let go sooner
        let (source, taken) = match target {
            Item::Living(t) => {
                let light = self.bodies[t].role(&rules).lives_on_light();
                let link = self.link(i);
                let (c, other) = self.pair(i, t);
                (if light { Source::Plants } else { Source::Animals }, c.bite(other, link, strength, &rules))
            }
            Item::Dead(t) => {
                let source = if self.remains[t].hunted_by(c) { Source::Animals } else { Source::Remains };
                (source, self.bodies[i].bite_remains(&mut self.remains[t], strength, &rules))
            }
        };
        let trap = self.bodies[i].vitals().light > 0.0 && self.anchored(i);
        let c = &mut self.bodies[i];
        let (x, y) = c.at();
        let wasted = if trap {
            kept *= r.trap_energy;
            c.fed = (c.fed + taken * r.trap_feeds).min(c.design.adult_cost);
            taken * (1.0 - kept - r.trap_feeds)
        } else {
            taken * (1.0 - kept)
        };
        c.earn(taken * kept, source);
        c.water = (c.water + taken * r.food_water).min(c.vitals().tank);
        self.waste(x, y, wasted);
    }

    /// Let food that nothing kept feed the ground, and the broth if this is water.
    fn waste(&mut self, x: f64, y: f64, energy: f64) {
        let tile = self.tile(x, y);
        self.terrain.enrich(tile, energy * self.rules.world.feeds_soil);
        if self.origins {
            self.terrain.stir(tile, energy * self.rules.world.crumbs, &self.rules);
        }
    }

    /// Take in broth through the skin.
    fn soak(&mut self, i: usize, ticks: i64) {
        let tile = self.tile(self.bodies[i].x, self.bodies[i].y);
        let c = &mut self.bodies[i];
        let broth = &mut self.terrain.broth[tile];
        if *broth != 0.0 && self.terrain.depth[tile] > 0.0 {
            let share = (self.rules.world.soak * c.vitals().soak * c.activity).min(0.5);
            let taken = *broth * if ticks == 1 { share } else { 1.0 - pow(1.0 - share, ticks as f64) };
            *broth -= taken;
            c.earn(taken, Source::Broth);
        }
    }

    /// Let the current carry it. Roots in the bottom stop it, and so does holding on to food, for what can move by itself. Something
    /// that can move faces its own way meanwhile, and anything else turns with the water.
    fn drift(&mut self, i: usize) {
        let c = &self.bodies[i];
        if self.depth_at(c.x, c.y) == 0.0 || c.clinging || self.anchored(i) {
            return;
        }
        if let Some((x, y, across, down)) = self.carried(c.x, c.y) {
            let c = &mut self.bodies[i];
            (c.x, c.y) = (x, y);
            if !c.design.can_act {
                c.facing = wrap(direction(across, down), 360.0);
            }
        }
    }

    /// Where something ends up that went to a place: across the edge, or bounced off the wall.
    fn place(&self, x: f64, y: f64) -> (f64, f64) {
        let (width, height) = (self.settings.width, self.settings.height);
        if self.settings.wrap {
            (wrap(x, width), wrap(y, height))
        } else {
            (bounce(x, width), bounce(y, height))
        }
    }

    /// Where the current takes something, and which way that is.
    fn carried(&self, x: f64, y: f64) -> Option<(f64, f64, f64, f64)> {
        let (across, down) = self.terrain.current(x, y, &self.rules);
        let (x, y) = self.place(x + across, y + down);
        ((across != 0.0 || down != 0.0) && self.depth_at(x, y) > 0.0).then_some((x, y, across, down))
    }

    /// The grid squares within this distance of a place, along one side of the world.
    fn squares(&self, at: f64, reach: f64) -> RangeInclusive<i64> {
        let cell = self.rules.world.cell;
        ((at - reach) / cell).floor() as i64..=((at + reach) / cell).floor() as i64
    }

    /// Everything in the squares within this distance of a place, in the order that Python looks at them.
    fn near(&self, (x, y): (f64, f64), reach: f64) -> impl Iterator<Item = Item> + '_ {
        let down = self.squares(y, reach);
        self.squares(x, reach)
            .flat_map(move |gx| down.clone().map(move |gy| (gx, gy)))
            .flat_map(|(gx, gy)| self.grid.at(gx.rem_euclid(self.columns), gy.rem_euclid(self.rows)))
            .copied()
    }

    /// Feed on whatever is touching a mouth that no nerves control. The only family it spares are its parents, young, brothers and
    /// sisters.
    fn sip(&mut self, i: usize) {
        let rules = self.rules.clone();
        let c = &self.bodies[i];
        let (mut best, mut richest, waits) = (None, 0.0, self.waits(i));
        for item in self.near(c.at(), c.form.radius + 15.0) {
            let other = self.thing(item);
            if item == Item::Living(i) || !other.alive() || !self.touching(i, other) {
                continue;
            }
            if matches!(item, Item::Living(k) if c.close_kin(&self.bodies[k])) || c.spares(other, &rules) {
                continue;
            }
            let mut worth = c.digestion(other, &rules) * c.hold(other, &rules) * c.cuts(other, &rules) * c.willing(other);
            if waits {
                worth *= c.grip_on(other, &rules);
            }
            if worth > richest {
                (best, richest) = (Some(item), worth);
            }
        }
        // It nibbles at a stripped plant in passing, but doesn't stay for it.
        let moves = c.vitals().swim != 0.0 || c.vitals().speed != 0.0;
        self.bodies[i].clinging = best.is_some_and(|item| !self.thing(item).stripped(&rules)) && moves;
        if let Some(item) = best {
            self.eat(i, item, rules.creatures.absorb * rules.world.sip_every);
        }
    }

    /// How far it is from one place to another, across and down, the short way round.
    fn gap(&self, from: (f64, f64), to: (f64, f64)) -> (f64, f64) {
        let [span_x, span_y, half_x, half_y] = self.spans;
        (wrap(to.0 - from.0 + half_x, span_x) - half_x, wrap(to.1 - from.1 + half_y, span_y) - half_y)
    }

    fn distance(&self, i: usize, other: &dyn Thing) -> f64 {
        let (dx, dy) = self.gap(self.bodies[i].at(), other.at());
        hypot(dx, dy)
    }

    fn touching(&self, i: usize, other: &dyn Thing) -> bool {
        self.distance(i, other) <= self.bodies[i].form.radius + other.radius() + self.rules.world.reach
    }

    /// Whatever bit it recently, if that is still alive.
    fn own_attacker(&mut self, i: usize) -> Option<Link> {
        let c = &self.bodies[i];
        let by = c.bitten_by?;
        if self.follow(by).is_none() || (c.age - c.bitten_at) as f64 > self.rules.creatures.attack_memory {
            self.bodies[i].bitten_by = None;
            return None;
        }
        Some(by)
    }

    /// Whatever recently bit it, or failing that, one of its young.
    fn attacker(&mut self, i: usize) -> Option<Link> {
        self.own_attacker(i).or_else(|| self.young_attacker(i))
    }

    fn young_attacker(&mut self, i: usize) -> Option<Link> {
        (0..self.bodies[i].young.len()).find_map(|k| self.own_attacker(self.bodies[i].young[k].slot))
    }

    /// The young, attacker and parent senses, in the order of `SENSES`.
    fn sense_kin(&mut self, i: usize) -> [f64; 7] {
        let mut values = [0.0; 7];
        if !self.bodies[i].young.is_empty() {
            let mut young = std::mem::take(&mut self.bodies[i].young);
            young.retain(|child| self.follow(*child).is_some()); // some may have been eaten this tick
            self.bodies[i].young = young;
        }
        let near_and_side = |w: &World, other: &Creature| {
            let (dx, dy) = w.gap(w.bodies[i].at(), other.at());
            let distance = hypot(dx, dy);
            let reach = w.rules.world.care_range * (1.0 - other.vitals().masked); // a mask hides it from family too
            if distance >= reach {
                (0.0, 0.0)
            } else {
                (1.0 - distance / reach, side(direction(dx, dy) - w.bodies[i].facing) / 180.0)
            }
        };
        let mut nearest: Option<(f64, usize)> = None;
        for child in &self.bodies[i].young {
            let distance = self.distance(i, &self.bodies[child.slot]);
            if nearest.is_none_or(|(least, _)| distance < least) {
                nearest = Some((distance, child.slot));
            }
        }
        if let Some((_, child)) = nearest {
            let child = &self.bodies[child];
            (values[0], values[1]) = near_and_side(self, child);
            values[2] = (1.0 - child.energy / child.form.build_cost).clamp(0.0, 1.0);
            values[3] = yes(self.young_attacker(i).is_some());
        }
        if let Some(attacker) = self.attacker(i) {
            values[4] = near_and_side(self, &self.bodies[attacker.slot]).1;
        }
        let mut best: Option<(f64, f64)> = None;
        for parent in &self.bodies[i].parents {
            let found = near_and_side(self, &self.bodies[parent.slot]);
            if best.is_none_or(|b| found > b) {
                best = Some(found);
            }
        }
        (values[5], values[6]) = best.unwrap_or_default();
        values
    }

    /// What `act` comes to for a creature with only innate nerves and no nose. It goes on that way for several ticks.
    fn twitch(&mut self, i: usize) {
        let rules = self.rules.clone();
        let every = rules.world.twitch_every;
        let c = &mut self.bodies[i];
        let pain = c.pain(every as i64, &rules);
        let gaining = c.gaining(every as i64, &rules);
        c.pace = 0.0;
        if c.clinging || self.anchored(i) {
            return;
        }
        let c = &self.bodies[i];
        let tile = self.tile(c.x, c.y);
        let (go, tumble) = reflex(gaining, pain, c.choking, &rules);
        let turn = if tumble != 0.0 { self.rng.bell() * (rules.world.tumble * tumble) * every.sqrt() } else { 0.0 };
        let depth = self.terrain.depth[tile];
        self.swim(i, c.facing + turn, go * c.top_speed(depth, self.terrain.rock[tile], &rules), depth);
    }

    /// Move it under its own power, for a tick.
    fn swim(&mut self, i: usize, heading: f64, distance: f64, depth: f64) {
        let rules = self.rules.clone();
        let c = &self.bodies[i];
        let (mut heading, mut distance) = (heading, distance * (c.freedom(&rules) * c.vigor(&rules)));
        if depth > 0.0 && distance != 0.0 && c.vitals().speed == 0.0 {
            // It feels as far ahead as it would get in a few ticks. Any closer, and the tide leaves it on the beach.
            let (ahead, stride) = (heading.to_radians(), distance * rules.world.twitch_every);
            if self.depth_at(c.x + cos(ahead) * stride, c.y + sin(ahead) * stride) == 0.0 {
                (heading, distance) = (heading + 180.0, 0.0); // fins can't push it onto dry land
            }
        }
        let c = &mut self.bodies[i];
        c.go(heading, distance, &rules);
        c.pace = distance;
        if distance > 0.05 {
            c.last_moved = c.age;
        }
        let from = c.at();
        let to = self.place(from.0, from.1);
        let c = &mut self.bodies[i];
        if !self.settings.wrap && to != from {
            // It turns away from the wall.
            let ahead = c.facing.to_radians();
            let (across, along) = (cos(ahead), sin(ahead));
            let turned = |v: f64, stayed: bool| if stayed { v } else { -v };
            c.facing = wrap(direction(turned(across, to.0 == from.0), turned(along, to.1 == from.1)), 360.0);
        }
        (c.x, c.y) = to;
    }

    /// Everything its nerves could feel.
    fn sense(&mut self, i: usize, depth: f64, ticks: i64) -> Senses {
        let rules = self.rules.clone();
        let r = &rules.world;
        let c = &self.bodies[i];
        let v = c.vitals();
        let (sight, smell_range, hearing) = (&c.form.sight, v.smell_range, v.hearing);
        let widest = v.vision_range.max(smell_range).max(c.form.radius * 2.0).max(hearing * rules.creatures.loudest);
        let (mut still, mut moving, mut family) = (NOBODY, NOBODY, NOBODY);
        let (mut touched, mut touched_family, mut family_gap) = (None, None, f64::INFINITY);
        let (mut taste, mut bitter, mut scent, mut alarm) = (0.0, 0.0, 0.0, 0.0f64);
        let (mut across, mut along) = (0.0, 0.0); // where the scent comes from
        let (mut sound, mut echo) = ((0.0, 0.0), (0.0, 0.0)); // closeness and direction
        let sided = v.smell_sides > 0.0;

        // The margin covers neighbors with big bodies, or that moved since the grid was made.
        let notices = c.design.nerves.touches || !sight.is_blind() || smell_range > 0.0 || hearing > 0.0;
        for item in notices.then(|| self.near(c.at(), widest + 15.0)).into_iter().flatten() {
            let other = self.thing(item);
            let (dx, dy) = self.gap(c.at(), other.at());
            let gap = dx * dx + dy * dy;
            let contact = c.form.radius + other.radius() + r.reach;
            if gap > widest * widest && gap > contact * contact || item == Item::Living(i) || !other.alive() {
                continue;
            }
            let kin = c.looks_like(other, &rules);
            if gap <= contact * contact {
                if kin {
                    if gap < family_gap {
                        (touched_family, family_gap) = (Some(item), gap);
                    }
                } else {
                    let worth = c.digestion(other, &rules) * c.hold(other, &rules) * c.cuts(other, &rules) * c.willing(other);
                    if worth > taste {
                        (touched, taste, bitter) = (Some(item), worth, other.bitter());
                    }
                }
            }
            if gap < smell_range * smell_range {
                let (leafy, fleshy) = other.scent(1.0 - gap.sqrt() / smell_range, &rules);
                let reeks = v.smell_leaf * leafy + v.smell_flesh * fleshy;
                scent += reeks;
                if gap != 0.0 && sided {
                    across += reeks * dx / gap.sqrt();
                    along += reeks * dy / gap.sqrt();
                }
            }
            if hearing > 0.0 {
                // Ears work all round, and in the dark.
                let distance = gap.sqrt();
                let carries = hearing * other.loudness(&rules);
                if distance < carries {
                    let close = 1.0 - distance / carries;
                    if kin {
                        alarm = alarm.max(if other.calling() { close } else { 0.0 });
                    } else if close > sound.0 {
                        sound = (close, direction(dx, dy));
                    }
                }
                // Leaves are too soft to send back an echo.
                if c.clicking && !kin && !other.is_plant() && 1.0 - distance / hearing > echo.0 {
                    echo = (1.0 - distance / hearing, direction(dx, dy));
                }
            }
            if sight.is_blind() {
                continue;
            }
            let nearest = if kin {
                &mut family
            } else if other.moving(&rules) {
                &mut moving
            } else {
                &mut still
            };
            if gap >= nearest.gap || other.above() < r.stump || other.stripped(&rules) {
                continue;
            }
            // Working out the direction is the dear part, so first rule out what is too far for its color in any direction.
            let distance = gap.sqrt() / (other.visible(&rules) * self.sight);
            if distance > sight.farthest[other.color()] {
                continue;
            }
            let way = direction(dx, dy);
            if distance <= sight.reach(other.color(), (way - c.facing) as i32) {
                *nearest = Found { gap, direction: way, who: Some(item) };
            }
        }

        let mut danger = (0.0, 0.0);
        if !self.terrain.blooms.is_empty() && (!sight.is_blind() || smell_range > 0.0) {
            let foul;
            (danger, foul) = self.sense_blooms(i);
            scent -= foul;
        }
        if smell_range > 0.0 && v.soak > 0.0 {
            let (broth, to_x, to_y) = self.smell_broth(i);
            (scent, across, along) = (scent + broth, across + to_x, along + to_y);
        }
        let facing = c.facing;
        let smell_side = if sided && (across != 0.0 || along != 0.0) { side(direction(across, along) - facing) } else { 0.0 };
        let smell = scent / (scent.abs() + r.smell_half);
        // Compared with a few ticks ago, for by the tick it is mostly others milling about.
        let smell_change = ((smell - c.last_smell) * 20.0).clamp(-1.0, 1.0);
        let heading = facing.to_radians();
        let ahead = self.tile(c.x + cos(heading) * r.look_ahead, c.y + sin(heading) * r.look_ahead);
        let (depth_ahead, rock_ahead) = (self.terrain.depth[ahead], self.terrain.rock[ahead]);
        let size = moving.who.map_or(0.0, |item| {
            let theirs = self.thing(item).mass();
            (theirs - v.mass) / (theirs + v.mass)
        });
        let hunger = (1.0 - c.energy / (c.form.build_cost * c.design.breed_at)).max(0.0);
        let far = v.vision_range;
        let near = |found: Found, error: f64| match found.who {
            None => (0.0, 0.0),
            Some(_) => ((1.0 - found.gap.sqrt() / far).max(0.0), side(found.direction + error - facing) / 180.0),
        };
        let heard = |heard: (f64, f64)| (heard.0, if heard.0 != 0.0 { side(heard.1 - facing) / 180.0 } else { 0.0 });
        let current = self.feel_current(i);

        // From here on things change, in the order that they do in Python.
        if self.bodies[i].age % (r.twitch_every as i64) < ticks {
            self.bodies[i].last_smell = smell;
        }
        let noise = self.rng.bell();
        let pain = self.bodies[i].pain(ticks, &rules);
        let error = match moving.who {
            Some(Item::Living(target)) if self.bodies[target].dazzles() => self.dazzle(i, target),
            _ => 0.0,
        };
        let kin = self.sense_kin(i);
        let c = &mut self.bodies[i];
        let gaining = c.gaining(ticks, &rules);
        let pairs = [near(still, 0.0), near(moving, error), near(family, 0.0), heard(sound), heard(echo)];
        let [still, moving, family, sound, echo] = pairs;
        #[rustfmt::skip]
        let values = [
            1.0, noise, hunger, pain, yes(touched.is_some()), taste, bitter, still.0, still.1, moving.0, moving.1, size, family.0, family.1,
            danger.0, danger.1, kin[0], kin[1], kin[2], kin[3], kin[4], kin[5], kin[6], smell, smell_change, smell_side / 180.0,
            sound.0, sound.1, alarm, echo.0, echo.1, self.daylight, c.choking, depth, (depth_ahead - depth).max(0.0),
            (depth - depth_ahead).max(0.0), current.0, current.1, rock_ahead, gaining,
        ];
        Senses { values, touching: touched, family: touched_family }
    }

    /// How fast the water flows, and where it comes from, as whiskers feel it.
    fn feel_current(&self, i: usize) -> (f64, f64) {
        let c = &self.bodies[i];
        let (across, down) = self.terrain.current(c.x, c.y, &self.rules);
        if c.vitals().feels_current == 0.0 || across == 0.0 && down == 0.0 {
            return (0.0, 0.0);
        }
        let pace = (hypot(across, down) / self.rules.terrain.current).min(1.0);
        (pace * c.vitals().feels_current, side(direction(-across, -down) - c.facing) / 180.0)
    }

    /// How strongly what lives on broth smells it around, and where from, as (strength, across, down).
    fn smell_broth(&self, i: usize) -> (f64, f64, f64) {
        let c = &self.bodies[i];
        let (v, reach) = (c.vitals(), c.vitals().smell_range / 2.0);
        let keen = (v.smell_leaf + v.smell_flesh) * self.rules.world.broth_smells / 4.0;
        let at = |dx: f64, dy: f64| keen * self.terrain.broth[self.tile(c.x + dx, c.y + dy)];
        let (east, west, south, north) = (at(reach, 0.0), at(-reach, 0.0), at(0.0, reach), at(0.0, -reach));
        (east + west + south + north, east - west, south - north)
    }

    /// The closeness and direction of the nearest poison bloom it can see, and how foul they smell to it.
    fn sense_blooms(&self, i: usize) -> ((f64, f64), f64) {
        let c = &self.bodies[i];
        let (mut near, mut way, mut foul) = (0.0, 0.0, 0.0);
        let (far, smells) = (c.vitals().vision_range * self.sight, c.vitals().smell_range);
        for bloom in &self.terrain.blooms {
            let (dx, dy) = self.gap(c.at(), (bloom.x, bloom.y));
            let distance = hypot(dx, dy);
            let edge = (distance - bloom.radius).max(0.0);
            let side_on = side(direction(dx, dy) - c.facing);
            // So big a thing is seen whatever its color, by any eye that is turned its way.
            if edge < far && 1.0 - edge / far > near && (edge == 0.0 || c.form.sight.sees(side_on as i32)) {
                (near, way) = (1.0 - edge / far, side_on / 180.0);
            }
            if edge < smells {
                // It goes on getting worse toward the middle, so that a nose can tell the way out.
                let deeper = 1.0 + (1.0 - distance / bloom.radius).max(0.0);
                foul += self.rules.world.bloom_stinks * bloom.strength(&self.rules) * (1.0 - edge / smells) * deeper / 2.0;
            }
        }
        ((near, way), foul)
    }

    /// How far it misjudges the direction of a striped creature on the move, in degrees. Stripes only confuse when there are others
    /// beside them, moving too.
    fn dazzle(&mut self, i: usize, target: usize) -> f64 {
        let (r, rules) = (&self.rules.world, &*self.rules);
        let confuses = |item: &Item| {
            let other = self.thing(*item);
            other.dazzles()
                && other.moving(rules)
                && *item != Item::Living(target)
                && *item != Item::Living(i)
                && self.distance(target, other) < r.dazzle_range
        };
        let crowd = self.near(self.bodies[target].at(), r.dazzle_range).filter(confuses).count();
        if crowd == 0 {
            return 0.0;
        }
        let error = r.dazzle_error * (crowd as f64 / r.dazzle_crowd).min(1.0);
        self.rng.bell() * error
    }

    /// Whether anything living on light is within `gap` of here.
    fn crowded(&self, at: (f64, f64), gap: f64) -> bool {
        self.near(at, gap).any(|item| match item {
            Item::Dead(_) => false,
            Item::Living(k) => {
                let other = &self.bodies[k];
                let (dx, dy) = self.gap(at, other.at());
                dx * dx + dy * dy < gap * gap && other.alive() && other.role(&self.rules).lives_on_light()
            }
        })
    }

    /// The one nearby whose body is most like its own, out of those that could afford half a child.
    fn find_mate(&self, i: usize) -> Option<usize> {
        let (r, c) = (&self.rules.world, &self.bodies[i]);
        let price = c.design.traits.birth_size * (1.0 + c.design.traits.child_energy) / 2.0; // near enough, before it is conceived
        let mut near = vec![];
        for item in self.near(c.at(), r.mate_range) {
            let Item::Living(k) = item else { continue };
            let other = &self.bodies[k];
            if k != i && fertile(other) && other.energy > other.form.build_cost * (r.mate_reserve + price) {
                let distance = self.distance(i, other);
                if distance <= r.mate_range {
                    near.push((distance, other.id, k));
                }
            }
        }
        near.sort_by(|a, b| a.partial_cmp(b).expect("distances are numbers"));
        let mut best: Option<(f64, usize)> = None;
        for (_, _, k) in near.into_iter().take(r.suitors as usize) {
            let (mine, theirs) = (&c.design.plan, &self.bodies[k].design.plan);
            let differs: u32 = mine.iter().zip(theirs).map(|(a, b)| a.abs_diff(*b) as u32).sum();
            let parts: u32 = mine.iter().chain(theirs).map(|n| *n as u32).sum();
            let unlike = differs as f64 / parts as f64;
            if best.is_none_or(|(least, _)| unlike < least) {
                best = Some((unlike, k));
            }
        }
        best.map(|(_, k)| k)
    }

    /// Have a child, with a mate if one is near enough and like enough, or else alone.
    fn breed(&mut self, i: usize) -> Option<usize> {
        let rules = self.rules.clone();
        let c = &mut self.bodies[i];
        c.next_breeding = c.age + rules.world.breed_wait as i64;
        let rooted = c.role(&rules).lives_on_light();
        let throw = if rooted { c.design.seed_range } else { rules.creatures.scatter };
        let (angle, mut distance) = (self.rng.between(0.0, TAU), self.rng.between(c.form.radius, throw));
        if c.vitals().light == 0.0 {
            distance = c.form.radius; // only leaves make seeds. Anything else has its young at its side
        }
        let ((from_x, from_y), spacing) = (c.at(), c.design.spacing);
        let (x, y) = self.place(from_x + cos(angle) * distance, from_y + sin(angle) * distance);
        if rooted && (self.crowded((x, y), spacing) || !self.terrain.seed_can_reach(self.tile(from_x, from_y), self.tile(x, y), &rules)) {
            return None;
        }
        let mate = self.find_mate(i).filter(|k| {
            let alike = likeness(&self.bodies[i].design.dna, &self.bodies[*k].design.dna, &rules);
            self.rng.unit() < chance(alike, &rules)
        });
        mate.and_then(|_| self.conceive(i, mate, x, y, throw)).or_else(|| self.conceive(i, None, x, y, throw))
    }

    /// The child of one parent or two, if they can afford it.
    fn conceive(&mut self, i: usize, mate: Option<usize>, x: f64, y: f64, throw: f64) -> Option<usize> {
        let rules = self.rules.clone();
        let r = &rules.world;
        let parents: Vec<usize> = [i].into_iter().chain(mate).collect();
        let parent = &self.bodies[i];
        let (mut dna, mut strain) = (parent.design.dna.clone(), parent.strain);
        if let Some(mate) = mate.map(|k| &self.bodies[k]) {
            dna = mix(&dna, &mate.design.dna, &rules, &mut self.rng);
            strain = (parent.strain + mate.strain) / 2.0;
        }
        let ordeal = parents.iter().map(|p| self.bodies[*p].ordeal).fold(0.0, f64::max);
        let rate = r.mutation_rate * self.settings.mutation * (1.0 + (r.stress_mutates - 1.0) * strain);
        dna = inherit(&dna, rate, ordeal > r.stressed, &rules, &mut self.rng);
        // A leafy child costs more than a bare parent usually has, so the lucky one saves up for it.
        let lucky = self.origins && !self.lit && (parent.first_leaf || self.rng.unit() < r.find_light / self.terrain.area);
        self.bodies[i].first_leaf = lucky;
        if lucky {
            dna.splice(1..1, crate::genome::split(&rules.starters.first_leaf));
        }
        let facing = self.rng.between(0.0, 360.0);
        let mut child = Creature::new(self.new_id(), dna, None, &rules);
        let parent = &self.bodies[i];
        (child.x, child.y, child.facing) = (x, y, facing);
        child.generation = parents.iter().map(|p| self.bodies[*p].generation).max().unwrap_or(0) + 1;
        child.energy = child.form.build_cost * parent.design.traits.child_energy;
        let mut price = child.form.build_cost + child.energy;
        if child.vitals().light > 0.0 && self.depth_at(x, y) == 0.0 {
            // A seed on dry land has only the water its parent could give it, so a line without roots soon dries out.
            child.water *= parent.water / parent.vitals().tank;
        }
        if parent.role(&rules).lives_on_light() {
            price *= 1.0 + r.seed_cost * throw / rules.creatures.scatter;
        }
        // A speck simply divides, which takes no more than two parents would.
        let share = if mate.is_some() { price / 2.0 } else { price * (1.0 + (r.lone_cost - 1.0) * (1.0 - parent.design.tiny)) };
        let spare = if mate.is_some() { r.mate_reserve } else { 0.0 };
        if parents.iter().map(|p| &self.bodies[*p]).any(|p| p.energy <= share + p.form.build_cost * spare) {
            return None; // too big for them to afford
        }
        for p in &parents {
            let c = &mut self.bodies[*p];
            c.energy -= share;
            c.children += 1;
            c.ordeal = c.strain;
            c.next_breeding = c.age + r.breed_wait as i64;
            if c.children == 2 && c.role(&rules) != Role::Scavenger {
                let dna = c.design.dna.clone();
                self.raise(*p, dna);
            }
        }
        self.bodies[i].first_leaf = false;
        // The family tree follows one parent: whichever is of the child's kind, or else the one that bore it.
        child.leafy_line = parents.iter().any(|p| self.bodies[*p].leafy_line);
        let body = name(&child.design);
        let kin = parents.iter().copied().find(|p| body_of(&self.bodies[*p].species) == body).unwrap_or(i);
        child.habit = Some(self.bodies[kin].role(&rules));
        child.species = self.species.classify(&child.design, Some(&self.bodies[kin].species), &rules).into();
        child.parentage = parents.iter().map(|p| self.bodies[*p].id).collect();
        let slot = self.vacancy(child);
        let me = self.link(slot);
        for p in parents {
            if self.bodies[slot].design.can_act && self.bodies[p].design.can_act {
                let link = self.link(p);
                self.bodies[slot].parents.push(link);
                self.bodies[p].young.push(me);
            }
        }
        Some(slot)
    }
}

fn fertile(c: &Creature) -> bool {
    c.alive() && c.grown() && !c.dormant && c.age >= c.next_breeding
}

/// Update a plant's water and return how well it can grow, 0 parched to 1.
///
/// Leaves lose water, roots take it from damp soil, and the stem stores it for dry spells. Under water there is always plenty.
fn drink(c: &mut Creature, depth: f64, moisture: f64, ticks: f64, rules: &Rules) -> f64 {
    let (r, tank) = (&rules.world, c.vitals().tank);
    if depth > 0.0 {
        c.water = tank;
        return 1.0;
    }
    let change = c.vitals().roots * r.drink * moisture - c.vitals().light * r.thirst * c.design.thirst * c.activity;
    c.water = (c.water + change * ticks).max(0.0).min(tank);
    (c.water / tank * 3.0).min(1.0)
}

/// The fertility a plant can get at. In the shallows, roots also reach the silt below, and prey makes up for poor soil.
fn richness(c: &Creature, fertility: f64, depth: f64, rules: &Rules) -> f64 {
    let (r, roots, mut fertility) = (&rules.world, c.vitals().roots, fertility);
    if c.fed != 0.0 {
        fertility += (1.0 - fertility) * c.fed / (c.fed + r.fed_half * c.design.adult_cost);
    }
    if depth == 0.0 || roots == 0.0 || depth >= r.root_reach {
        return fertility;
    }
    fertility + (1.0 - fertility) * roots / (roots + r.root_half) * (1.0 - depth / r.root_reach)
}
