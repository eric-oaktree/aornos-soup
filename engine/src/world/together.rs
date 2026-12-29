//! The tick of 0.2.0, in which everyone acts at once.
//!
//! Each creature looks at `Seen`, how everyone was when the tick began, and changes only itself. What it does to anything else it hands in as a
//! `Deed`. Once all have moved, `settle` works out what each deed comes to from how things are then, and shares out whatever several of
//! them want. So the order in which creatures get their turn doesn't matter, and they can have it on any thread.
use super::*;
use crate::living::Source;
use std::time::Instant;

/// What others can tell about a creature from the outside, as it was when the tick began.
#[derive(Clone, Debug, Default)]
pub(super) struct Seen {
    id: u64,
    alive: bool,
    x: f64,
    y: f64,
    radius: f64,
    hue: f64,
    color: usize,
    is_plant: bool,
    mass: f64,
    green: f64,
    woody: f64,
    above: f64,
    bitter: f64,
    digests_flesh: f64,
    moving: bool,
    fruiting: bool,
    dazzles: bool,
    calling: bool,
    clicking: bool,
    pace: f64,
    visible: f64,
    stripped: bool,
    tiny: f64,
    leaves: (f64, f64),
    /// Its smell up close as (leafy, fleshy), how much of that foulness takes away, and the smell of its fruit.
    scent: (f64, f64),
    foul: f64,
    fruit_scent: f64,
    masked: f64,
    protection: f64,
    /// Its energy, as a share of what its body cost.
    fat: f64,
    /// The ids of its parents, or 0.
    parentage: [u64; 2],
    bitten_by: Option<Link>,
    /// How long ago that was.
    since_bitten: i64,
}

impl Seen {
    fn new(c: &Creature, rules: &Rules) -> Self {
        let (r, v) = (&rules.creatures, c.vitals());
        let smell = v.mass * (1.0 - v.masked) * (1.0 + r.scent_lure * v.lure + r.scent_stink * v.stink);
        let scent = if c.form.is_plant {
            (smell * if c.lost != 0.0 && v.leafage > 0.0 { c.foliage(rules) } else { 1.0 }, 0.0)
        } else {
            let smell = smell * (1.0 + r.scent_blood * c.lost.min(1.0));
            (smell * v.lure, smell * (1.0 - v.lure))
        };
        Seen {
            id: c.id,
            alive: c.alive(),
            x: c.x,
            y: c.y,
            radius: c.form.radius,
            hue: c.design.hue,
            color: c.design.color,
            is_plant: c.form.is_plant,
            mass: v.mass,
            green: v.green,
            woody: v.woody,
            above: c.above(),
            bitter: v.bitter,
            digests_flesh: v.digest_flesh,
            moving: c.moving(rules),
            fruiting: c.fruiting(rules),
            dazzles: c.dazzles(),
            calling: c.calling,
            clicking: c.clicking,
            pace: c.pace,
            visible: c.visible(rules),
            stripped: c.stripped(rules),
            tiny: c.design.tiny,
            leaves: c.leaves(),
            scent,
            foul: r.foul * v.stink,
            fruit_scent: if c.form.is_plant { r.fruit_scent * c.ripe } else { 0.0 },
            masked: v.masked,
            protection: c.protection(rules),
            fat: c.energy / c.form.build_cost,
            parentage: std::array::from_fn(|i| c.parentage.get(i).copied().unwrap_or(0)),
            bitten_by: c.bitten_by,
            since_bitten: c.age - c.bitten_at,
        }
    }

    /// Whether they are parent and child, or share a parent.
    fn close_kin(&self, c: &Creature) -> bool {
        self.parentage.contains(&c.id) || c.parentage.iter().any(|p| *p == self.id || self.parentage.contains(p))
    }
}

impl Thing for Seen {
    fn at(&self) -> (f64, f64) {
        (self.x, self.y)
    }
    fn radius(&self) -> f64 {
        self.radius
    }
    fn hue(&self) -> f64 {
        self.hue
    }
    fn color(&self) -> usize {
        self.color
    }
    fn is_plant(&self) -> bool {
        self.is_plant
    }
    fn is_dead(&self) -> bool {
        false
    }
    fn alive(&self) -> bool {
        self.alive
    }
    fn mass(&self) -> f64 {
        self.mass
    }
    fn green(&self) -> f64 {
        self.green
    }
    fn woody(&self) -> f64 {
        self.woody
    }
    fn above(&self) -> f64 {
        self.above
    }
    fn bitter(&self) -> f64 {
        self.bitter
    }
    fn digests_flesh(&self) -> f64 {
        self.digests_flesh
    }
    fn moving(&self, _: &Rules) -> bool {
        self.moving
    }
    fn fruiting(&self, _: &Rules) -> bool {
        self.fruiting
    }
    fn dazzles(&self) -> bool {
        self.dazzles
    }
    fn calling(&self) -> bool {
        self.calling
    }
    fn visible(&self, _: &Rules) -> f64 {
        self.visible
    }
    fn loudness(&self, rules: &Rules) -> f64 {
        crate::living::loudness(self.pace, self.mass, self.calling, self.clicking, rules)
    }
    fn stripped(&self, _: &Rules) -> bool {
        self.stripped
    }
    fn tiny(&self) -> f64 {
        self.tiny
    }
    fn leaves(&self) -> (f64, f64) {
        self.leaves
    }
    fn scent(&self, near: f64, _: &Rules) -> (f64, f64) {
        let carries = near * (1.0 - self.foul * near);
        (self.scent.0 * carries + self.fruit_scent * near, self.scent.1 * carries)
    }
}

/// Something that a creature does to anything but itself, to be settled once everyone has moved.
#[derive(Clone, Debug)]
struct Deed {
    /// The place of whoever does it.
    who: usize,
    what: What,
}

#[derive(Clone, Debug)]
enum What {
    /// Take in this share of the broth on a tile.
    Soak {
        tile: usize,
        share: f64,
    },
    /// Bite something, or pick its fruit, this hard if all its jaws are on it.
    Bite {
        target: Item,
        strength: f64,
    },
    Sting {
        target: Item,
    },
    /// Take up as much energy as this from remains, with threads.
    Decompose {
        target: usize,
        most: f64,
    },
    /// Hit out at an attacker.
    Strike {
        target: usize,
        ticks: i64,
    },
    Feed {
        child: usize,
        ticks: i64,
    },
    /// Grow too old to know its parents.
    Leave {
        parents: Vec<Link>,
    },
}

/// What a deed asks of its target, and what it gets. All but the last is worked out before anything has changed.
#[derive(Clone, Copy, Debug)]
struct Claim {
    who: usize,
    target: Item,
    how: How,
    /// How much it would take if it were the only one: health, or else fruit or energy. From remains, this is flesh.
    wants: f64,
    /// How much wood it would take from remains, as health.
    wood: f64,
    /// How hard and how long it bites.
    strength: f64,
    /// The health and the energy that this costs whoever does it.
    hurt: f64,
    effort: f64,
    /// The shares of what it takes that it keeps, and that go into its soil. The rest is wasted.
    kept: f64,
    feeds: f64,
    source: Source,
    /// The energy that it took.
    taken: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum How {
    Bite,
    Sting,
    Pick,
    Decompose,
    Strike,
    Feed,
}

/// Where a child is to go, and who with.
struct Plan {
    who: usize,
    dice: Dice,
    carrier: Option<Link>,
    rooted: bool,
    /// Where, and how far it has to be thrown, if there is room for it.
    spot: Option<(f64, f64, f64)>,
    mate: Option<usize>,
}

/// The share of what is wanted that everyone gets when there is only so much, and what that comes to. Taking everything leaves exactly
/// nothing, or rounding could keep something eaten whole alive.
fn portion(there_is: f64, wanted: f64) -> (f64, f64) {
    if wanted > there_is {
        (there_is.max(0.0) / wanted, there_is.max(0.0))
    } else {
        (1.0, wanted)
    }
}

impl World {
    /// One tick in which everyone acts at once, as in 0.2.0.
    pub fn step_together(&mut self) {
        self.own_dice = true;
        let (began, living) = (Instant::now(), self.living.len());
        let order = self.begin();
        self.look_around();
        let deeds = self.take_turns();
        self.settle(deeds);
        let newborns = self.breed_together();
        self.end(order, newborns);
        self.pace.note(began.elapsed().as_secs_f64() / living.max(1) as f64);
    }

    /// Take down how everyone is now.
    fn look_around(&mut self) {
        let mut seen = std::mem::take(&mut self.seen);
        seen.resize_with(self.bodies.len(), Seen::default);
        self.pool.chunks_mut(self.pace.threads(), &mut seen, 64, |from, seen| {
            for (seen, c) in seen.iter_mut().zip(&self.bodies[from..]) {
                if c.id == 0 {
                    (seen.id, seen.alive) = (0, false); // nobody is there
                } else {
                    *seen = Seen::new(c, &self.rules);
                }
            }
        });
        self.seen = seen;
    }

    /// Let everyone have its turn. Returns what they do to others, in the order of their ids.
    fn take_turns(&mut self) -> Vec<Deed> {
        let mut bodies = std::mem::take(&mut self.bodies);
        let mut places: Vec<Option<&mut Creature>> = bodies.iter_mut().map(Some).collect();
        let mut turns: Vec<(usize, &mut Creature)> = self
            .living
            .iter()
            .map(|i| (*i, places[*i].take().expect("nobody is in the list twice")))
            .filter(|(_, c)| self.only.is_none_or(|only| only == c.id) && c.alive())
            .collect();
        let deeds = self.pool.chunks_mut(self.pace.threads(), &mut turns, 16, |_, turns| {
            let mut deeds = vec![];
            for (me, c) in turns {
                self.take_turn(c, *me, &mut deeds);
            }
            deeds
        });
        self.bodies = bodies;
        deeds.into_iter().flatten().collect()
    }

    // --- one creature's turn. `me` is its place. ---

    fn take_turn(&self, c: &mut Creature, me: usize, deeds: &mut Vec<Deed>) {
        let rooted_every = self.rules.world.rooted_every as i64;
        c.age += 1;
        if !c.held {
            self.live_on(c, me, 1, deeds);
        } else if c.age % rooted_every == 0 {
            self.live_on(c, me, rooted_every, deeds);
        }
    }

    /// What another creature looked like, if it was alive when the tick began.
    fn known(&self, link: Link) -> Option<&Seen> {
        Some(&self.seen[link.slot]).filter(|s| s.id == link.id && s.alive)
    }

    fn sight_of(&self, item: Item) -> &dyn Thing {
        match item {
            Item::Living(i) => &self.seen[i],
            Item::Dead(i) => &self.remains[i],
        }
    }

    fn mark_of(&self, item: Item) -> Mark {
        match item {
            Item::Living(slot) => Mark::Living(Link { slot, id: self.seen[slot].id }),
            Item::Dead(i) => Mark::Dead(self.remains[i].id),
        }
    }

    fn find_again(&self, mark: Mark) -> Option<Item> {
        match mark {
            Mark::Living(link) => self.known(link).map(|_| Item::Living(link.slot)),
            Mark::Dead(id) => self.graves.get(&id).filter(|i| self.remains[**i].alive()).map(|i| Item::Dead(*i)),
        }
    }

    fn spot_of(&self, c: &Creature, other: &dyn Thing) -> Spot {
        let (dx, dy) = self.gap(c.at(), other.at());
        Spot { distance: hypot(dx, dy), direction: direction(dx, dy), radius: other.radius() }
    }

    fn touches(&self, c: &Creature, other: &dyn Thing) -> bool {
        let (dx, dy) = self.gap(c.at(), other.at());
        hypot(dx, dy) <= c.form.radius + other.radius() + self.rules.world.reach
    }

    /// Whether it has roots in the ground, which hold it fast. They can't reach the bottom of deep water.
    fn is_anchored(&self, c: &Creature) -> bool {
        c.vitals().roots > 0.0 && self.depth_at(c.x, c.y) < self.rules.world.root_reach
    }

    /// Whether it lives by waiting for prey to touch it, instead of chasing any.
    fn lies_in_wait(&self, c: &Creature) -> bool {
        c.vitals().light > 0.0 || self.is_anchored(c)
    }

    /// Everything a creature does in a tick but breed, or in several `ticks` at once if it is rooted.
    fn live_on(&self, c: &mut Creature, me: usize, ticks: i64, deeds: &mut Vec<Deed>) {
        let rules = &*self.rules;
        let r = &rules.world;
        let mut dice = self.dice_of(c.id, Purpose::Living);
        let mut hand_in = |what| deeds.push(Deed { who: me, what });
        if c.age % r.rooted_every as i64 == 0 {
            c.held = self.is_anchored(c); // only then, so that no tick is lived twice or left out
        }
        if c.design.traits.dormancy > 0.0 {
            c.rest(ticks, rules);
        }
        // A stump has less to keep alive than a whole plant, and lost leaves need no upkeep.
        let mut need = if c.held { c.health / c.vitals().health } else { 1.0 };
        if c.lost != 0.0 && c.vitals().light > 0.0 {
            let leaves = c.form.leaf_upkeep;
            need = need * (1.0 - leaves) + c.foliage(rules) * leaves;
        }
        c.energy -= c.form.upkeep * c.activity * need * ticks as f64 * (1.0 + c.worn);
        let tile = self.tile(c.x, c.y);
        let plant = c.form.is_plant;
        self.take_breath(c, tile, ticks);
        if self.origins && !plant {
            self.dry_out(c, tile, ticks);
        }
        if self.poisoned() && c.age % (r.sicken_every as i64) < ticks && !plant {
            self.suffer_poison(c);
        }
        if c.bleeding != 0.0 || c.venom != 0.0 {
            c.suffer(ticks, rules);
        } else {
            c.heal(ticks, rules);
        }
        if !c.dormant {
            c.grow_up(rules);
        }
        if c.age % (r.strain_every as i64) < ticks {
            let worse = c.hardship(rules) - c.strain;
            c.strain += worse * r.strain_every / if worse > 0.0 { r.strain_takes } else { r.strain_lasts };
            c.ordeal = c.ordeal.max(c.strain);
        }
        if !c.parents.is_empty() && c.age as f64 >= r.young_until {
            hand_in(What::Leave { parents: std::mem::take(&mut c.parents) });
        }
        if self.origins {
            self.float(c);
            if let Some(soak) = self.strain_water(c, ticks) {
                hand_in(soak);
            }
        }
        if c.design.can_act && !c.dormant {
            if !c.design.simple {
                self.use_nerves(c, me, ticks, &mut dice, &mut hand_in);
            } else if c.age % r.twitch_every as i64 == 0 {
                self.go_by_reflex(c, &mut dice);
            } else if c.pace != 0.0 && !c.clinging {
                let depth = self.depth_at(c.x, c.y);
                self.swim_on(c, c.facing, c.pace, depth);
            }
        }
        if self.origins && c.vitals().bite > 0.0 && !c.dormant && !c.design.nerves.bites && c.age % r.sip_every as i64 == 0 {
            if let Some(target) = self.pick_a_sip(c, me) {
                self.lean_over(c, target, r.sip_every);
                hand_in(What::Bite { target, strength: rules.creatures.absorb * r.sip_every });
            }
        }
        if c.vitals().fruit > 0.0 && c.grown() {
            c.ripen(ticks, rules);
        }
        let turn = c.age % (r.sip_every as i64) < ticks && !c.dormant;
        if c.vitals().threads > 0.0 && turn {
            self.find_dead_matter(c, &mut hand_in);
        }
        if c.vitals().sting > 0.0 && turn && !c.sated(rules) && self.depth_at(c.x, c.y) > 0.0 {
            if let Some(target) = self.pick_prey_to_sting(c, me) {
                hand_in(What::Sting { target });
            }
        }
    }

    fn take_breath(&self, c: &mut Creature, tile: usize, ticks: i64) {
        let breath = c.breath(self.terrain.depth[tile]);
        c.choking = 1.0 - breath;
        if breath < 1.0 {
            let choke = self.rules.world.choke;
            c.health -= c.choking * choke * c.vitals().health * c.design.traits.metabolic_pace * c.activity * ticks as f64;
        }
    }

    /// Animals lose water through their skin on land. Scales hold it in, and food has some.
    fn dry_out(&self, c: &mut Creature, tile: usize, ticks: i64) {
        let r = &self.rules.world;
        if self.terrain.depth[tile] > 0.0 {
            c.water = c.vitals().tank;
            return;
        }
        let skin = pow(c.vitals().mass, 2.0 / 3.0) * (1.0 - c.vitals().sealed) * c.design.thirst * c.activity;
        c.water = (c.water - r.skin_thirst * skin * (1.0 - r.damp_saves * self.terrain.moisture[tile]) * ticks as f64).max(0.0);
        let drinks = c.vitals().drinks;
        if drinks > 0.0 {
            c.water = (c.water + drinks * r.drink * self.terrain.moisture[tile] * ticks as f64).min(c.vitals().tank);
        }
        if c.water == 0.0 {
            c.health -= r.parch * c.vitals().health * c.activity * ticks as f64;
        }
    }

    /// Poison blooms hurt animals, worst in the middle. An antidote saves them, wholly if it is strong.
    fn suffer_poison(&self, c: &mut Creature) {
        let r = &self.rules.world;
        let mut worst = 0.0f64;
        let blooms = self.terrain.blooms.iter().map(|b| (b, r.bloom_harm));
        for (bloom, harm) in blooms.chain(self.terrain.pools.iter().map(|p| (p, r.pool_harm))) {
            let (dx, dy) = self.gap(c.at(), (bloom.x, bloom.y));
            let deep = 1.0 - (dx * dx + dy * dy) / (bloom.radius * bloom.radius);
            if deep > 0.0 {
                worst = worst.max(deep * bloom.strength(&self.rules) * harm);
            }
        }
        if worst != 0.0 {
            let harm = worst * (1.0 - c.vitals().tolerant_gut);
            c.health -= harm * c.vitals().health * c.activity * r.sicken_every;
        }
    }

    /// Let the current carry it. Roots in the bottom stop it, and so does holding on to food, for what can move by itself. Something
    /// that can move faces its own way meanwhile, and anything else turns with the water.
    fn float(&self, c: &mut Creature) {
        if self.depth_at(c.x, c.y) == 0.0 || c.clinging || self.is_anchored(c) {
            return;
        }
        if let Some((x, y, across, down)) = self.carried(c.x, c.y, 1.0 - c.vitals().hold) {
            (c.x, c.y) = (x, y);
            if !c.design.can_act {
                c.facing = wrap(direction(across, down), 360.0);
            }
        }
    }

    /// How much of the broth around it would come in through its skin, if it were the only one there.
    fn strain_water(&self, c: &Creature, ticks: i64) -> Option<What> {
        let (r, tile) = (&self.rules.world, self.tile(c.x, c.y));
        if self.terrain.broth[tile] == 0.0 || self.terrain.depth[tile] == 0.0 {
            return None;
        }
        let mut past = c.pace; // the more water goes by, the more it strains
        if c.vitals().hold > 0.0 {
            let (across, down) = self.terrain.current(c.x, c.y, &self.rules);
            past += c.vitals().hold * hypot(across, down);
        }
        let share = (r.soak * c.vitals().soak * c.activity * (r.still + r.flow * past / (past + r.flow_half))).min(0.5);
        let share = if ticks == 1 { share } else { 1.0 - pow(1.0 - share, ticks as f64) };
        (share > 0.0).then_some(What::Soak { tile, share })
    }

    /// Sense, think, then do what its nerves say. Whatever is rooted thinks once in several `ticks`, but does as much.
    fn use_nerves(&self, c: &mut Creature, me: usize, ticks: i64, dice: &mut Dice, hand_in: &mut impl FnMut(What)) {
        let rules = &*self.rules;
        let r = &rules.world;
        let tile = self.tile(c.x, c.y);
        let (depth, rock) = (self.terrain.depth[tile], self.terrain.rock[tile]);
        let senses = self.feel(c, me, depth, ticks, dice);
        let attacker = self.latest_attacker(c, me);
        let lasting = |by: &Link| self.known(*by).is_some() && (c.age - c.bitten_at) as f64 <= rules.creatures.attack_memory;
        c.bitten_by = c.bitten_by.filter(lasting); // it forgets whatever is dead or long gone
        let mut d = c.design.nerves.think(&senses.values, &mut c.memory);
        (c.calling, c.clicking) = (d.call, d.click);
        c.energy -= (yes(d.call) + yes(d.click)) * rules.creatures.voice_cost * c.form.upkeep * ticks as f64;
        if self.is_anchored(c) {
            (d.turn, d.go, d.tumble, c.reeling) = (0.0, 0.0, 0.0, 0.0); // roots hold it fast, and facing one way
        } else if c.clinging {
            // It stays at a meal unless its own wiring drives it off.
            d.go = (d.go - innate_go(c.memory[0], rules)).max(0.0);
        }
        let distance = d.go * c.top_speed(depth, rock, rules);
        if d.tumble != 0.0 && c.age % (r.twitch_every as i64) < ticks {
            c.reeling += dice.bell() * (r.tumble * d.tumble) * r.twitch_every.sqrt();
        }
        let (wanted, most) = (d.turn * r.max_turn + c.reeling, c.agility(rules) * ticks as f64);
        let turned = wanted.min(most).max(-most);
        c.reeling *= if wanted != 0.0 { 1.0 - turned / wanted } else { 0.0 }; // the rest of a tumble comes later
        self.swim_on(c, c.facing + turned, distance, depth);

        let target = match senses.touching {
            Some(stranger) if d.bite => Some(stranger),
            _ if d.bite_family => senses.family,
            _ => None,
        };
        if let Some(target) = target.filter(|t| c.vitals().bite > 0.0 && !c.spares(self.sight_of(*t), rules)) {
            self.lean_over(c, target, ticks as f64);
            hand_in(What::Bite { target, strength: ticks as f64 });
        }
        if let Some(attacker) = attacker.filter(|_| d.defend) {
            hand_in(What::Strike { target: attacker.slot, ticks });
        }
        if d.feed_young {
            let mut neediest: Option<(f64, usize)> = None;
            for child in &c.young {
                let other = &self.seen[child.slot];
                if self.touches(c, other) && neediest.is_none_or(|(least, _)| other.fat < least) {
                    neediest = Some((other.fat, child.slot));
                }
            }
            if let Some((_, child)) = neediest {
                hand_in(What::Feed { child, ticks });
            }
        }
    }

    /// What `use_nerves` comes to for a creature with only innate nerves and no nose. It goes on that way for several ticks.
    fn go_by_reflex(&self, c: &mut Creature, dice: &mut Dice) {
        let rules = &*self.rules;
        let every = rules.world.twitch_every;
        let pain = c.pain(every as i64, rules);
        let gaining = c.gaining(every as i64, rules);
        c.pace = 0.0;
        if c.clinging || self.is_anchored(c) {
            return;
        }
        let tile = self.tile(c.x, c.y);
        let (go, tumble) = reflex(gaining, pain, c.choking, rules);
        let turn = if tumble != 0.0 { dice.bell() * (rules.world.tumble * tumble) * every.sqrt() } else { 0.0 };
        let depth = self.terrain.depth[tile];
        self.swim_on(c, c.facing + turn, go * c.top_speed(depth, self.terrain.rock[tile], rules), depth);
    }

    /// Move it under its own power, for a tick.
    fn swim_on(&self, c: &mut Creature, heading: f64, distance: f64, depth: f64) {
        let rules = &*self.rules;
        let (mut heading, mut distance) = (heading, distance * (c.freedom(rules) * c.vigor(rules) * (1.0 - c.vitals().hold)));
        if depth > 0.0 && distance != 0.0 && c.vitals().speed == 0.0 {
            // It feels as far ahead as it would get in a few ticks. Any closer, and the tide leaves it on the beach.
            let (ahead, stride) = (heading.to_radians(), distance * rules.world.twitch_every);
            if self.depth_at(c.x + cos(ahead) * stride, c.y + sin(ahead) * stride) == 0.0 {
                (heading, distance) = (heading + 180.0, 0.0); // fins can't push it onto dry land
            }
        }
        c.go(heading, distance, rules);
        c.pace = distance;
        if distance > 0.05 {
            c.last_moved = c.age;
        }
        let from = c.at();
        let to = self.place(from.0, from.1);
        if !self.settings.wrap && to != from {
            // It turns away from the wall.
            let ahead = c.facing.to_radians();
            let (across, along) = (cos(ahead), sin(ahead));
            let turned = |v: f64, stayed: bool| if stayed { v } else { -v };
            c.facing = wrap(direction(turned(across, to.0 == from.0), turned(along, to.1 == from.1)), 360.0);
        }
        (c.x, c.y) = to;
    }

    /// Get its mouth to food that touches it elsewhere. Even with no nerves, whatever can move does this.
    ///
    /// It turns that way, and shifts over its food. That goes much faster straight ahead than sideways, so a mouth out in front is soon
    /// there, and one on the side or under the body takes longer.
    fn lean_over(&self, c: &mut Creature, food: Item, ticks: f64) {
        let (rules, other) = (&*self.rules, self.sight_of(food));
        let r = &rules.world;
        let (v, spot) = (c.vitals(), self.spot_of(c, other));
        let able = (v.swim != 0.0 || v.speed != 0.0) && v.bite > 0.0 && !self.is_anchored(c);
        if !able || c.spares(other, rules) || c.mouthing(spot, rules) != 0.0 {
            return;
        }
        let most = r.max_turn.min(c.agility(rules) * ticks);
        let facing = wrap(c.facing + c.form.layout.turn_to(spot.direction, c.facing).min(most).max(-most), 360.0);
        let (gap, way) = c.form.layout.short_of(spot, facing, rules);
        let here = self.tile(c.x, c.y);
        let ahead = r.sideways + (1.0 - r.sideways) * cos((way - facing).to_radians()).max(0.0);
        let lunge = if other.is_plant() || other.is_dead() { 1.0 } else { 1.0 + rules.creatures.lunge * v.flesh_jaws };
        let speed = c.top_speed(self.terrain.depth[here], self.terrain.rock[here], rules);
        let step = gap.min(ticks * ahead * lunge * speed * c.freedom(rules) * c.vigor(rules) * (1.0 - v.hold));
        let to = self.place(c.x + cos(way.to_radians()) * step, c.y + sin(way.to_radians()) * step);
        if step != 0.0 && (v.speed != 0.0 || self.depth_at(to.0, to.1) > 0.0) {
            c.go(way, step, rules); // which has its cost, like any other
            (c.x, c.y) = to;
        }
        c.facing = facing;
    }

    /// The best food touching a mouth that no nerves control. The only family it spares are its parents, young, brothers and sisters.
    fn pick_a_sip(&self, c: &mut Creature, me: usize) -> Option<Item> {
        let rules = &*self.rules;
        let (mut best, mut richest, waits) = (None, 0.0, self.lies_in_wait(c));
        for item in self.near(c.at(), c.form.radius + 15.0) {
            let other = self.sight_of(item);
            if item == Item::Living(me) || !other.alive() || !self.touches(c, other) {
                continue;
            }
            if matches!(item, Item::Living(k) if self.seen[k].close_kin(c)) || c.spares(other, rules) {
                continue;
            }
            let mut worth = c.digestion(other, rules) * c.hold(other, rules) * c.cuts(other, rules) * c.willing(other);
            worth *= c.relish(other, rules);
            if waits {
                worth *= c.grip_on(other, rules);
            }
            if c.mouthing(self.spot_of(c, other), rules) == 0.0 {
                worth /= 2.0; // it would have to turn first
            }
            if worth > richest {
                (best, richest) = (Some(item), worth);
            }
        }
        // It nibbles at a stripped plant in passing, but doesn't stay for it.
        let moves = c.vitals().swim != 0.0 || c.vitals().speed != 0.0;
        c.clinging = best.is_some_and(|item| !self.sight_of(item).stripped(rules)) && moves;
        best
    }

    /// Whatever dead matter its threads touch, wood included. It takes no mouth.
    fn find_dead_matter(&self, c: &Creature, hand_in: &mut impl FnMut(What)) {
        let r = &self.rules.world;
        let most = c.vitals().threads * r.decay * r.sip_every;
        let mut wants = most;
        for item in self.near(c.at(), c.form.radius + 15.0) {
            let Item::Dead(target) = item else { continue };
            let other = &self.remains[target];
            let spot = self.spot_of(c, other);
            if wants <= 0.0 || !other.alive() || spot.distance > c.form.layout.span + spot.radius + r.reach {
                continue;
            }
            let can = wants.min(most * c.threads_on(spot, &self.rules));
            if can > 0.0 {
                hand_in(What::Decompose { target, most: can });
                wants -= can.min(other.build_cost * other.left() + other.energy);
            }
        }
    }

    /// The best prey touching its tentacles. The only family it spares are its parents, young, brothers and sisters.
    fn pick_prey_to_sting(&self, c: &Creature, me: usize) -> Option<Item> {
        let rules = &*self.rules;
        let (mut best, mut richest) = (None, 0.0);
        for item in self.near(c.at(), c.form.layout.span + 15.0) {
            let other = self.sight_of(item);
            if item == Item::Living(me) || !other.alive() || matches!(item, Item::Living(k) if self.seen[k].close_kin(c)) {
                continue;
            }
            let spot = self.spot_of(c, other);
            if spot.distance > c.form.layout.span + spot.radius + rules.world.reach {
                continue;
            }
            let protection = if let Item::Living(k) = item { self.seen[k].protection } else { 0.0 };
            let worth = c.stings_on(spot, rules) * c.snares(other, protection, rules) * c.willing(other);
            if worth > richest {
                (best, richest) = (Some(item), worth);
            }
        }
        best
    }

    // --- senses ---

    /// Whatever bit someone recently, if that is still alive. A parent that bit its own young, `me`, is no attacker to itself.
    fn attacker_of(&self, by: Option<Link>, since: i64, me: usize) -> Option<Link> {
        by.filter(|by| by.slot != me && self.known(*by).is_some() && since as f64 <= self.rules.creatures.attack_memory)
    }

    fn attacker_of_young(&self, c: &Creature, me: usize) -> Option<Link> {
        c.young.iter().find_map(|child| {
            let child = &self.seen[child.slot];
            self.attacker_of(child.bitten_by, child.since_bitten, me)
        })
    }

    /// Whatever recently bit it, or failing that, one of its young.
    fn latest_attacker(&self, c: &Creature, me: usize) -> Option<Link> {
        self.attacker_of(c.bitten_by, c.age - c.bitten_at, me).or_else(|| self.attacker_of_young(c, me))
    }

    /// The young, attacker and parent senses, in the order of `SENSES`.
    fn feel_kin(&self, c: &mut Creature, me: usize) -> [f64; 7] {
        let mut values = [0.0; 7];
        c.young.retain(|child| self.known(*child).is_some());
        let near_and_side = |other: &Seen| {
            let (dx, dy) = self.gap(c.at(), other.at());
            let distance = hypot(dx, dy);
            let reach = self.rules.world.care_range * (1.0 - other.masked); // a mask hides it from family too
            if distance >= reach {
                (0.0, 0.0)
            } else {
                (1.0 - distance / reach, side(direction(dx, dy) - c.facing) / 180.0)
            }
        };
        let mut nearest: Option<(f64, &Seen)> = None;
        for child in &c.young {
            let child = &self.seen[child.slot];
            let (dx, dy) = self.gap(c.at(), child.at());
            let distance = hypot(dx, dy);
            if nearest.is_none_or(|(least, _)| distance < least) {
                nearest = Some((distance, child));
            }
        }
        if let Some((_, child)) = nearest {
            (values[0], values[1]) = near_and_side(child);
            values[2] = (1.0 - child.fat).clamp(0.0, 1.0);
            values[3] = yes(self.attacker_of_young(c, me).is_some());
        }
        if let Some(attacker) = self.latest_attacker(c, me) {
            values[4] = near_and_side(&self.seen[attacker.slot]).1;
        }
        let mut best: Option<(f64, f64)> = None;
        for parent in &c.parents {
            let found = near_and_side(&self.seen[parent.slot]);
            if best.is_none_or(|b| found > b) {
                best = Some(found);
            }
        }
        (values[5], values[6]) = best.unwrap_or_default();
        values
    }

    /// What it minds of what it sees: what it already was after, or else the nearest. Also what to remember of that.
    ///
    /// It keeps to that for as long as it sees it and a little longer, unless something else is much nearer. Without this it would turn to
    /// one thing, lose it in the gap between its eyes, turn back to another, and so on for good.
    fn keep_to(&self, c: &Creature, moving: bool, nearest: Found, dull: &[Item]) -> (Found, (Option<Mark>, i64)) {
        let rules = &*self.rules;
        let (minded, mut seen) = c.minding[moving as usize];
        if let Some(item) = minded.and_then(|m| self.find_again(m)).filter(|item| Some(*item) != nearest.who) {
            let other = self.sight_of(item);
            let spot = self.spot_of(c, other);
            let far = spot.distance;
            let still_there = !dull.contains(&item) && !other.stripped(rules) && other.above() >= rules.world.stump;
            if still_there
                && other.moving(rules) == moving
                && far <= c.vitals().vision_range
                && nearest.gap > pow(rules.world.distracts * far, 2.0)
            {
                let reach = c.form.sight.reach(other.color(), (spot.direction - c.facing) as i32);
                if far / (other.visible(rules) * self.sight) <= reach {
                    seen = c.age;
                }
                if (c.age - seen) as f64 <= rules.world.attention {
                    return (Found { gap: far * far, direction: spot.direction, who: Some(item) }, (minded, seen));
                }
            }
        }
        (nearest, (nearest.who.map(|item| self.mark_of(item)), c.age))
    }

    /// How far it misjudges the direction of a striped creature on the move, in degrees. Stripes only confuse when there are others
    /// beside them, moving too.
    fn be_dazzled(&self, me: usize, target: usize, dice: &mut Dice) -> f64 {
        let r = &self.rules.world;
        let confuses = |item: &Item| {
            let Item::Living(k) = *item else { return false };
            let other = &self.seen[k];
            let (dx, dy) = self.gap(self.seen[target].at(), other.at());
            other.dazzles && other.moving && k != target && k != me && hypot(dx, dy) < r.dazzle_range
        };
        let crowd = self.near(self.seen[target].at(), r.dazzle_range).filter(confuses).count();
        if crowd == 0 {
            return 0.0;
        }
        dice.bell() * (r.dazzle_error * (crowd as f64 / r.dazzle_crowd).min(1.0))
    }

    /// Everything its nerves could feel.
    fn feel(&self, c: &mut Creature, me: usize, depth: f64, ticks: i64, dice: &mut Dice) -> Senses {
        let rules = &*self.rules;
        let r = &rules.world;
        // What it found to be no use, and where that is.
        let mut bored = std::mem::take(&mut c.bored);
        bored.retain(|(thing, until)| *until > c.age && self.find_again(*thing).is_some());
        let mut dull: Vec<Item> = bored.iter().filter_map(|(thing, _)| self.find_again(*thing)).collect();
        let v = c.vitals();
        let (sight, smell_range, hearing) = (&c.form.sight, v.smell_range, v.hearing);
        let widest = v.vision_range.max(smell_range).max(c.form.radius * 2.0).max(hearing * rules.creatures.loudest);
        let (mut still, mut moving, mut family) = (NOBODY, NOBODY, NOBODY);
        let (mut touched, mut touched_family, mut family_gap) = (None, None, f64::INFINITY);
        let (mut taste, mut bitter, mut scent, mut alarm) = (0.0, 0.0, 0.0, 0.0f64);
        let (mut across, mut along) = (0.0, 0.0); // where the scent comes from
        let (mut sound, mut echo) = ((0.0, 0.0), (0.0, 0.0)); // closeness and direction
        let sided = v.smell_sides > 0.0;

        // The margin covers neighbors with big bodies.
        let notices = c.design.nerves.touches || !sight.is_blind() || smell_range > 0.0 || hearing > 0.0;
        for item in notices.then(|| self.near(c.at(), widest + 15.0)).into_iter().flatten() {
            let other = self.sight_of(item);
            let (dx, dy) = self.gap(c.at(), other.at());
            let gap = dx * dx + dy * dy;
            let contact = c.form.radius + other.radius() + r.reach;
            if gap > widest * widest && gap > contact * contact || item == Item::Living(me) || !other.alive() {
                continue;
            }
            let kin = c.looks_like(other, rules);
            if gap <= contact * contact {
                if kin {
                    if gap < family_gap {
                        (touched_family, family_gap) = (Some(item), gap);
                    }
                } else {
                    let mut worth = c.digestion(other, rules) * c.hold(other, rules) * c.cuts(other, rules) * c.willing(other);
                    worth *= c.relish(other, rules);
                    if worth < r.useless && !sight.is_blind() && !other.moving(rules) && !dull.contains(&item) {
                        bored.push((self.mark_of(item), c.age + r.bored as i64));
                        dull.push(item);
                    }
                    if worth != 0.0 && !c.form.layout.mouths.is_empty() && c.mouthing(self.spot_of(c, other), rules) == 0.0 {
                        worth /= 2.0; // it would have to turn first
                    }
                    if worth > taste {
                        (touched, taste, bitter) = (Some(item), worth, other.bitter());
                    }
                }
            }
            if gap < smell_range * smell_range {
                let (leafy, fleshy) = other.scent(1.0 - gap.sqrt() / smell_range, rules);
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
                let carries = hearing * other.loudness(rules);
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
            let goes = other.moving(rules);
            // It passes over what is dull, but only among still things. In 0.1, that goes for the others too until it has seen one of
            // each. That is a mistake, to be put right once this no longer has to be compared with that.
            let unseen = still.who.is_none();
            let nearest = if kin {
                &mut family
            } else if goes {
                &mut moving
            } else {
                &mut still
            };
            let picky = !kin && !goes || unseen && nearest.who.is_none();
            if picky && dull.contains(&item) || gap >= nearest.gap || other.above() < r.stump || other.stripped(rules) {
                continue;
            }
            // Working out the direction is the dear part, so first rule out what is too far for its color in any direction.
            let distance = gap.sqrt() / (other.visible(rules) * self.sight);
            if distance > sight.farthest[other.color()] {
                continue;
            }
            let way = direction(dx, dy);
            if distance <= sight.reach(other.color(), (way - c.facing) as i32) {
                *nearest = Found { gap, direction: way, who: Some(item) };
            }
        }

        let mut minding = c.minding;
        if !sight.is_blind() {
            (still, minding[0]) = self.keep_to(c, false, still, &dull);
            (moving, minding[1]) = self.keep_to(c, true, moving, &dull);
        }

        let mut danger = (0.0, 0.0);
        if self.poisoned() && (!sight.is_blind() || smell_range > 0.0) {
            let foul;
            (danger, foul) = self.sense_blooms(c);
            scent -= foul;
        }
        if smell_range > 0.0 && v.filter > 0.0 {
            let (broth, to_x, to_y) = self.smell_broth(c);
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
            let theirs = self.sight_of(item).mass();
            (theirs - v.mass) / (theirs + v.mass)
        });
        let hunger = (1.0 - c.energy / (c.form.build_cost * c.design.breed_at)).max(0.0);
        let far = v.vision_range;
        let near = |found: Found, error: f64| match found.who {
            None => (0.0, 0.0),
            Some(_) => ((1.0 - found.gap.sqrt() / far).max(0.0), side(found.direction + error - facing) / 180.0),
        };
        let heard = |heard: (f64, f64)| (heard.0, if heard.0 != 0.0 { side(heard.1 - facing) / 180.0 } else { 0.0 });
        let current = self.feel_current(c);

        (c.bored, c.minding) = (bored, minding);
        if c.age % (r.twitch_every as i64) < ticks {
            c.last_smell = smell;
        }
        let noise = dice.bell();
        let pain = c.pain(ticks, rules);
        let errors = [still, moving, family].map(|found| match found.who {
            Some(Item::Living(target)) if found.who == moving.who && self.seen[target].dazzles => self.be_dazzled(me, target, dice),
            _ => 0.0,
        });
        let kin = self.feel_kin(c, me);
        let gaining = c.gaining(ticks, rules);
        let pairs = [near(still, errors[0]), near(moving, errors[1]), near(family, errors[2]), heard(sound), heard(echo)];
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

    // --- what it all comes to ---

    /// Work out what every deed does, now that everyone has moved.
    ///
    /// First, what each asks for, from how things are before any of it. Then each target is shared out among those that want some of it. Last,
    /// each gets what it took. Amounts are always added up in the order of the deeds, which is that of ids.
    fn settle(&mut self, deeds: Vec<Deed>) {
        let ask = |_, deeds: &[Deed]| deeds.iter().filter_map(|deed| self.claim(deed)).collect::<Vec<Claim>>();
        let mut claims: Vec<Claim> = self.pool.chunks(self.pace.threads(), &deeds, 64, ask).into_iter().flatten().collect();

        let place = |claim: &Claim| match claim.target {
            Item::Living(i) => (0, i),
            Item::Dead(i) => (1, i),
        };
        let mut order: Vec<usize> = (0..claims.len()).collect();
        order.sort_by_key(|n| (place(&claims[*n]), *n));
        let targets: Vec<Item> = claims.iter().map(|claim| claim.target).collect();
        let mut on_one = vec![];
        for same in order.chunk_by(|a, b| targets[*a] == targets[*b]) {
            on_one.clear();
            on_one.extend(same.iter().map(|n| claims[*n]));
            match on_one[0].target {
                Item::Living(i) => self.share_creature(i, &mut on_one),
                Item::Dead(i) => share_remains(&mut self.remains[i], &mut on_one),
            }
            same.iter().zip(&on_one).for_each(|(n, claim)| claims[*n] = *claim);
        }
        let soaked = self.share_broth(&deeds);

        for claim in &claims {
            self.reward(claim);
        }
        for (who, taken) in soaked {
            let (kept, c) = (self.rules.world.soak_kept, &mut self.bodies[who]);
            c.earn(taken * kept, Source::Broth);
            let (x, y) = c.at();
            self.waste(x, y, taken * (1.0 - kept));
        }
        for deed in deeds {
            if let What::Leave { parents } = deed.what {
                let me = self.link(deed.who);
                for parent in parents {
                    self.bodies[parent.slot].young.retain(|child| *child != me);
                }
            }
        }
    }

    /// What a deed asks for, if whatever it is done to is still there and in reach.
    fn claim(&self, deed: &Deed) -> Option<Claim> {
        let rules = &*self.rules;
        let (r, w) = (&rules.creatures, &rules.world);
        let c = &self.bodies[deed.who];
        let target = match deed.what {
            What::Bite { target, .. } | What::Sting { target } => target,
            What::Decompose { target, .. } => Item::Dead(target),
            What::Strike { target, .. } | What::Feed { child: target, .. } => Item::Living(target),
            What::Soak { .. } | What::Leave { .. } => return None,
        };
        let other = self.thing(target);
        if !other.alive() {
            return None; // it died of something else meanwhile
        }
        let spot = self.spot_of(c, other);
        let nothing = Claim {
            who: deed.who,
            target,
            how: How::Bite,
            wants: 0.0,
            wood: 0.0,
            strength: 0.0,
            hurt: 0.0,
            effort: 0.0,
            kept: 0.0,
            feeds: 0.0,
            source: Source::Remains,
            taken: 0.0,
        };
        let from_the_dead = |k: usize| if self.remains[k].hunted_by(c) { Source::Animals } else { Source::Remains };
        let poisoned_by = |k: usize| (self.bodies[k].vitals().poison - c.proof(rules)).max(0.0) * r.poison_strength;
        Some(match deed.what {
            What::Bite { strength, .. } => {
                let mut strength = strength * c.mouthing(spot, rules);
                if strength == 0.0 {
                    return None; // no mouth of its is on it
                }
                let mut kept = c.digestion(other, rules);
                if other.fruiting(rules) {
                    // It picks the fruit and leaves the plant alone.
                    let wants = c.vitals().bite * w.picks * strength;
                    return Some(Claim { how: How::Pick, wants, kept, source: Source::Fruit, ..nothing });
                }
                if self.lies_in_wait(c) {
                    strength *= c.grip_on(other, rules);
                }
                strength *= c.willing(other); // bitter food is let go sooner
                let protection = if let Item::Living(k) = target { self.bodies[k].protection(rules) } else { 0.0 };
                let mut wants = c.bite_damage(other, protection, rules) * strength;
                let (hurt, source) = match target {
                    Item::Living(k) => {
                        // Being spiky hurts whoever is biting, and so does poison, unless the biter has as much itself or an antidote.
                        let v = self.bodies[k].vitals();
                        let pricked = (v.attack + v.pricks) * r.bite_strength / (1.0 + c.protection(rules));
                        let light = self.bodies[k].role(rules).lives_on_light();
                        (strength * (pricked + poisoned_by(k)), if light { Source::Plants } else { Source::Animals })
                    }
                    Item::Dead(k) => {
                        // It picks out the flesh, so there is no wood in what it swallows.
                        wants *= 1.0 - other.woody();
                        if kept != 0.0 {
                            kept /= 1.0 - other.woody();
                        }
                        (0.0, from_the_dead(k))
                    }
                };
                let trap = c.vitals().light > 0.0 && self.is_anchored(c);
                let (kept, feeds) = if trap { (kept * w.trap_energy, w.trap_feeds) } else { (kept, 0.0) };
                Claim { wants, strength, hurt, kept, feeds, source, ..nothing }
            }
            What::Sting { .. } => {
                let caught = c.stings_on(spot, rules);
                if caught == 0.0 {
                    return None;
                }
                let strength = w.sip_every * caught * c.willing(other);
                let (protection, hurt, source) = match target {
                    Item::Living(k) => (self.bodies[k].protection(rules), strength * poisoned_by(k), Source::Animals),
                    Item::Dead(k) => (0.0, 0.0, from_the_dead(k)),
                };
                let wants = c.vitals().sting * r.sting_strength * strength * c.snares(other, protection, rules);
                Claim { how: How::Sting, wants, strength, hurt, kept: c.gut_keeps(r.stung_kept, rules), source, ..nothing }
            }
            What::Decompose { target, most } => {
                let other = &self.remains[target];
                let worth = other.build_cost * other.left() + other.energy;
                let takes = other.health * (most / worth).min(1.0);
                let (wants, wood) = (takes * (1.0 - other.woody), takes * other.woody);
                Claim { how: How::Decompose, wants, wood, kept: r.threads_keep, ..nothing }
            }
            What::Strike { ticks, .. } => {
                if !self.touches(c, other) {
                    return None;
                }
                let (strength, effort) = c.blow(ticks, rules);
                Claim { how: How::Strike, wants: strength * ticks as f64, effort, ..nothing }
            }
            What::Feed { ticks, .. } => {
                let spare = c.energy - c.form.build_cost * r.feed_reserve;
                let wants = (c.energy * r.feed_rate * ticks as f64).min(spare);
                if wants <= 0.0 || !self.touches(c, other) {
                    return None;
                }
                Claim { how: How::Feed, wants, ..nothing }
            }
            What::Soak { .. } | What::Leave { .. } => return None,
        })
    }

    /// Share out one creature among those that bite it, sting it, pick its fruit, hit it or feed it.
    fn share_creature(&mut self, i: usize, claims: &mut [Claim]) {
        let rules = self.rules.clone();
        let r = &rules.creatures;
        let total = |claims: &[Claim], how: How| claims.iter().filter(|c| c.how == how).fold(0.0, |sum, c| sum + c.wants);
        let (bites, stings, picks) = (total(claims, How::Bite), total(claims, How::Sting), total(claims, How::Pick));
        let (fed, struck) = (total(claims, How::Feed), total(claims, How::Strike));

        let c = &self.bodies[i];
        let (full, cost, plant) = (c.vitals().health, c.form.build_cost, c.form.is_plant);
        // What a rooted plant has underground is out of reach of mouths.
        let safe = if c.held { c.vitals().buried * full } else { 0.0 };
        let (of_bites, bitten) = portion(c.health - safe, bites);
        let (of_both, harm) = portion(c.health, bitten + stings);
        let stored = c.energy * c.stored_in(harm / full);
        let (of_fruit, picked) = portion(c.ripe, picks);
        let (of_feed, fed) = portion(cost * r.full_child - c.energy, fed);

        let mut worst: Option<(f64, usize)> = None;
        let mut most_picked: Option<(f64, usize)> = None;
        let (mut bleeding, mut venom, mut seized) = (0.0, 0.0, 0.0f64);
        for claim in claims.iter_mut() {
            let v = self.bodies[claim.who].vitals();
            let heft = (v.mass / c.vitals().mass).min(1.0);
            let did = match claim.how {
                How::Bite => {
                    let did = claim.wants * of_bites * of_both;
                    if !plant {
                        // A wound goes on doing harm, so that a hunter can let go and follow. It takes narrow jaws.
                        bleeding += did * v.flesh_jaws * r.bleeds * r.clots;
                        let poison = (v.poison - c.proof(&rules)).max(0.0);
                        venom += poison * v.flesh_jaws * claim.strength * r.venom * r.venom_fades / c.vitals().mass;
                    }
                    // What waits for its prey has a grip of its own.
                    seized = seized.max(if v.light > 0.0 { 0.0 } else { r.seize * v.flesh_jaws * heft });
                    did
                }
                How::Sting => {
                    seized = seized.max(r.stun * heft);
                    claim.wants * of_both
                }
                How::Pick => {
                    claim.taken = claim.wants * of_fruit;
                    if most_picked.is_none_or(|(most, _)| claim.taken > most) {
                        most_picked = Some((claim.taken, claim.who));
                    }
                    continue;
                }
                How::Feed => {
                    claim.taken = claim.wants * of_feed;
                    claim.effort = claim.taken;
                    continue;
                }
                How::Strike | How::Decompose => continue,
            };
            claim.taken = if harm > 0.0 { cost * did / full + stored * did / harm } else { 0.0 };
            if worst.is_none_or(|(most, _)| did > most) {
                worst = Some((did, claim.who));
            }
        }

        let biter = worst.map(|(_, who)| (self.link(who), self.bodies[who].parentage.clone()));
        let picker = most_picked.map(|(_, who)| self.link(who));
        let c = &mut self.bodies[i];
        if let Some((by, parents)) = biter {
            (c.bitten_by, c.bitten_at, c.seized) = (Some(by), c.age, seized);
            if !plant {
                c.wounded_by.clear();
                c.wounded_by.push(by.id);
                c.wounded_by.extend(parents);
            }
            c.health -= harm;
            c.lost += harm / full;
            c.energy -= stored;
            c.bleeding += bleeding;
            c.venom += venom;
        }
        c.health -= struck / (1.0 + c.protection(&rules));
        if let Some(by) = picker {
            c.ripe -= picked;
            (c.carrier, c.carried_at) = (Some(by), c.age);
        }
        c.energy += fed * r.feed_kept;
        for claim in claims.iter_mut().filter(|c| c.how == How::Feed) {
            claim.taken = 0.0; // it went to the child
        }
    }

    /// Who gets how much broth. From each tile, as much goes as they would take one after the other, in proportion to how well each soaks.
    fn share_broth(&mut self, deeds: &[Deed]) -> Vec<(usize, f64)> {
        let mut around: Vec<(usize, f64, f64)> = vec![]; // for each soaker: tile, share, taken
        let mut who = vec![];
        for deed in deeds {
            if let What::Soak { tile, share } = deed.what {
                around.push((tile, share, 0.0));
                who.push(deed.who);
            }
        }
        let mut order: Vec<usize> = (0..around.len()).collect();
        order.sort_by_key(|n| (around[*n].0, *n));
        let tiles: Vec<usize> = around.iter().map(|soaker| soaker.0).collect();
        for same in order.chunk_by(|a, b| tiles[*a] == tiles[*b]) {
            let (mut left, mut shares) = (1.0, 0.0);
            for n in same {
                left *= 1.0 - around[*n].1;
                shares += around[*n].1;
            }
            let broth = &mut self.terrain.broth[around[same[0]].0];
            let taken = *broth * (1.0 - left);
            *broth -= taken;
            same.iter().for_each(|n| around[*n].2 = taken * around[*n].1 / shares);
        }
        who.into_iter().zip(around).map(|(who, (_, _, taken))| (who, taken)).collect()
    }

    /// Give a creature what it took, at the cost that it had, and leave the rest as droppings.
    fn reward(&mut self, claim: &Claim) {
        let (w, c) = (&self.rules.world, &mut self.bodies[claim.who]);
        c.health -= claim.hurt;
        c.energy -= claim.effort;
        if claim.taken > 0.0 {
            if claim.feeds > 0.0 {
                c.fed = (c.fed + claim.taken * claim.feeds).min(c.design.adult_cost);
            }
            c.earn(claim.taken * claim.kept, claim.source);
            if claim.how != How::Sting {
                c.water = (c.water + claim.taken * w.food_water).min(c.vitals().tank);
            }
            let (x, y) = c.at();
            self.waste(x, y, claim.taken * (1.0 - claim.kept - claim.feeds));
        }
    }

    // --- children ---

    /// Everyone who can looks for a mate and a place at once. Then they get their turns by id: whoever's mate has been taken breeds alone, and
    /// whoever's place has been taken doesn't.
    fn breed_together(&mut self) -> Vec<usize> {
        let ready = |i: &&usize| self.only.is_none_or(|only| only == self.bodies[**i].id) && self.has_room(0, **i) && self.could_breed(**i);
        let plan = |_, living: &[usize]| living.iter().filter(ready).map(|i| self.plan_child(*i)).collect::<Vec<Plan>>();
        let plans = self.pool.chunks(self.pace.threads(), &self.living, 64, plan).into_iter().flatten().collect();
        self.bear(plans)
    }

    fn bear(&mut self, plans: Vec<Plan>) -> Vec<usize> {
        let (rules, mut newborns) = (self.rules.clone(), vec![]);
        for Plan { who, dice, carrier, rooted, spot, mate } in plans {
            if !fertile(&self.bodies[who]) || !self.has_room(newborns.len(), who) {
                continue; // someone chose it as a mate, or others filled the world
            }
            let c = &mut self.bodies[who];
            c.next_breeding = c.age + rules.world.breed_wait as i64;
            c.carrier = carrier;
            let spacing = c.design.spacing;
            let Some((x, y, throw)) = spot else { continue };
            let taken = |child: &usize| {
                let child = &self.bodies[*child];
                let (dx, dy) = self.gap((x, y), child.at());
                dx * dx + dy * dy < spacing * spacing && child.role(&rules).lives_on_light()
            };
            if rooted && newborns.iter().any(taken) {
                continue;
            }
            self.dice = Some(dice);
            let mate = mate.filter(|k| fertile(&self.bodies[*k]));
            let child = mate.and_then(|_| self.conceive(who, mate, x, y, throw)).or_else(|| self.conceive(who, None, x, y, throw));
            self.dice = None;
            if let Some(child) = child {
                self.count_birth(child);
                newborns.push(child);
            }
        }
        newborns
    }

    /// Where a creature would put a child, and who it would have it with.
    fn plan_child(&self, who: usize) -> Plan {
        let (rules, c) = (&*self.rules, &self.bodies[who]);
        let mut dice = self.dice_of(c.id, Purpose::Breeding);
        let rooted = c.role(rules).lives_on_light();
        let throw = if rooted { c.design.seed_range } else { rules.creatures.scatter };
        let (angle, mut distance) = (dice.between(0.0, TAU), dice.between(c.form.radius, throw));
        if c.vitals().light == 0.0 {
            // Only leaves make seeds, and only threads make spores. Anything else has its young at its side.
            distance = c.form.radius + (distance - c.form.radius).max(0.0) * c.vitals().spores;
        }
        let from = self.tile(c.x, c.y);
        let grows_at =
            |(x, y): (f64, f64)| !self.crowded((x, y), c.design.spacing) && self.terrain.seed_can_reach(from, self.tile(x, y), rules);
        let recent = (c.age - c.carried_at) as f64 <= rules.world.carried_for;
        let carrier = c.carrier.filter(|link| recent && self.follow(*link).is_some());
        let thrown = self.place(c.x + cos(angle) * distance, c.y + sin(angle) * distance);
        // Seeds that were eaten with the fruit come up wherever their carrier has got to, at no cost for throwing them.
        let dropped = carrier.filter(|_| rooted).and_then(|link| {
            let carrier = &self.bodies[link.slot];
            (0..rules.world.seed_tries as usize).find_map(|turn| {
                let way = angle + turn as f64 * TAU / rules.world.seed_tries;
                let far = carrier.form.radius + turn as f64 * c.design.spacing;
                let spot = self.place(carrier.x + cos(way) * far, carrier.y + sin(way) * far);
                grows_at(spot).then_some((spot.0, spot.1, 0.0))
            })
        });
        let spot = dropped.or_else(|| (!rooted || grows_at(thrown)).then_some((thrown.0, thrown.1, throw)));
        let mate = spot.and_then(|_| self.find_mate(who)).filter(|k| {
            let alike = likeness(&c.design.dna, &self.bodies[*k].design.dna, rules);
            dice.unit() < chance(alike, rules)
        });
        Plan { who, dice, carrier, rooted, spot, mate }
    }
}

/// Share out some remains. Mouths and tentacles pick out the flesh, and only threads take wood too.
fn share_remains(body: &mut Remains, claims: &mut [Claim]) {
    let sum = |of: fn(&Claim) -> f64| claims.iter().fold(0.0, |sum, c| sum + of(c));
    let (flesh, wood) = (sum(|c| c.wants), sum(|c| c.wood));
    let (of_flesh, flesh) = portion(body.health * (1.0 - body.woody), flesh);
    let (of_wood, wood) = portion(body.health * body.woody, wood);
    let gone = flesh + wood;
    if gone <= 0.0 {
        return;
    }
    let part = (gone / body.health).min(1.0);
    let stored = body.energy * part;
    for claim in claims {
        let took = claim.wants * of_flesh + claim.wood * of_wood;
        claim.taken = body.build_cost * took / body.full_health + stored * took / gone;
        if claim.how == How::Bite {
            body.lost += took / body.full_health;
        }
    }
    body.energy -= stored;
    let left = body.health - gone;
    if left > body.health * 1e-12 {
        body.woody = ((body.health * body.woody - wood) / left).clamp(0.0, 1.0);
        body.health = left;
    } else {
        body.health = 0.0; // or a rounding error would be left that never quite goes away
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Kin = fn(&Rules) -> &Vec<f64>;

    /// A world with these creatures on one spot, all fully grown.
    fn meet(starters: &[Kin]) -> (World, Vec<usize>) {
        let rules = Rules::usual();
        let settings = Settings { seed: 3, start: Start::Blank, width: 400.0, height: 400.0, ..rules.usual.clone() };
        let mut w = World::new(settings, false, rules.clone());
        let who: Vec<usize> = starters.iter().map(|dna| w.add(crate::genome::split(dna(&rules)), None)).collect();
        for i in &who {
            (w.bodies[*i].x, w.bodies[*i].y, w.bodies[*i].facing) = (200.0, 200.0, 0.0);
        }
        (w, who)
    }

    /// Bite something with the whole mouth, wherever that is.
    fn bite(w: &mut World, who: usize, target: Item, strength: f64) -> Deed {
        let other = w.thing(target);
        let (at, radius) = (other.at(), other.radius());
        let c = &mut w.bodies[who];
        (c.x, c.y, c.facing) = (at.0, at.1, 0.0);
        let jaws = &c.form.layout.mouths[0];
        assert!(hypot(jaws.x, jaws.y) <= radius + jaws.gape + w.rules.creatures.touch, "its mouth is on it");
        Deed { who, what: What::Bite { target, strength } }
    }

    fn close(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0), "{a} and {b}");
    }

    #[test]
    fn biters_share_what_there_is() {
        let (mut w, who) = meet(&[|r| &r.starters.plant, |r| &r.starters.ancestor, |r| &r.starters.ancestor]);
        let plant = Item::Living(who[0]);
        w.bodies[who[0]].health *= 0.01;
        for k in [1, 2] {
            w.bodies[who[k]].energy = w.bodies[who[k]].form.build_cost * 0.5;
        }
        let deeds = vec![bite(&mut w, who[1], plant, 100.0), bite(&mut w, who[2], plant, 300.0)];
        w.settle(deeds);
        let got = |k: usize| w.bodies[who[k]].eaten[Source::Plants as usize];
        assert_eq!(w.bodies[who[0]].health, 0.0);
        assert!(got(1) > 0.0);
        close(got(1) * 3.0, got(2));
        assert_eq!(w.bodies[who[0]].bitten_by, Some(w.link(who[2]))); // whoever did the most harm
    }

    #[test]
    fn both_bites_count_even_if_both_kill() {
        let (mut w, who) = meet(&[|r| &r.starters.ancestor, |r| &r.starters.ancestor]);
        for i in &who {
            w.bodies[*i].health *= 0.01;
        }
        let deeds = vec![bite(&mut w, who[0], Item::Living(who[1]), 500.0), bite(&mut w, who[1], Item::Living(who[0]), 500.0)];
        w.settle(deeds);
        for i in who {
            assert!(!w.bodies[i].alive() && w.bodies[i].eaten[Source::Animals as usize] > 0.0);
        }
    }

    #[test]
    fn the_strongest_hold_counts_whoever_comes_last() {
        let held = |swap: bool| {
            let (mut w, who) = meet(&[|r| &r.starters.fish, |r| &r.starters.hunter, |r| &r.starters.ancestor]);
            let prey = Item::Living(who[0]);
            let mut deeds = vec![bite(&mut w, who[1], prey, 0.01), bite(&mut w, who[2], prey, 0.01)];
            if swap {
                deeds.swap(0, 1);
            }
            w.settle(deeds);
            w.bodies[who[0]].seized
        };
        assert!(held(false) > 0.0);
        assert_eq!(held(false), held(true));
    }

    #[test]
    fn fruit_goes_to_all_and_the_seeds_to_whoever_took_the_most() {
        let (mut w, who) = meet(&[|r| &r.starters.plant, |r| &r.starters.ancestor, |r| &r.starters.ancestor]);
        w.bodies[who[0]].ripe = 1.0;
        let plant = Item::Living(who[0]);
        let health = w.bodies[who[0]].health;
        // As much each, so the lower id gets the seeds.
        let deeds = vec![bite(&mut w, who[1], plant, 1e4), bite(&mut w, who[2], plant, 1e4)];
        w.settle(deeds);
        let plant = &w.bodies[who[0]];
        assert_eq!((plant.ripe, plant.health, plant.carrier), (0.0, health, Some(w.link(who[1]))));
        close(w.bodies[who[1]].eaten[Source::Fruit as usize], w.bodies[who[2]].eaten[Source::Fruit as usize]);
        assert!(w.bodies[who[1]].eaten[Source::Fruit as usize] > 0.0);
    }

    #[test]
    fn threads_leave_the_flesh_to_share_and_only_they_take_wood() {
        let (w, who) = meet(&[|r| &r.starters.plant]);
        let mut body = Remains::new(1, &w.bodies[who[0]], &w.rules);
        (body.woody, body.energy) = (0.4, 7.0);
        let (health, worth) = (body.health, body.build_cost * body.left() + body.energy);
        let blank = Claim {
            who: 0,
            target: Item::Dead(0),
            how: How::Bite,
            wants: health,
            wood: 0.0,
            strength: 1.0,
            hurt: 0.0,
            effort: 0.0,
            kept: 1.0,
            feeds: 0.0,
            source: Source::Remains,
            taken: 0.0,
        };
        let mut claims = [blank, Claim { how: How::Decompose, wood: health * 0.1, ..blank }];
        share_remains(&mut body, &mut claims);
        close(body.health, health * 0.3); // all of the flesh and a quarter of the wood are gone
        close(body.woody, 1.0);
        close(claims[0].taken + claims[1].taken + body.build_cost * body.left() + body.energy, worth);
        close(claims[0].taken * 4.0, claims[1].taken * 3.0);
    }

    #[test]
    fn soakers_take_as_much_together_as_in_turn() {
        let (mut w, who) = meet(&[|r| &r.starters.soaker, |r| &r.starters.soaker]);
        let tile = w.tile(200.0, 200.0);
        w.terrain.broth[tile] = 10.0;
        let soak = |who, share| Deed { who, what: What::Soak { tile, share } };
        let got = w.share_broth(&[soak(who[0], 0.1), soak(who[1], 0.3)]);
        close(got[0].1 + got[1].1, 10.0 * (1.0 - 0.9 * 0.7));
        close(got[0].1 * 3.0, got[1].1);
        close(w.terrain.broth[tile], 10.0 * 0.9 * 0.7);
    }

    #[test]
    fn a_child_is_fed_by_both_parents_but_never_too_full() {
        let (mut w, who) = meet(&[|r| &r.starters.ancestor, |r| &r.starters.ancestor, |r| &r.starters.ancestor]);
        let full = w.bodies[who[0]].form.build_cost * w.rules.creatures.full_child;
        w.bodies[who[0]].energy = full - 0.5;
        let before = w.bodies[who[1]].energy;
        let feed = |who, ticks| Deed { who, what: What::Feed { child: 0, ticks } };
        w.settle(vec![feed(who[1], 1000), feed(who[2], 1000)]);
        let paid = [1, 2].map(|k| before - w.bodies[who[k]].energy);
        close(paid[0] + paid[1], 0.5);
        close(paid[0], paid[1]);
        close(w.bodies[who[0]].energy, full - 0.5 + 0.5 * w.rules.creatures.feed_kept);
    }

    #[test]
    fn a_parent_is_no_attacker_of_its_own_young() {
        let (mut w, who) = meet(&[|r| &r.starters.ancestor, |r| &r.starters.ancestor, |r| &r.starters.hunter]);
        let (parent, child, hunter) = (who[0], who[1], who[2]);
        let links = [w.link(parent), w.link(child), w.link(hunter)];
        w.bodies[parent].young.push(links[1]);
        for (by, found) in [(links[0], None), (links[2], Some(links[2]))] {
            w.bodies[child].bitten_by = Some(by);
            w.look_around();
            assert_eq!(w.latest_attacker(&w.bodies[parent], parent), found);
        }
    }

    #[test]
    fn two_seeds_dont_sprout_on_one_spot() {
        let sprouted = |spacing: f64| {
            let (mut w, who) = meet(&[(|r| &r.starters.plant) as Kin; 12]);
            let dry = (0..w.terrain.depth.len()).find(|t| w.terrain.depth[*t] == 0.0 && w.terrain.rock[*t] == 0.0).expect("land");
            for i in &who {
                let mut c = w.bodies[*i].clone();
                // They stand far from where all their seeds are carried.
                (c.energy, c.next_breeding, c.design.spacing) = (c.form.build_cost * 9.0, 0, spacing);
                w.bodies[*i] = c;
            }
            let mut plans: Vec<Plan> = who.iter().map(|i| w.plan_child(*i)).collect();
            let (x, y) = (0..40_000)
                .map(|n| ((n % 200) as f64 * 2.0 + 1.0, (n / 200) as f64 * 2.0 + 1.0))
                .find(|(x, y)| w.tile(*x, *y) == dry)
                .expect("a place on that tile");
            for (n, plan) in plans.iter_mut().enumerate() {
                (plan.spot, plan.mate) = (Some((x + n as f64 * 0.01, y, 0.0)), None);
            }
            let children = w.bear(plans);
            assert_eq!(w.bodies[children[0]].parentage, [w.bodies[who[0]].id]); // the lower id goes first
            children.len()
        };
        assert_eq!(sprouted(5.0), 1);
        assert_eq!(sprouted(1e-6), 12);
    }

    #[test]
    fn whoever_loses_its_mate_breeds_alone() {
        let (mut w, who) = meet(&[|r| &r.starters.ancestor, |r| &r.starters.ancestor, |r| &r.starters.ancestor]);
        for i in &who {
            let c = &mut w.bodies[*i];
            (c.energy, c.next_breeding) = (c.form.build_cost * 9.0, 0);
        }
        let mut plans: Vec<Plan> = [0, 1].iter().map(|k| w.plan_child(who[*k])).collect();
        plans.iter_mut().for_each(|plan| plan.mate = Some(who[2]));
        let children = w.bear(plans);
        let ids: Vec<u64> = who.iter().map(|i| w.bodies[*i].id).collect();
        let parents: Vec<&[u64]> = children.iter().map(|c| &w.bodies[*c].parentage[..]).collect();
        assert_eq!(parents, [&[ids[0], ids[2]][..], &[ids[1]]]);
    }

    #[test]
    fn a_wound_is_forgotten_as_soon_as_in_turns() {
        let (mut w, who) = meet(&[|r| &r.starters.ancestor, |r| &r.starters.ancestor, |r| &r.starters.hunter]);
        let (child, hunter) = (w.link(who[1]), w.link(who[2]));
        w.bodies[who[0]].young.push(child);
        for late in [0, 1] {
            let c = &mut w.bodies[who[1]];
            c.age = 5000;
            (c.bitten_by, c.bitten_at) = (Some(hunter), c.age - w.rules.creatures.attack_memory as i64 - late);
            w.look_around();
            assert_eq!(w.latest_attacker(&w.bodies[who[0]], who[0]), (late == 0).then_some(hunter));
        }
    }

    #[test]
    fn a_mask_hides_even_from_family() {
        let (mut w, who) = meet(&[|r| &r.starters.ancestor, |r| &r.starters.ancestor]);
        let parent = w.link(who[1]);
        w.bodies[who[0]].parents.push(parent);
        w.bodies[who[1]].x += w.rules.world.care_range * 0.5;
        let nearness = |w: &mut World| {
            w.look_around();
            w.feel_kin(&mut w.bodies[who[0]].clone(), who[0])[5]
        };
        close(nearness(&mut w), 0.5);
        w.bodies[who[1]].form.vitals.masked = 0.2;
        close(nearness(&mut w), 1.0 - 0.5 / 0.8);
    }

    #[test]
    fn bitter_prey_is_stung_less() {
        let harm = |bitter: f64| {
            let (mut w, who) = meet(&[|r| &r.starters.hunter, |r| &r.starters.fish]);
            let v = &mut w.bodies[who[0]].form;
            (v.vitals.sting, v.vitals.fussy, v.layout.stings) = (0.01, 0.5, vec![[0.0, 0.0, 1.0, 0.0]]);
            w.bodies[who[1]].form.vitals.bitter = bitter;
            let before = w.bodies[who[1]].health;
            w.settle(vec![Deed { who: who[0], what: What::Sting { target: Item::Living(who[1]) } }]);
            before - w.bodies[who[1]].health
        };
        assert!(harm(0.0) > 0.0);
        close(harm(0.0) * 0.6, harm(0.8));
    }

    #[test]
    fn seeds_fall_beside_whatever_carried_them() {
        let (mut w, who) = meet(&[|r| &r.starters.plant, |r| &r.starters.ancestor]);
        let land = |w: &World, x: f64, y: f64| w.terrain.depth[w.tile(x, y)] == 0.0;
        let mut spots = (0..1600).map(|n| ((n % 40) as f64 * 10.0 + 5.0, (n / 40) as f64 * 10.0 + 5.0));
        let (x, y) = spots
            .find(|(x, y)| [-9.0, 0.0, 9.0].iter().all(|dx| [-9.0, 0.0, 9.0].iter().all(|dy| land(&w, x + dx, y + dy))))
            .expect("some land");
        for i in &who {
            (w.bodies[*i].x, w.bodies[*i].y) = (x, y);
        }
        let carrier = w.link(who[1]);
        let c = &mut w.bodies[who[0]];
        (c.carrier, c.carried_at, c.design.spacing) = (Some(carrier), c.age, 1e-3);
        let plan = w.plan_child(who[0]);
        let far = w.bodies[who[1]].form.radius;
        let way = w.dice_of(w.bodies[who[0]].id, Purpose::Breeding).between(0.0, TAU);
        let (at_x, at_y, throw) = plan.spot.expect("room for a seed");
        close(at_x, x + cos(way) * far);
        close(at_y, y + sin(way) * far);
        assert_eq!(throw, 0.0);
    }
}
