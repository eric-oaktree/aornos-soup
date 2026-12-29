//! The ground: lakes, rocks, soil, currents and weather, on a grid of small tiles.
//!
//! Height, rock, rainfall and currents are fixed when the world is made. Moisture, fertility and broth change, and with tides so does
//! depth. Everything wraps around at the edges, unless the world has walls.
use crate::chance::Chance;
use crate::maths::{cos, exp, hypot, sin, wrap, TAU};
use crate::mersenne::Mersenne;
use crate::rules::Rules;
use crate::settings::Settings;
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// How much water crosses the left, right, top and bottom side of a tile.
type Flow = [f64; 4];

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "[f64; 4]", into = "[f64; 4]")]
pub struct Storm {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    /// Updates until it is over.
    pub left: f64,
}
impl From<Storm> for [f64; 4] {
    fn from(v: Storm) -> Self {
        [v.x, v.y, v.radius, v.left]
    }
}
impl From<[f64; 4]> for Storm {
    fn from([x, y, radius, left]: [f64; 4]) -> Self {
        Storm { x, y, radius, left }
    }
}

/// A drifting patch of poison.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "[f64; 7]", into = "[f64; 7]")]
pub struct Bloom {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub across: f64,
    pub down: f64,
    pub age: f64,
    pub lasts: f64,
}
impl From<Bloom> for [f64; 7] {
    fn from(v: Bloom) -> Self {
        [v.x, v.y, v.radius, v.across, v.down, v.age, v.lasts]
    }
}
impl From<[f64; 7]> for Bloom {
    fn from([x, y, radius, across, down, age, lasts]: [f64; 7]) -> Self {
        Bloom { x, y, radius, across, down, age, lasts }
    }
}
impl Bloom {
    /// How poisonous it is by now, 0 to 1.
    pub fn strength(&self, rules: &Rules) -> f64 {
        let fades = rules.terrain.bloom_fades;
        1f64.min(self.age / fades).min((self.lasts - self.age) / fades)
    }
}

/// Something that wanders over the sea floor or through the water: a vent that broth wells up from, or a swarm of krill, which is what
/// broth away from the vents gathers into.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(from = "[f64; 3]", into = "[f64; 3]")]
pub struct Drifter {
    pub x: f64,
    pub y: f64,
    /// The way it goes, in radians.
    pub way: f64,
}
impl From<Drifter> for [f64; 3] {
    fn from(v: Drifter) -> Self {
        [v.x, v.y, v.way]
    }
}
impl From<[f64; 3]> for Drifter {
    fn from([x, y, way]: [f64; 3]) -> Self {
        Drifter { x, y, way }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Terrain {
    #[serde(rename = "wide")]
    pub width: f64,
    #[serde(rename = "high")]
    pub height: f64,
    pub wraps: bool,
    pub columns: usize,
    pub rows: usize,
    /// Compared with a medium world.
    pub area: f64,
    pub water: f64,
    pub tide: f64,
    /// The height that the water comes up to now.
    pub sea: f64,
    pub updates: f64,
    /// Flat, damp, fertile land, for tests.
    pub plain: bool,
    pub storms: Vec<Storm>,
    pub most_blooms: f64,
    pub blooms: Vec<Bloom>,
    /// Poison that never moves nor fades.
    pub pools: Vec<Bloom>,
    pub swarms: Vec<Drifter>,
    pub vents: Vec<Drifter>,
    /// How high the ground is.
    #[serde(rename = "height")]
    pub ground: Vec<f64>,
    pub depth: Vec<f64>,
    /// 1 where the ground is rock, and 0 elsewhere.
    pub rock: Vec<f64>,
    pub fertility: Vec<f64>,
    /// The fertility that each place returns to if left alone.
    pub natural: Vec<f64>,
    pub rainfall: Vec<f64>,
    pub moisture: Vec<f64>,
    pub seep: Vec<f64>,
    /// Food dissolved in the water.
    pub broth: Vec<f64>,
    /// Where it wells up.
    pub wells: Vec<usize>,
    pub currents: Vec<Option<Flow>>,
    /// The share of what is dissolved in each tile that goes to the ones beside it per update.
    pub streams: Vec<(usize, usize, f64)>,
    /// Each water tile with the water tiles beside it.
    pub waters: Vec<(usize, Vec<usize>)>,
}

/// Replace values by their rank, 0 to 1, so that shares of the map come out exact.
fn ranked(values: &[f64]) -> Vec<f64> {
    let mut order: Vec<usize> = (0..values.len()).collect();
    order.sort_by(|a, b| values[*a].total_cmp(&values[*b]));
    let mut ranks = vec![0.0; values.len()];
    for (rank, index) in order.into_iter().enumerate() {
        ranks[index] = rank as f64 / (values.len() - 1) as f64;
    }
    ranks
}

/// How fast water goes through a tile.
fn speed(flow: &Flow) -> f64 {
    hypot(flow[0] + flow[1], flow[2] + flow[3]) / 2.0
}

/// Rounded to four digits.
fn round4(v: f64) -> f64 {
    format!("{v:.4}").parse().expect("it was just written")
}

/// A value from 0 to 1 as text. Maps are seeded with this, so another way of writing it would change every map.
fn repr(v: f64) -> String {
    if v == 0.0 || v >= 1e-4 {
        return format!("{v:?}");
    }
    let short = format!("{v:e}");
    let (digits, power) = short.split_once("e-").expect("it is small");
    format!("{digits}e-{power:0>2}")
}

/// Keeps a share between 0 and 1.
fn share(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

impl Terrain {
    pub fn new(settings: &Settings, plain: bool, rules: &Rules, rng: &mut Mersenne) -> Self {
        let r = &rules.terrain;
        let origins = settings.start != crate::settings::Start::Classic;
        let (water, tide, vents, blooms) =
            if origins { (settings.water, settings.tide, settings.vents, settings.blooms) } else { (r.water_share, 0.0, 0.0, 0.0) };
        let (width, height) = (settings.width, settings.height);
        let (columns, rows) = ((width / r.tile).floor() as usize, (height / r.tile).floor() as usize);
        let tiles = columns * rows;
        let area = width * height / (r.width * r.height);
        let mut t = Terrain {
            width,
            height,
            wraps: settings.wrap,
            columns,
            rows,
            area,
            water,
            tide: if plain { 0.0 } else { tide },
            sea: water,
            plain,
            most_blooms: if plain { 0.0 } else { (blooms * area).round_ties_even() },
            broth: vec![0.0; tiles],
            currents: vec![None; tiles],
            ..Terrain::default()
        };
        if plain {
            (t.depth, t.rock) = (vec![0.0; tiles], vec![0.0; tiles]);
            (t.fertility, t.natural, t.rainfall) = (vec![1.0; tiles], vec![1.0; tiles], vec![0.5; tiles]);
            (t.moisture, t.seep) = (vec![1.0; tiles], vec![1.0; tiles]);
            return t;
        }
        t.ground = t.smooth_field(12, 4.0, rules, rng);
        t.flood();
        t.set_currents(rules, rng);
        let rough = t.smooth_field(14, 5.0, rules, rng);
        let rocky = |(rough, h): (&f64, &f64)| (*rough > 1.0 - r.rock_share && *h >= water + tide) as u8 as f64;
        t.rock = rough.iter().zip(&t.ground).map(rocky).collect();
        let soil = t.smooth_field(8, 2.0, rules, rng);
        t.fertility = soil.iter().zip(&t.rock).map(|(f, rock)| if *rock > 0.0 { f * 0.15 } else { *f }).collect();
        // These dice are its own, so that the land is laid out as it would be without what follows.
        let start: Vec<String> = t.ground.iter().take(9).map(|h| repr(*h)).collect();
        let mut dice = Mersenne::from_text(&format!("[{}]", start.join(", ")));
        t.grow_thickets(rules, &mut dice);
        t.natural = t.fertility.clone();
        t.rainfall = t.smooth_field(6, 2.0, rules, rng);
        for i in (0..tiles).filter(|i| t.depth[*i] > 0.0) {
            let near: Vec<usize> = t.beside(i).into_iter().filter(|n| t.depth[*n] > 0.0).collect();
            if !near.is_empty() {
                t.waters.push((i, near));
            }
        }
        // Ground just above a lake stays damp without rain.
        let damp = |(d, h): (&f64, &f64)| if *d > 0.0 { 1.0 } else { (0.6 - (h - water) * 6.0).max(0.0) };
        t.seep = t.depth.iter().zip(&t.ground).map(damp).collect();
        t.moisture = t.seep.iter().zip(&t.rainfall).map(|(s, rain)| s.max(rain * 0.7)).collect();

        // Vents are in calm water, or the current would sweep the first cells off before they could learn to swim.
        let deep: Vec<usize> = (0..tiles).filter(|i| t.depth[*i] > 0.7).collect();
        let calm = |i: &usize| t.currents[*i].map_or(0.0, |f| speed(&f)) < r.calm * r.current;
        let quiet: Vec<usize> = deep.iter().copied().filter(calm).collect();
        let deep = if quiet.is_empty() { deep } else { quiet };
        let count = if vents > 0.0 { (vents * area).round_ties_even().max(1.0) as usize } else { 0 };
        for at in rng.sample(deep.len(), count.min(deep.len())) {
            let (x, y) = t.middle(deep[at], rules);
            t.vents.push(Drifter { x, y, way: 0.0 });
        }
        t.well_up(rules);
        t.wells.iter().for_each(|i| t.broth[*i] = r.most_broth); // it has been welling up since long before there was life
        if blooms > 0.0 {
            t.set_pools(rules, &mut dice);
        }
        if vents > 0.0 {
            let sea: Vec<usize> = (0..tiles).filter(|i| t.depth[*i] > 0.3).collect();
            let count = (r.swarms * area).round_ties_even() as usize;
            for at in dice.sample(sea.len(), count.min(sea.len())) {
                let (x, y) = t.middle(sea[at], rules);
                t.swarms.push(Drifter { x, y, way: dice.between(0.0, TAU) });
            }
        }
        t.vents.iter_mut().for_each(|vent| vent.way = dice.between(0.0, TAU));
        t
    }

    fn middle(&self, tile: usize, rules: &Rules) -> (f64, f64) {
        let size = rules.terrain.tile;
        (((tile % self.columns) as f64 + 0.5) * size, ((tile / self.columns) as f64 + 0.5) * size)
    }

    /// Gather the same goodness into patches, with poor ground between.
    fn grow_thickets(&mut self, rules: &Rules, dice: &mut Mersenne) {
        let r = &rules.terrain;
        let rough = self.smooth_field(16, 6.0, rules, dice);
        let total: f64 = self.fertility.iter().sum();
        for (f, rough) in self.fertility.iter_mut().zip(rough) {
            *f *= if rough > 1.0 - r.thicket { 1.0 } else { r.bare };
        }
        for _ in 0..20 {
            // As no place can be better than 1, what is over goes to the others.
            let sum: f64 = self.fertility.iter().sum();
            let more = total / if sum > 0.0 { sum } else { 1.0 };
            self.fertility.iter_mut().for_each(|f| *f = (*f * more).min(1.0));
        }
    }

    fn set_pools(&mut self, rules: &Rules, dice: &mut Mersenne) {
        let r = &rules.terrain;
        for _ in 0..(r.pools * self.area).round_ties_even() as usize {
            for _ in 0..60 {
                let (x, y) = (dice.between(0.0, self.width), dice.between(0.0, self.height));
                let radius = dice.between(r.pool_sizes[0], r.pool_sizes[1]);
                if !self.tiles_near(x, y, radius + r.pools_clear, rules).iter().any(|tile| self.wells.contains(tile)) {
                    self.pools.push(Bloom { x, y, radius, across: 0.0, down: 0.0, age: r.bloom_fades, lasts: 1e12 });
                    break;
                }
            }
        }
    }

    /// Work out which tiles broth wells up in, from where the vents are.
    fn well_up(&mut self, rules: &Rules) {
        let near = |vent: &Drifter| self.tiles_near(vent.x, vent.y, rules.terrain.vent_reach, rules);
        self.wells = self.vents.iter().flat_map(near).filter(|i| self.depth[*i] > 0.0).collect();
    }

    /// Where something gets to by going this far, if that is within the world and in water deeper than this.
    fn afloat(&self, it: &Drifter, step: (f64, f64), depth: f64, rules: &Rules) -> Option<(f64, f64)> {
        let (mut x, mut y) = (it.x + step.0, it.y + step.1);
        if self.wraps {
            (x, y) = (wrap(x, self.width), wrap(y, self.height));
        }
        let inside = self.wraps || (0.0..self.width).contains(&x) && (0.0..self.height).contains(&y);
        (inside && self.depth[self.tile(x, y, rules)] > depth).then_some((x, y))
    }

    /// Move the vents along, slowly enough for what lives on them to follow in a few generations, but not for anything to stay put.
    fn creep(&mut self, rules: &Rules, rng: &mut Mersenne) {
        let r = &rules.terrain;
        let step = r.vent_speed * r.weather_every;
        for i in 0..self.vents.len() {
            let mut vent = self.vents[i];
            vent.way += r.vent_turns * rng.bell();
            match self.afloat(&vent, (cos(vent.way) * step, sin(vent.way) * step), 0.3, rules) {
                Some((x, y)) if !self.by_pool(&vent, x, y, rules) => (vent.x, vent.y) = (x, y),
                _ => vent.way += PI * rng.between(0.6, 1.4),
            }
            self.vents[i] = vent;
        }
        self.well_up(rules);
    }

    /// Whether going to a place would bring a vent closer to a poison pool that it is already next to.
    fn by_pool(&self, vent: &Drifter, x: f64, y: f64, rules: &Rules) -> bool {
        let apart = |pool: &Bloom, x: f64, y: f64| {
            let (across, down) = ((pool.x - x).abs(), (pool.y - y).abs());
            if self.wraps {
                hypot(across.min(self.width - across), down.min(self.height - down))
            } else {
                hypot(across, down)
            }
        };
        self.pools.iter().any(|pool| {
            let far = apart(pool, x, y);
            far < pool.radius + rules.terrain.pools_clear && far < apart(pool, vent.x, vent.y)
        })
    }

    /// Move the swarms along, and gather what drifts elsewhere into them. There is no more broth for it, only in fewer places.
    fn swarm(&mut self, rules: &Rules, rng: &mut Mersenne) {
        let r = &rules.terrain;
        let mut taken = vec![false; self.broth.len()];
        let mut homes: Vec<(usize, f64)> = vec![];
        for i in 0..self.swarms.len() {
            let mut swarm = self.swarms[i];
            swarm.way += r.swarm_turns * rng.bell();
            let step = (cos(swarm.way) * r.swarm_speed * r.weather_every, sin(swarm.way) * r.swarm_speed * r.weather_every);
            match self.afloat(&swarm, step, 0.15, rules) {
                Some((x, y)) => (swarm.x, swarm.y) = (x, y),
                None => swarm.way += PI * rng.between(0.6, 1.4), // back from the shore
            }
            self.swarms[i] = swarm;
            for tile in self.tiles_near(swarm.x, swarm.y, r.swarm_reach, rules) {
                if self.depth[tile] > 0.0 && !taken[tile] {
                    taken[tile] = true;
                    homes.push((tile, r.most_broth - self.broth[tile]));
                }
            }
        }
        let room: f64 = homes.iter().map(|(_, space)| space).sum();
        self.wells.iter().for_each(|tile| taken[*tile] = true);
        let loose: Vec<usize> = self.waters.iter().map(|(i, _)| *i).filter(|i| !taken[*i]).collect();
        let total: f64 = loose.iter().map(|i| self.broth[*i]).sum();
        let gathered = room.min(r.swarm_gathers * total);
        if gathered <= 0.0 {
            return;
        }
        let kept = 1.0 - gathered / total;
        loose.iter().for_each(|i| self.broth[*i] *= kept);
        homes.iter().for_each(|(i, space)| self.broth[*i] += gathered * space / room);
    }

    /// A random rolling landscape of whole waves only, so that the edges join up. Bigger maps get more hills, not bigger ones.
    fn smooth_field(&self, waves: usize, finest: f64, rules: &Rules, rng: &mut Mersenne) -> Vec<f64> {
        let r = &rules.terrain;
        let (columns, rows) = (self.columns as f64, self.rows as f64);
        let (wide, high) = (columns * r.tile / r.width, rows * r.tile / r.height);
        let most = |size: f64| (finest * size).round_ties_even().max(1.0) as i64;
        let (most_x, most_y) = (most(wide), most(high));
        let mut parts = vec![];
        for _ in 0..waves {
            let (mut kx, mut ky) = (0.0, 0.0);
            while kx == 0.0 && ky == 0.0 {
                kx = (rng.below(2 * most_x as usize + 1) as i64 - most_x) as f64;
                ky = (rng.below(2 * most_y as usize + 1) as i64 - most_y) as f64;
            }
            parts.push((kx, ky, rng.between(0.0, TAU), 1.0 / hypot(kx / wide, ky / high)));
        }
        let mut field = Vec::with_capacity(self.columns * self.rows);
        for row in 0..self.rows {
            for column in 0..self.columns {
                let wave = |(kx, ky, phase, size): &(f64, f64, f64, f64)| {
                    size * cos(TAU * (kx * column as f64 / columns + ky * row as f64 / rows) + phase)
                };
                field.push(parts.iter().map(wave).sum());
            }
        }
        ranked(&field)
    }

    /// Work out how fast water flows across each side of each tile, for good. What flows into a tile flows out of it again, so nothing
    /// that drifts piles up. No current reaches where the tide lays the ground bare.
    fn set_currents(&mut self, rules: &Rules, rng: &mut Mersenne) {
        let r = &rules.terrain;
        let (columns, rows) = (self.columns, self.rows);
        let open_sea: Vec<bool> = self.ground.iter().map(|h| *h < self.water - self.tide).collect();
        let main = if self.wraps { self.main_current(&open_sea, rules, rng) } else { None };
        let whirl = self.smooth_field(10, 4.0, rules, rng);
        // The height of an unseen hill at the top left corner of a tile. Water circles such hills.
        let corner = |column: usize, row: usize| {
            if !self.wraps && (column == 0 || column == columns || row == 0 || row == rows) {
                return 0.0;
            }
            let at = |across: usize, down: usize| (row + rows - down) % rows * columns + (column + columns - across) % columns;
            let around = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
            if !around.iter().all(|i| open_sea[*i]) {
                return 0.0;
            }
            let mut hill = around.iter().map(|i| (whirl[*i] - 1.0 + r.eddies).max(0.0) / r.eddies).sum::<f64>() / 4.0;
            if main.is_none() {
                // With walls, or land in the way, the main current goes round the edge of the sea instead.
                hill += around.iter().map(|i| (4.0 * (1.0 - self.ground[*i] / self.water)).min(1.0)).sum::<f64>() / 4.0;
            }
            hill
        };
        let mut flows: Vec<Flow> = vec![];
        for row in 0..rows {
            for column in 0..columns {
                let [a, b, c, d] = [corner(column, row), corner(column + 1, row), corner(column, row + 1), corner(column + 1, row + 1)];
                flows.push([c - a, d - b, a - b, c - d]);
            }
        }
        if let Some(main) = main {
            // Eddies are to be about as fast as the main current.
            let fastest = flows.iter().map(speed).fold(0.0, f64::max);
            let fastest = if fastest > 0.0 { fastest } else { 1.0 };
            for (eddy, ours) in flows.iter_mut().zip(main) {
                *eddy = std::array::from_fn(|k| ours[k] + eddy[k] / fastest);
            }
        }
        let mut speeds: Vec<f64> = flows.iter().zip(&open_sea).filter(|(_, wet)| **wet).map(|(f, _)| speed(f)).collect();
        speeds.sort_by(f64::total_cmp);
        let full = speeds.get((speeds.len() as f64 * (1.0 - r.stream)) as usize).copied().unwrap_or(0.0);
        self.currents = (flows.iter())
            .map(|flow| {
                // Where it would go faster than that, it goes the same way at that pace.
                let pace = if full > 0.0 { r.current / full.max(speed(flow)) } else { 0.0 };
                (pace > 0.0 && flow.iter().any(|side| *side != 0.0)).then(|| flow.map(|side| round4(side * pace)))
            })
            .collect();
        for (i, flow) in self.currents.iter().enumerate() {
            let Some([left, right, top, bottom]) = *flow else { continue };
            let (row, column) = (i / columns, i % columns);
            let sides = [(right, 1, 0), (-left, columns - 1, 0), (bottom, 0, 1), (-top, 0, rows - 1)];
            for (out, across, down) in sides {
                let to = (row + down) % rows * columns + (column + across) % columns;
                if out > 0.0 && self.currents[to].is_some() {
                    self.streams.push((i, to, out * r.weather_every / r.tile));
                }
            }
        }
    }

    /// A current right round the world, or None if land is in the way. It is worked out as for water that seeps through a bed, easily
    /// here and hardly there, to somewhere always lower.
    fn main_current(&self, open_sea: &[bool], rules: &Rules, rng: &mut Mersenne) -> Option<Vec<Flow>> {
        let r = &rules.terrain;
        let (columns, rows) = (self.columns, self.rows);
        let field = self.smooth_field(8, 3.0, rules, rng);
        let bed: Vec<f64> = field.iter().zip(open_sea).map(|(v, wet)| if *wet { exp(r.channel * v) } else { 0.0 }).collect();
        // Each side between two tiles of open sea: how easily water crosses it, and how much lower it is beyond the map's edge.
        let (fall_x, fall_y) = (1.0, rng.between(-0.5, 0.5));
        let mut sides = vec![];
        for i in 0..columns * rows {
            let (row, column) = (i / columns, i % columns);
            let side = |(other, over_x, over_y): (usize, f64, f64)| {
                let ease = if bed[i] > 0.0 && bed[other] > 0.0 { 2.0 * bed[i] * bed[other] / (bed[i] + bed[other]) } else { 0.0 };
                (other, ease, fall_x * over_x + fall_y * over_y)
            };
            let edge = |yes: bool, over: f64| if yes { over } else { 0.0 };
            let mine = [
                (row * columns + (column + columns - 1) % columns, edge(column == 0, -1.0), 0.0),
                (row * columns + (column + 1) % columns, edge(column + 1 == columns, 1.0), 0.0),
                ((row + rows - 1) % rows * columns + column, 0.0, edge(row == 0, -1.0)),
                ((row + 1) % rows * columns + column, 0.0, edge(row + 1 == rows, 1.0)),
            ]
            .map(side);
            sides.push((mine, mine.iter().map(|s| s.1).sum::<f64>()));
        }
        let mut level = vec![0.0; columns * rows];
        let order: Vec<usize> = (0..sides.len()).filter(|i| sides[*i].1 > 0.0).collect();
        for _ in 0..r.settling as usize {
            let mut most = 0.0f64;
            for i in &order {
                let (mine, total) = &sides[*i];
                let [a, b, c, d] = mine.map(|(other, ease, fall)| ease * (level[other] - fall));
                let change = (a + b + c + d) / total - level[*i];
                level[*i] += 1.9 * change;
                most = most.max(change.abs());
            }
            if most < 1e-7 {
                break;
            }
        }
        let flow = |i: usize| {
            let [left, right, top, bottom] = sides[i].0.map(|(other, ease, fall)| ease * (level[i] - level[other] + fall));
            [-left, right, -top, bottom]
        };
        let flows: Vec<Flow> = (0..sides.len()).map(flow).collect();
        let fastest = flows.iter().map(speed).fold(0.0, f64::max);
        (fastest > 1e-3).then(|| flows.iter().map(|f| f.map(|side| side / fastest)).collect())
    }

    /// How far the water at a place moves things per tick, across and down.
    pub fn current(&self, x: f64, y: f64, rules: &Rules) -> (f64, f64) {
        let size = rules.terrain.tile;
        match self.currents[self.tile(x, y, rules)] {
            None => (0.0, 0.0),
            Some([left, right, top, bottom]) => (left + (right - left) * (x % size) / size, top + (bottom - top) * (y % size) / size),
        }
    }

    /// The tile at a place. Beyond a wall, that is the nearest one inside it.
    pub fn tile(&self, x: f64, y: f64, rules: &Rules) -> usize {
        let size = rules.terrain.tile;
        let place = |at: f64, count: usize| {
            let at = (at / size).floor() as i64;
            let last = count as i64;
            (if self.wraps { at.rem_euclid(last) } else { at.clamp(0, last - 1) }) as usize
        };
        place(y, self.rows) * self.columns + place(x, self.columns)
    }

    /// Whether a seed can get from one tile to another and sprout: over land or over water, but not from one to the other, except on the
    /// shore, which belongs to both.
    pub fn seed_can_reach(&self, start: usize, end: usize, rules: &Rules) -> bool {
        self.plain
            || (self.depth[start] > 0.0) == (self.depth[end] > 0.0)
            || (self.ground[end] - self.water).abs() <= self.tide.max(rules.terrain.shore)
    }

    fn beside(&self, index: usize) -> Vec<usize> {
        let (row, column) = ((index / self.columns) as i64, (index % self.columns) as i64);
        let (rows, columns) = (self.rows as i64, self.columns as i64);
        [(row, column + 1), (row, column - 1), (row + 1, column), (row - 1, column)]
            .into_iter()
            .filter(|(row, column)| self.wraps || (0..rows).contains(row) && (0..columns).contains(column))
            .map(|(row, column)| (row.rem_euclid(rows) * columns + column.rem_euclid(columns)) as usize)
            .collect()
    }

    /// Work out how deep the water is. Shores are shallow: it deepens gradually from the edge.
    fn flood(&mut self) {
        let depth = |h: &f64| if *h < self.sea { (1.6 * (self.sea - h) / self.water).min(1.0) } else { 0.0 };
        self.depth = self.ground.iter().map(depth).collect();
    }

    /// Add fertility to a tile, or take it away.
    pub fn enrich(&mut self, tile: usize, amount: f64) {
        self.fertility[tile] = share(self.fertility[tile] + amount);
    }

    /// Dissolve some food in the water, if there is water here.
    pub fn stir(&mut self, tile: usize, energy: f64, rules: &Rules) {
        if self.depth[tile] > 0.0 {
            self.broth[tile] = (self.broth[tile] + energy).min(rules.terrain.most_broth);
        }
    }

    /// Spread what is dissolved in the water, and send it along with the current, from `old` into `new`.
    fn spread(&self, old: &[f64], new: &mut [f64], rules: &Rules) {
        for (tile, near) in &self.waters {
            // Trading a quarter share across each edge keeps the total the same.
            new[*tile] += rules.terrain.mixing / 4.0 * near.iter().map(|n| old[*n] - old[*tile]).sum::<f64>();
        }
        for (tile, to, share) in &self.streams {
            let gone = old[*tile] * share;
            new[*tile] -= gone;
            new[*to] += gone;
        }
    }

    /// Move storms along, wet the ground under them, dry it elsewhere, and renew fertility.
    pub fn weather(&mut self, rules: &Rules, rng: &mut Mersenne) {
        if self.plain {
            return;
        }
        let r = &rules.terrain;
        let mut soil: Vec<f64> = self.fertility.iter().zip(&self.natural).map(|(f, usual)| f + (usual - f) * r.renewal).collect();
        self.spread(&self.fertility, &mut soil, rules);
        self.fertility = soil.into_iter().map(share).collect();
        if !self.vents.is_empty() && r.vent_speed > 0.0 && self.updates * r.weather_every >= r.vents_wait {
            self.creep(rules, rng);
        }
        if !self.wells.is_empty() {
            let mut broth: Vec<f64> = self.broth.iter().map(|b| b * r.broth_lasts).collect();
            self.spread(&self.broth, &mut broth, rules);
            self.wells.iter().for_each(|i| broth[*i] += r.vent_yield);
            self.broth = broth.into_iter().map(|b| b.clamp(0.0, r.most_broth)).collect();
            if !self.swarms.is_empty() {
                self.swarm(rules, rng);
            }
        }
        self.move_blooms(rules, rng);
        self.updates += 1.0;
        if self.tide > 0.0 {
            self.sea = self.water + self.tide * sin(TAU * self.updates * r.weather_every / r.tide_every);
            self.flood();
        }
        for (i, wet) in self.moisture.iter_mut().enumerate() {
            // Ground the tide has left starts out soaked.
            let dries = if self.rock[i] > 0.0 { r.drying - 0.05 } else { r.drying };
            *wet = if self.depth[i] > 0.0 { 1.0 } else { self.seep[i].max(*wet * dries) };
        }
        let mut chance = r.storm_chance * self.area;
        while chance > 0.0 {
            if rng.unit() < chance {
                let (x, y) = (rng.between(0.0, self.width), rng.between(0.0, self.height));
                if rng.unit() < self.rainfall[self.tile(x, y, rules)] {
                    let radius = rng.between(70.0, 170.0);
                    self.storms.push(Storm { x, y, radius, left: 6.0 + rng.below(9) as f64 });
                }
            }
            chance -= 1.0;
        }
        for i in 0..self.storms.len() {
            let s = self.storms[i];
            for tile in self.tiles_near(s.x, s.y, s.radius, rules) {
                self.moisture[tile] = (self.moisture[tile] + r.storm_wets).min(1.0);
            }
            self.storms[i].x = if self.wraps { wrap(s.x + 6.0, self.width) } else { s.x + 6.0 };
            self.storms[i].left -= 1.0;
        }
        self.storms.retain(|s| s.left > 0.0);
    }

    /// Move the poison blooms along, and start new ones as the old ones fade.
    fn move_blooms(&mut self, rules: &Rules, rng: &mut Mersenne) {
        let r = &rules.terrain;
        for b in &mut self.blooms {
            (b.x, b.y) = (b.x + b.across * r.weather_every, b.y + b.down * r.weather_every);
            if self.wraps {
                (b.x, b.y) = (wrap(b.x, self.width), wrap(b.y, self.height));
            }
            b.age += r.weather_every;
        }
        self.blooms.retain(|b| b.age < b.lasts);
        // One at a time, so that they come and go by turns.
        if (self.blooms.len() as f64) < self.most_blooms && rng.unit() < 0.1 {
            let (way, speed) = (rng.between(0.0, TAU), rng.between(0.0, r.bloom_speed));
            let (x, y) = (rng.between(0.0, self.width), rng.between(0.0, self.height));
            let radius = rng.between(r.bloom_sizes[0], r.bloom_sizes[1]);
            let (across, down) = (cos(way) * speed, sin(way) * speed);
            self.blooms.push(Bloom { x, y, radius, across, down, age: 0.0, lasts: rng.between(r.bloom_lasts[0], r.bloom_lasts[1]) });
        }
    }

    fn tiles_near(&self, x: f64, y: f64, radius: f64, rules: &Rules) -> Vec<usize> {
        let size = rules.terrain.tile;
        let reach = (radius / size).floor() as i64 + 1;
        let mut found = vec![];
        for row in -reach..=reach {
            for column in -reach..=reach {
                if hypot(row as f64, column as f64) * size <= radius {
                    let (x, y) = (x + column as f64 * size, y + row as f64 * size);
                    if self.wraps || (0.0..self.width).contains(&x) && (0.0..self.height).contains(&y) {
                        found.push(self.tile(x, y, rules));
                    }
                }
            }
        }
        found
    }

    /// How light it is, 0 to 1. Days start at noon, and are as long as nights.
    pub fn daylight(tick: f64, nights: f64, rules: &Rules) -> f64 {
        1.0 - nights * (1.0 - cos(TAU * tick / rules.terrain.day_every)) / 2.0
    }

    /// How much light there is through the year, compared with its average. It starts in spring.
    pub fn season(tick: f64, strength: f64, rules: &Rules) -> f64 {
        1.0 + strength * sin(TAU * tick / rules.terrain.year_every)
    }
}
