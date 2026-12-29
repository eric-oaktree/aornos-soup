//! A creature as it lives, and what is left of it afterwards.
use crate::body::Vitals;
use crate::creature::{entangles, Design, Form, Spot};
use crate::genome::Dna;
use crate::maths::{cos, hypot, pow, sin, wrap};
use crate::nerves::Memory;
use crate::rules::Rules;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

/// How something makes its living.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    Plant,
    /// Lives mainly on light, but eats too.
    Mixed,
    Grazer,
    Hunter,
    Scavenger,
    Soaker,
    Fruiter,
}

impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Role::Plant => "plant",
            Role::Mixed => "mixed",
            Role::Grazer => "grazer",
            Role::Hunter => "hunter",
            Role::Scavenger => "scavenger",
            Role::Soaker => "soaker",
            Role::Fruiter => "fruiter",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        ROLES.into_iter().chain([Role::Mixed]).find(|role| role.name() == name)
    }

    pub fn lives_on_light(self) -> bool {
        matches!(self, Role::Plant | Role::Mixed)
    }
}

/// What energy comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Light,
    Plants,
    Fruit,
    Animals,
    Remains,
    Broth,
}
/// What lives mainly on each.
const ROLES: [Role; 6] = [Role::Plant, Role::Grazer, Role::Fruiter, Role::Hunter, Role::Scavenger, Role::Soaker];

/// Another creature, which may be gone by now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    /// Where it is kept, which something else may be by now.
    pub slot: usize,
    pub id: u64,
}

/// Something that a creature remembers seeing, which may be gone by now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mark {
    Living(Link),
    /// The id of some remains.
    Dead(u64),
}

/// What the living and the dead have in common, for whoever sees, smells or bites them.
pub trait Thing {
    fn at(&self) -> (f64, f64);
    fn radius(&self) -> f64;
    fn hue(&self) -> f64;
    fn color(&self) -> usize;
    fn is_plant(&self) -> bool;
    fn is_dead(&self) -> bool;
    /// Whether there is anything to it still.
    fn alive(&self) -> bool;
    fn mass(&self) -> f64;
    /// The share of its tissue that is stem and not flesh.
    fn green(&self) -> f64;
    fn woody(&self) -> f64;
    /// The share of what grows above ground that is still there.
    fn above(&self) -> f64 {
        1.0
    }
    fn bitter(&self) -> f64 {
        0.0
    }
    /// How well it could digest flesh. No living thing does so as well as the dead, so nothing takes them for family.
    fn digests_flesh(&self) -> f64 {
        9.0
    }
    fn moving(&self, _: &Rules) -> bool {
        false
    }
    /// Whether it has fruit worth picking.
    fn fruiting(&self, _: &Rules) -> bool {
        false
    }
    /// Whether this is the body of something that the eater or its close kin hunted down.
    fn killed_by(&self, _: &Creature) -> bool {
        false
    }
    fn dazzles(&self) -> bool {
        false
    }
    fn calling(&self) -> bool {
        false
    }
    fn visible(&self, _: &Rules) -> f64 {
        1.0
    }
    /// How far off it can be heard, compared with an ordinary noise.
    fn loudness(&self, _: &Rules) -> f64 {
        0.0
    }
    fn stripped(&self, _: &Rules) -> bool {
        false
    }
    fn tiny(&self) -> f64 {
        0.0
    }
    /// (share of the leaves in reach that is left, share of the body that is leaf), for a living plant.
    fn leaves(&self) -> (f64, f64) {
        (0.0, 0.0)
    }
    /// (leafy scent, flesh scent) that reaches a nose, for `near` from 0 at its limit to 1 up close.
    fn scent(&self, near: f64, rules: &Rules) -> (f64, f64);
}

#[derive(Clone, Debug)]
pub struct Creature {
    pub id: u64,
    pub design: Box<Design>,
    pub form: Box<Form>,
    pub memory: Memory,
    /// The name of its kind.
    pub species: Arc<str>,
    pub x: f64,
    pub y: f64,
    /// In degrees.
    pub facing: f64,
    pub generation: i64,
    pub age: i64,
    pub children: i64,
    /// All it has ever earned from each `Source`.
    pub eaten: [f64; 6],
    /// The share of its body that has been eaten and not healed.
    pub lost: f64,
    /// Whether it or any ancestor had leaves.
    pub leafy_line: bool,
    /// Whether its next child gets the first leaf, once it can afford one.
    pub first_leaf: bool,
    /// Rooted in the ground, so part of it is out of reach.
    pub held: bool,
    /// Feeding by reflex, so not drifting.
    pub clinging: bool,
    /// Its parent's role.
    pub habit: Option<Role>,
    /// The age at which it may next grow.
    pub grows_at: i64,
    pub dormant: bool,
    /// The share of its usual pace that it is living at, less when dormant.
    pub activity: f64,
    /// Its age when it next decides whether to go dormant or wake, and what it had when it last did.
    pub rest_until: i64,
    pub energy_then: f64,
    /// All it had ever earned by the last look, and what it earns per tick, over a few ticks and over many.
    pub earned: f64,
    pub income: f64,
    pub usual_income: f64,
    /// Its age when it last moved.
    pub last_moved: i64,
    pub water: f64,
    pub last_smell: f64,
    /// What a rooted plant has left of its prey to use as fertilizer, in energy.
    pub fed: f64,
    /// How hard its life has lately been, 0 to 1, and the hardest it has been since its last child.
    pub strain: f64,
    pub ordeal: f64,
    /// How fast it is moving under its own power.
    pub pace: f64,
    pub calling: bool,
    pub clicking: bool,
    pub choking: f64,
    /// The pain it still feels, 0 to 1.
    pub ache: f64,
    /// The ids of its parents: none for the first of a kind, one if cloned, or two.
    pub parentage: Vec<u64>,
    /// Those it still recognizes.
    pub parents: Vec<Link>,
    pub young: Vec<Link>,
    pub bitten_by: Option<Link>,
    /// Its age when last bitten.
    pub bitten_at: i64,
    pub health: f64,
    pub last_health: f64,
    pub energy: f64,
    pub lifespan: f64,
    pub next_breeding: i64,
    /// Health it loses per tick to wounds, and to venom.
    pub bleeding: f64,
    pub venom: f64,
    /// The share of its speed that whatever bit it is holding back.
    pub seized: f64,
    /// The ids of what bit it last, and of the parents of that.
    pub wounded_by: Vec<u64>,
    /// How much more it takes to live here, where its own kind has been for too long.
    pub worn: f64,
    /// The energy in its fruit.
    pub ripe: f64,
    /// What last ate some, and carries the seeds, and its age when that was.
    pub carrier: Option<Link>,
    pub carried_at: i64,
    /// Degrees that it still has to turn to finish a tumble.
    pub reeling: f64,
    /// The still and the moving thing that it is after, each with its age when it last saw it.
    pub minding: [(Option<Mark>, i64); 2],
    /// Still things that it found to be no use as food, each with its age when it forgets that.
    pub bored: Vec<(Mark, i64)>,
}

/// Python's `max(0.0, min(1.0, v))`.
fn share(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

impl Creature {
    /// A newborn starts at its birth size and has to grow. Anything else has `size`, a share of its full weight.
    pub fn new(id: u64, dna: Dna, size: Option<f64>, rules: &Rules) -> Self {
        let design = Box::new(Design::new(dna, rules));
        let form = Box::new(Form::new(&design, size.unwrap_or(design.traits.birth_size), rules));
        let mut c = Creature {
            id,
            memory: Memory::default(),
            species: "".into(),
            x: 0.0,
            y: 0.0,
            facing: 0.0,
            generation: 0,
            age: 0,
            children: 0,
            eaten: [0.0; 6],
            lost: 0.0,
            leafy_line: false,
            first_leaf: false,
            held: false,
            clinging: false,
            habit: None,
            grows_at: 0,
            dormant: false,
            activity: 1.0,
            rest_until: 0,
            energy_then: 0.0,
            earned: 0.0,
            income: 0.0,
            usual_income: 0.0,
            last_moved: -(rules.creatures.motion_memory as i64),
            water: form.vitals.tank,
            last_smell: 0.0,
            fed: 0.0,
            strain: 0.0,
            ordeal: 0.0,
            pace: 0.0,
            calling: false,
            clicking: false,
            choking: 0.0,
            ache: 0.0,
            parentage: vec![],
            parents: vec![],
            young: vec![],
            bitten_by: None,
            bitten_at: 0,
            health: form.vitals.health,
            last_health: form.vitals.health,
            energy: form.build_cost,
            lifespan: design.longevity,
            next_breeding: 0,
            bleeding: 0.0,
            venom: 0.0,
            seized: 0.0,
            wounded_by: vec![],
            worn: 0.0,
            ripe: 0.0,
            carrier: None,
            carried_at: 0,
            reeling: 0.0,
            minding: [(None, 0); 2],
            bored: vec![],
            design,
            form,
        };
        if size.is_none() {
            c.grows_at = c.next_growth(rules);
        }
        c
    }

    pub fn vitals(&self) -> &Vitals {
        &self.form.vitals
    }

    pub fn grown(&self) -> bool {
        self.form.size == 1.0
    }

    fn next_growth(&self, rules: &Rules) -> i64 {
        let r = &rules.creatures;
        let wait = self.design.longevity * r.childhood / r.growth_steps * (1.0 - r.speck_haste * self.design.tiny);
        self.age + (wait as i64).max(1)
    }

    /// Grow a step, if it is time and there is energy for it. Wounds and thirst grow in proportion.
    pub fn grow_up(&mut self, rules: &Rules) {
        if self.grown() || self.age < self.grows_at {
            return;
        }
        let r = &rules.creatures;
        let step = (1.0 - self.design.traits.birth_size) / (r.growth_steps - 1.0);
        let mut size = self.form.size + step;
        if size > 1.0 - step / 2.0 {
            size = 1.0; // adding up steps leaves it a hair off
        }
        let cost = self.design.adult_cost * size;
        let price = cost - self.form.build_cost;
        if self.energy < price + cost * r.grow_reserve {
            return;
        }
        let (fit, wet) = (self.health / self.vitals().health, self.water / self.vitals().tank);
        *self.form = Form::new(&self.design, size, rules);
        self.energy -= price;
        self.health = fit * self.vitals().health;
        self.last_health = self.health;
        self.water = wet * self.vitals().tank;
        self.grows_at = self.next_growth(rules);
    }

    /// What it has actually lived on. Until it has earned enough to tell, it is what its parent was, and with no parent, what it is
    /// built for.
    pub fn role(&self, rules: &Rules) -> Role {
        let earned: f64 = self.eaten.iter().sum();
        if earned >= self.design.adult_cost * rules.creatures.proven {
            let mut main = 0;
            for source in 1..self.eaten.len() {
                if self.eaten[source] > self.eaten[main] {
                    main = source;
                }
            }
            let mixed = main == Source::Light as usize && self.eaten[main] < earned * (1.0 - rules.creatures.mixed);
            return if mixed { Role::Mixed } else { ROLES[main] };
        }
        let v = self.vitals();
        match self.habit {
            Some(habit) => habit,
            None if self.form.is_plant => Role::Plant,
            None if v.bite == 0.0 && v.filter > 0.0 => Role::Soaker,
            None if v.bite == 0.0 && v.sting > 0.0 => Role::Hunter,
            None if v.bite == 0.0 && v.threads > 0.0 => Role::Scavenger,
            None if v.bite == 0.0 => Role::Soaker,
            None if v.digest_flesh > v.digest_leaf => Role::Hunter,
            None => Role::Grazer,
        }
    }

    /// The share of its leaves that is left, buds included. They are what gets eaten first, and what grows back last.
    pub fn foliage(&self, rules: &Rules) -> f64 {
        let buds = rules.creatures.buds;
        if self.vitals().leafage > 0.0 {
            buds + (1.0 - buds) * self.leaves().0
        } else {
            0.0
        }
    }

    /// Whether they are parent and child, or share a parent.
    pub fn close_kin(&self, other: &Creature) -> bool {
        other.parentage.contains(&self.id)
            || self.parentage.contains(&other.id)
            || other.parentage.iter().any(|p| self.parentage.contains(p))
    }

    /// How readily it bites something that may taste bitter, 0 to 1. It can't tell poison from bluff.
    pub fn willing(&self, other: &dyn Thing) -> f64 {
        1.0 - self.vitals().fussy * other.bitter()
    }

    pub fn earn(&mut self, amount: f64, source: Source) {
        self.eaten[source as usize] += amount;
        self.energy = (self.energy + amount).min(self.form.build_cost * self.design.traits.energy_store);
    }

    /// How heavy it is with fat, compared with its bare weight.
    fn load(&self, rules: &Rules) -> f64 {
        1.0 + rules.creatures.fat_weight * (self.energy / self.form.build_cost - rules.metabolism.store).max(0.0)
    }

    /// Go dormant, or stay so, for this many ticks at most.
    fn sleep(&mut self, rules: &Rules) {
        self.dormant = true;
        self.activity = 1.0 - rules.metabolism.deepest * self.design.traits.dormancy;
        self.rest_until = self.age + rules.world.spell as i64;
        self.pace = 0.0;
        (self.calling, self.clicking, self.clinging) = (false, false, false);
    }

    /// Live as usual, for a while at least unless something is badly wrong.
    fn wake(&mut self, rules: &Rules) {
        self.dormant = false;
        self.activity = 1.0;
        self.rest_until = self.age + rules.world.watch as i64;
        self.energy_then = self.energy;
        self.last_health = self.health; // so old wounds don't hurt afresh
    }

    /// Go dormant when things are going badly, and wake now and then to see whether they still are. A bite always wakes it.
    pub fn rest(&mut self, ticks: i64, rules: &Rules) {
        let r = &rules.world;
        let bitten = self.bitten_by.is_some() && self.age - self.bitten_at <= ticks;
        let stressed = self.choking > r.stifled || self.water < self.vitals().tank * r.parched;
        if self.dormant {
            self.lifespan += (1.0 - self.activity) * ticks as f64; // time spent dormant hardly ages it
            if bitten || self.energy > self.form.build_cost * r.wake_at && !stressed {
                self.wake(rules);
            } else if self.age >= self.rest_until {
                if stressed {
                    self.sleep(rules);
                } else {
                    self.wake(rules);
                }
            }
        } else if bitten {
        } else if stressed {
            self.sleep(rules);
        } else if self.age >= self.rest_until {
            if self.energy < self.form.build_cost * r.dormant_at && self.energy < self.energy_then {
                self.sleep(rules);
            } else {
                self.wake(rules);
            }
        }
    }

    pub fn heal(&mut self, ticks: i64, rules: &Rules) {
        let (r, full) = (&rules.world, self.vitals().health);
        if self.health < full && self.energy > self.form.build_cost * r.heal_reserve {
            let vigor = if self.form.is_plant { 1.0 } else { self.vigor(rules) };
            let rate = full * r.heal_rate * vigor * self.design.traits.metabolic_pace * self.activity * ticks as f64;
            let healed = rate.min(full - self.health);
            self.health += healed;
            self.lost = (self.lost - healed / full).max(0.0);
            self.energy -= healed / full * self.form.build_cost;
        }
    }

    /// Fastest it can go here: legs on land, fins in water, a mix in the shallows.
    pub fn top_speed(&self, depth: f64, rock: f64, rules: &Rules) -> f64 {
        let v = self.vitals();
        let land = v.speed * if rock > 0.0 { 0.2 + 0.8 * v.grip } else { 1.0 };
        let wet = (depth * 2.0).min(1.0);
        rules.creatures.all_speed * (land * (1.0 - wet) + v.swim * wet) / self.load(rules)
    }

    /// How well it breathes here, 0 to 1. In the shallows it can still reach the air.
    pub fn breath(&self, depth: f64) -> f64 {
        let wet = (depth * 2.0).min(1.0);
        self.vitals().breathe_air * (1.0 - wet) + self.vitals().breathe_water * wet
    }

    /// How badly off it is right now, 0 to 1: starving, parched, stifled or wounded, whichever is worst.
    pub fn hardship(&self, rules: &Rules) -> f64 {
        let hungry = 1.0 - self.energy / (self.form.build_cost * rules.creatures.hungry);
        let parched = 1.0 - 2.0 * self.water / self.vitals().tank;
        share(hungry.max(parched).max(self.choking).max(1.0 - self.health / self.vitals().health))
    }

    /// Turn to face a direction, in degrees, and go forward.
    pub fn go(&mut self, direction: f64, distance: f64, rules: &Rules) {
        self.facing = wrap(direction, 360.0);
        let way = direction.to_radians();
        self.x += cos(way) * distance;
        self.y += sin(way) * distance;
        self.energy -= distance * self.vitals().mass * self.load(rules) * self.design.traits.muscle_power * rules.creatures.move_cost;
    }

    /// Family is a similar color, build and diet. Color alone is too easy to fake.
    pub fn looks_like(&self, other: &dyn Thing, rules: &Rules) -> bool {
        if self.form.is_plant != other.is_plant() || (self.vitals().digest_flesh - other.digests_flesh()).abs() > rules.creatures.kin_diet {
            return false;
        }
        let gap = (self.design.hue - other.hue()).abs();
        gap.min(1.0 - gap) < rules.creatures.kin_hue
    }

    /// How big something is, compared with the biggest that it can tackle.
    fn match_for(&self, other: &dyn Thing, rules: &Rules) -> f64 {
        other.mass() / (self.vitals().mass * (1.0 + rules.creatures.spike_reach * self.vitals().attack))
    }

    /// How much of its bite tells, 0 to 1. Big animals are hard for small ones to hurt. Plants can be nibbled at any size, and the dead
    /// don't resist.
    pub fn hold(&self, other: &dyn Thing, rules: &Rules) -> f64 {
        if other.is_plant() || other.is_dead() {
            return 1.0;
        }
        let size = self.match_for(other, rules);
        if size <= 1.0 {
            return 1.0;
        }
        let leafy = other.green();
        leafy + (1.0 - leafy) * pow(size, -rules.creatures.big_guard)
    }

    /// How well its jaws bite into something, compared with leaves. Broad ones hardly hurt live flesh, unless it is a soft speck.
    pub fn cuts(&self, other: &dyn Thing, rules: &Rules) -> f64 {
        if other.is_plant() || other.is_dead() {
            return 1.0;
        }
        let r = &rules.creatures;
        let sharp = r.blunt + (r.keen - r.blunt) * self.vitals().flesh_jaws;
        sharp.max(sharp + (1.0 - sharp) * other.tiny().max(other.green()))
    }

    /// Whether it is so full that it would waste most of a kill.
    pub fn sated(&self, rules: &Rules) -> bool {
        self.energy >= self.form.build_cost * self.design.traits.energy_store * rules.creatures.sated
    }

    /// Whether it leaves live prey alone for now, being full. It may still graze, or pick at the dead.
    pub fn spares(&self, other: &dyn Thing, rules: &Rules) -> bool {
        self.sated(rules) && !other.is_plant() && !other.is_dead()
    }

    /// The share of its speed and healing that age has left it.
    pub fn vigor(&self, rules: &Rules) -> f64 {
        let r = &rules.creatures;
        1.0 - r.frail * ((self.age as f64 / self.lifespan - r.prime).max(0.0) / (1.0 - r.prime)).min(1.0)
    }

    /// The share of its speed that it has left, when something may have it in its jaws.
    pub fn freedom(&self, rules: &Rules) -> f64 {
        let held = self.seized != 0.0 && (self.age - self.bitten_at) as f64 <= rules.creatures.seized_for;
        if held {
            1.0 - self.seized
        } else {
            1.0
        }
    }

    /// How much of a bite tells, 0 to 1, for a mouth that waits for its prey to touch it. Bigger prey tears loose.
    pub fn grip_on(&self, other: &dyn Thing, rules: &Rules) -> f64 {
        if other.is_plant() || other.is_dead() {
            return 1.0;
        }
        let (r, v) = (&rules.creatures, self.vitals());
        let size = other.mass() / (v.mass * (1.0 + r.spike_reach * v.attack) * r.mouthful);
        if size <= 1.0 {
            1.0
        } else {
            pow(size, -r.slips)
        }
    }

    pub fn protection(&self, rules: &Rules) -> f64 {
        self.vitals().armor + self.vitals().scales * rules.creatures.scale_armor + self.vitals().guards
    }

    /// How much poison it can take without harm.
    pub(crate) fn proof(&self, rules: &Rules) -> f64 {
        self.vitals().poison + rules.creatures.antidote * self.vitals().antidote
    }

    /// Damage per tick. Spikes help, but it takes a mouth to eat.
    pub(crate) fn bite_damage(&self, other: &dyn Thing, protection: f64, rules: &Rules) -> f64 {
        let (r, v) = (&rules.creatures, self.vitals());
        if v.bite == 0.0 {
            return 0.0;
        }
        let strength = v.bite * r.bite_strength + (v.attack + v.scratches) * r.spike_strength;
        strength / (1.0 + protection) * self.hold(other, rules) * self.cuts(other, rules)
    }

    /// The share of something's energy that it could keep.
    pub fn digestion(&self, other: &dyn Thing, rules: &Rules) -> f64 {
        if other.fruiting(rules) {
            return self.gut_keeps(rules.creatures.fruit_kept, rules);
        }
        if other.above() < 0.01 {
            return 0.0; // eaten to the ground
        }
        let (r, v) = (&rules.creatures, self.vitals());
        // A plant's stem and roots are plant food too, not flesh.
        let leafy = if other.is_plant() { 1.0 } else { other.green() };
        let mut gut = 1.0 - r.leafy_gut * v.leafiness;
        if !other.is_plant() || other.is_dead() {
            gut *= 1.0 - other.woody(); // nothing with a mouth digests wood
            if other.woody() > r.bare_wood {
                return 0.0;
            }
        } else {
            let (left, leafage) = other.leaves();
            if left == 0.0 {
                // The leaves went first, and have no wood in them.
                gut *= (r.stem_food + (1.0 - r.stem_food) * other.tiny()) * (1.0 - other.woody() / (1.0 - leafage)).max(0.0);
            }
        }
        gut *= 1.0 - r.tolerant_gut * v.tolerant_gut;
        gut * (v.digest_leaf * leafy + v.digest_flesh * (1.0 - leafy))
    }

    /// What it keeps of food that an ordinary gut keeps `usual` of.
    pub fn gut_keeps(&self, usual: f64, rules: &Rules) -> f64 {
        let (r, v) = (&rules.creatures, self.vitals());
        usual * (1.0 - r.leafy_gut * v.leafiness) * (1.0 - r.tolerant_gut * v.tolerant_gut)
    }

    /// How much more it wants something than its use as food says. A hunter stays to finish what it killed.
    pub fn relish(&self, other: &dyn Thing, rules: &Rules) -> f64 {
        if other.killed_by(self) {
            1.0 + (rules.creatures.finishes - 1.0) * self.vitals().flesh_jaws
        } else {
            1.0
        }
    }

    /// The part of its energy that goes with this share of its whole body, when some of that may be gone already.
    pub(crate) fn stored_in(&self, share: f64) -> f64 {
        if share > 0.0 {
            (share / share.max(1.0 - self.lost)).min(1.0)
        } else {
            0.0
        }
    }

    /// The share of its jaws that touch something.
    pub fn mouthing(&self, spot: Spot, rules: &Rules) -> f64 {
        self.form.layout.mouthing(spot, self.facing, rules)
    }

    /// The share of its tentacles, and of its threads, that touch something.
    pub fn stings_on(&self, spot: Spot, rules: &Rules) -> f64 {
        entangles(&self.form.layout.stings, spot, self.facing, rules)
    }
    pub fn threads_on(&self, spot: Spot, rules: &Rules) -> f64 {
        entangles(&self.form.layout.threads, spot, self.facing, rules)
    }

    /// How many degrees it can turn in a tick. A big body takes longer to come about.
    pub fn agility(&self, rules: &Rules) -> f64 {
        rules.world.nimble / (1.0 + self.vitals().mass / rules.world.turn_mass)
    }

    /// Put some of its energy into fruit, if it has more than its body cost.
    pub fn ripen(&mut self, ticks: i64, rules: &Rules) {
        let (r, fruit) = (&rules.world, self.vitals().fruit);
        let room = fruit * rules.creatures.fruit_holds - self.ripe;
        let amount = (fruit * r.ripens * ticks as f64).min(room).min(self.energy - self.form.build_cost);
        if amount > 0.0 {
            self.energy -= amount;
            self.ripe += amount;
        }
    }

    /// How much of a sting tells, 0 to 1. Tentacles go off at whatever swims into them, but only small prey stays caught.
    pub fn snares(&self, other: &dyn Thing, protection: f64, rules: &Rules) -> f64 {
        if other.is_dead() {
            rules.creatures.scraps * (1.0 - other.woody())
        } else if other.is_plant() {
            0.0
        } else {
            self.grip_on(other, rules) / (1.0 + protection)
        }
    }

    pub fn sting_remains(&self, other: &mut Remains, strength: f64, rules: &Rules) -> f64 {
        let r = &rules.creatures;
        let picked = other.pick(self.vitals().sting * r.sting_strength * strength * r.scraps);
        other.rot(picked / other.full_health)
    }

    /// Sting and hold live prey, and take in what comes off it. Returns the energy that was in that.
    pub fn sting(&mut self, other: &mut Creature, link: Link, strength: f64, rules: &Rules) -> f64 {
        let r = &rules.creatures;
        let harm = self.vitals().sting * r.sting_strength * strength * self.snares(other, other.protection(rules), rules);
        let share = harm.min(other.health.max(0.0)) / other.vitals().health;
        let part = other.stored_in(share);
        other.health -= share * other.vitals().health;
        other.lost += share;
        self.mark(other, link);
        other.seized = r.stun * (self.vitals().mass / other.vitals().mass).min(1.0);
        let stored = other.energy * part;
        other.energy -= stored;
        self.health -= strength * (other.vitals().poison - self.proof(rules)).max(0.0) * r.poison_strength;
        other.form.build_cost * share + stored
    }

    /// Let something know what hurt it.
    fn mark(&self, other: &mut Creature, link: Link) {
        (other.bitten_by, other.bitten_at) = (Some(link), other.age);
        if !other.form.is_plant {
            other.wounded_by.clear();
            other.wounded_by.push(self.id);
            other.wounded_by.extend(&self.parentage);
        }
    }

    /// Take a bite of the dead, and return the energy in it.
    pub fn bite_remains(&mut self, other: &mut Remains, strength: f64, rules: &Rules) -> f64 {
        let damage = (self.bite_damage(other, 0.0, rules) * strength).min(other.health.max(0.0));
        let damage = other.pick(damage);
        let share = damage / other.full_health;
        let part = other.stored_in(share);
        other.health -= damage;
        other.lost += share;
        let stored = other.energy * part;
        other.energy -= stored;
        other.build_cost * share + stored
    }

    /// Take a bite. The share of health removed is the share of energy gained.
    pub fn bite(&mut self, other: &mut Creature, link: Link, strength: f64, rules: &Rules) -> f64 {
        let r = &rules.creatures;
        // What a rooted plant has underground is out of reach.
        let safe = if other.held { other.vitals().buried * other.vitals().health } else { 0.0 };
        let damage = (self.bite_damage(other, other.protection(rules), rules) * strength).min((other.health - safe).max(0.0));
        let share = damage / other.vitals().health;
        let part = other.stored_in(share);
        other.health -= damage;
        other.lost += share;
        self.mark(other, link);
        let jaws = self.vitals().flesh_jaws;
        if !other.form.is_plant {
            // A wound goes on doing harm, so that a hunter can let go and follow. It takes narrow jaws.
            other.bleeding += damage * jaws * r.bleeds * r.clots;
            let poison = (self.vitals().poison - other.proof(rules)).max(0.0);
            other.venom += poison * jaws * strength * r.venom * r.venom_fades / other.vitals().mass;
        }
        // What waits for its prey has a grip of its own.
        let waits = self.vitals().light > 0.0;
        other.seized = if waits { 0.0 } else { r.seize * jaws * (self.vitals().mass / other.vitals().mass).min(1.0) };
        let stored = other.energy * part;
        other.energy -= stored;
        // Being spiky hurts whoever is biting, and so does poison, unless the biter has as much itself or an antidote.
        self.health -= strength * (other.vitals().attack + other.vitals().pricks) * r.bite_strength / (1.0 + self.protection(rules));
        self.health -= strength * (other.vitals().poison - self.proof(rules)).max(0.0) * r.poison_strength;
        other.form.build_cost * share + stored
    }

    /// Lose health to old wounds and venom, as both wear off.
    pub fn suffer(&mut self, ticks: i64, rules: &Rules) {
        let r = &rules.creatures;
        self.health -= (self.bleeding + self.venom) * ticks as f64;
        self.bleeding *= pow(1.0 - r.clots, ticks as f64);
        self.venom *= pow(1.0 - r.venom_fades, ticks as f64);
        if self.bleeding + self.venom < self.vitals().health * r.wound_closed {
            (self.bleeding, self.venom) = (0.0, 0.0);
        }
    }

    /// Spend the energy to hit out for some ticks, without eating, and return how hard. Works without a mouth, but spikes help a lot.
    pub fn strike(&mut self, ticks: i64, rules: &Rules) -> f64 {
        let (strength, effort) = self.blow(ticks, rules);
        self.energy -= effort;
        strength
    }

    /// How hard it hits out for some ticks, and the energy that takes.
    pub fn blow(&self, ticks: i64, rules: &Rules) -> (f64, f64) {
        let (r, v, power) = (&rules.creatures, self.vitals(), self.design.traits.muscle_power);
        let strength = v.bite * r.bite_strength + (v.attack + v.scratches) * r.spike_strength + v.mass * power * r.ram_strength;
        (strength, v.mass * power * r.fight_cost * ticks as f64)
    }

    pub fn struck(&mut self, strength: f64, ticks: i64, rules: &Rules) {
        self.health -= strength / (1.0 + self.protection(rules)) * ticks as f64;
    }

    /// Pass some energy to a child, keeping enough to live on. Some is lost on the way.
    pub fn feed(&mut self, child: &mut Creature, ticks: i64, rules: &Rules) {
        let r = &rules.creatures;
        let room = child.form.build_cost * r.full_child - child.energy;
        let spare = self.energy - self.form.build_cost * r.feed_reserve;
        let amount = (self.energy * r.feed_rate * ticks as f64).min(spare).min(room);
        if amount > 0.0 {
            self.energy -= amount;
            child.energy += amount * r.feed_kept;
        }
    }

    /// How much it hurts, 0 to 1: by the health it just lost, and fading after.
    pub fn pain(&mut self, ticks: i64, rules: &Rules) -> f64 {
        let hurt = ((self.last_health - self.health).max(0.0) / self.vitals().health * 10.0).min(1.0);
        if self.age % (rules.world.twitch_every as i64) < ticks {
            // Until then it adds up, or slow harm such as drying out would hardly be felt.
            self.last_health = self.health;
            self.ache *= rules.world.ache;
        }
        self.ache = hurt.max(self.ache);
        self.ache
    }

    /// Whether it is earning more or less than it lately has, from -1 to 1.
    pub fn gaining(&mut self, ticks: i64, rules: &Rules) -> f64 {
        let (r, every) = (&rules.world, rules.world.twitch_every);
        if self.age % (every as i64) < ticks {
            let earned: f64 = self.eaten.iter().sum();
            let gained = earned - self.earned;
            self.earned = earned;
            self.income += (gained / every - self.income) * r.recent * every;
            self.usual_income += (gained / every - self.usual_income) * r.usual * every;
        }
        let both = self.income + self.usual_income;
        if both > 1e-9 {
            (self.income - self.usual_income) / both
        } else {
            0.0
        }
    }
}

/// How far off something can be heard, compared with an ordinary noise.
pub fn loudness(pace: f64, mass: f64, calling: bool, clicking: bool, rules: &Rules) -> f64 {
    let r = &rules.creatures;
    let steps = pace / r.noisy_pace * pow(mass / r.noisy_mass, 1.0 / 3.0); // creeping is quiet
    (steps + r.call_noise * calling as u8 as f64 + r.click_noise * clicking as u8 as f64).min(r.loudest)
}

impl Thing for Creature {
    fn at(&self) -> (f64, f64) {
        (self.x, self.y)
    }
    fn radius(&self) -> f64 {
        self.form.radius
    }
    fn hue(&self) -> f64 {
        self.design.hue
    }
    fn color(&self) -> usize {
        self.design.color
    }
    fn is_plant(&self) -> bool {
        self.form.is_plant
    }
    fn is_dead(&self) -> bool {
        false
    }
    fn alive(&self) -> bool {
        self.energy > 0.0 && self.health > 0.0
    }
    fn mass(&self) -> f64 {
        self.vitals().mass
    }
    fn green(&self) -> f64 {
        self.vitals().green
    }
    fn fruiting(&self, rules: &Rules) -> bool {
        self.ripe > rules.creatures.fruiting * rules.creatures.fruit_holds * self.vitals().fruit
    }
    fn woody(&self) -> f64 {
        self.vitals().woody
    }
    fn above(&self) -> f64 {
        let safe = if self.held { self.vitals().buried } else { 0.0 };
        (self.health / self.vitals().health - safe).max(0.0) / (1.0 - safe) // roots regrow the rest
    }
    fn bitter(&self) -> f64 {
        self.vitals().bitter
    }
    fn digests_flesh(&self) -> f64 {
        self.vitals().digest_flesh
    }
    fn moving(&self, rules: &Rules) -> bool {
        ((self.age - self.last_moved) as f64) < rules.creatures.motion_memory
    }
    fn dazzles(&self) -> bool {
        self.design.marking.is_some_and(|m| !m.camouflages())
    }
    fn calling(&self) -> bool {
        self.calling
    }
    fn visible(&self, rules: &Rules) -> f64 {
        let r = &rules.creatures;
        match self.design.marking {
            None => 1.0,
            Some(m) if !m.camouflages() => r.glare,
            _ if self.moving(rules) => r.blend_moving,
            _ => r.blend,
        }
    }
    fn loudness(&self, rules: &Rules) -> f64 {
        loudness(self.pace, self.vitals().mass, self.calling, self.clicking, rules)
    }
    /// Whether it is a plant that has too few leaves left to be worth staying at. Specks are eaten whole.
    fn stripped(&self, rules: &Rules) -> bool {
        self.form.is_plant && self.design.tiny < 0.5 && self.leaves().0 < rules.creatures.bare
    }
    fn tiny(&self) -> f64 {
        self.design.tiny
    }
    fn leaves(&self) -> (f64, f64) {
        let leafage = self.vitals().leafage;
        (if leafage > 0.0 { (1.0 - self.lost / leafage).max(0.0) } else { 0.0 }, leafage)
    }
    /// A foul smell counts against the rest. It carries far, but only drives off noses that are close. A plant smells of the leaves it
    /// has left, or noses would lead grazers back to those already stripped.
    fn scent(&self, near: f64, rules: &Rules) -> (f64, f64) {
        let (r, v) = (&rules.creatures, self.vitals());
        let mut strength = v.mass * near * (1.0 - v.masked) * (1.0 + r.scent_lure * v.lure + r.scent_stink * v.stink);
        strength *= 1.0 - r.foul * v.stink * near;
        if self.form.is_plant {
            let leaves = if self.lost != 0.0 && v.leafage > 0.0 { self.foliage(rules) } else { 1.0 };
            return (strength * leaves + r.fruit_scent * self.ripe * near, 0.0);
        }
        strength *= 1.0 + r.scent_blood * self.lost.min(1.0);
        (strength * v.lure, strength * (1.0 - v.lure))
    }
}

/// What is left of the dead: food that lies still, or drifts, until it is eaten or rots.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Remains {
    /// Its own, as its place changes.
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub facing: f64,
    pub radius: f64,
    pub color: usize,
    pub hue: f64,
    pub is_plant: bool,
    pub build_cost: f64,
    pub energy: f64,
    pub health: f64,
    pub lost: f64,
    pub full_health: f64,
    pub mass: f64,
    pub leafiness: f64,
    pub green: f64,
    pub woody: f64,
    /// Whatever killed it, for it is no scavenger that eats what it hunted down, nor is its family.
    pub hunters: Vec<u64>,
}

impl Remains {
    pub fn new(id: u64, c: &Creature, rules: &Rules) -> Self {
        let v = c.vitals();
        let hunted = c.health <= 0.0 && (c.age - c.bitten_at) as f64 <= rules.creatures.credit && !c.form.is_plant;
        Remains {
            id,
            x: c.x,
            y: c.y,
            facing: c.facing,
            radius: c.form.radius,
            color: c.design.color,
            hue: c.design.hue,
            is_plant: c.form.is_plant,
            build_cost: c.form.build_cost,
            energy: c.energy.max(0.0),
            health: v.health * (1.0 - c.lost).max(0.0),
            lost: c.lost,
            full_health: v.health,
            mass: v.mass,
            leafiness: v.leafiness,
            green: v.green,
            woody: v.woody,
            hunters: if hunted { c.wounded_by.clone() } else { vec![] },
        }
    }

    /// Whether it is the kill of this eater, or of its parent, child, brother or sister.
    pub fn hunted_by(&self, eater: &Creature) -> bool {
        self.hunters.contains(&eater.id) || eater.parentage.iter().any(|p| self.hunters.contains(p))
    }

    pub fn left(&self) -> f64 {
        (self.health / self.full_health).max(0.0)
    }

    /// Pile another body onto this one. What has already gone from either is left out, so the pile starts whole.
    pub fn add(&mut self, other: &Remains, rules: &Rules) {
        let both = self.health + other.health;
        let leafy = |r: &Remains| if r.is_plant { 1.0 } else { r.green };
        let (mine, theirs) = (self.mass * self.left(), other.mass * other.left());
        let weight = if mine + theirs != 0.0 { mine + theirs } else { 1.0 };
        self.woody = (self.woody * mine + other.woody * theirs) / weight;
        self.build_cost = self.build_cost * self.left() + other.build_cost * other.left();
        self.leafiness = (leafy(self) * self.health + leafy(other) * other.health) / both;
        self.green = self.leafiness;
        self.mass = mine + theirs;
        self.is_plant = self.is_plant && other.is_plant;
        self.radius = hypot(self.radius, other.radius).min(rules.creatures.max_heap);
        self.energy += other.energy;
        (self.health, self.full_health) = (both, both);
    }

    /// Lose a share of the whole body, and return the energy that was in it.
    pub fn rot(&mut self, most: f64) -> f64 {
        let share = most.min(self.health / self.full_health);
        let part = self.stored_in(share);
        let rotted = self.build_cost * share + self.energy * part;
        // A rounding error left over from the last of it would be a body with next to nothing in it that never quite goes away.
        self.health = if part < 1.0 { (self.health - self.full_health * share).max(0.0) } else { 0.0 };
        self.energy *= 1.0 - part;
        rotted
    }

    /// The part of its energy that goes with this share of the whole body, when some of that is gone already.
    pub(crate) fn stored_in(&self, share: f64) -> f64 {
        let left = self.left();
        if left != 0.0 {
            (share / left).min(1.0)
        } else {
            1.0
        }
    }

    /// Take the flesh out of a bite this big and leave the wood, which makes up more of what is left. Returns how much came off.
    fn pick(&mut self, damage: f64) -> f64 {
        let picked = damage * (1.0 - self.woody);
        if self.woody != 0.0 && self.health > picked {
            self.woody = (self.woody * self.health / (self.health - picked)).min(1.0);
        }
        picked
    }
}

impl Thing for Remains {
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
        true
    }
    fn alive(&self) -> bool {
        self.health > 0.0
    }
    fn mass(&self) -> f64 {
        self.mass
    }
    fn green(&self) -> f64 {
        self.green
    }
    fn killed_by(&self, eater: &Creature) -> bool {
        self.hunted_by(eater)
    }
    fn woody(&self) -> f64 {
        self.woody
    }
    fn scent(&self, near: f64, _: &Rules) -> (f64, f64) {
        let strength = self.mass * near;
        if self.is_plant {
            (strength, 0.0)
        } else {
            (0.0, strength)
        }
    }
}
