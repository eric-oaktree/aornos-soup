//! How healthy a world is: whether animals and hunters last, nothing takes over, and new parts and senses find a use.
//!
//! The same limits judge one world for its page and whole sets of worlds when the rules change.
use crate::body::Kind;
use crate::living::{Creature, Role};
use crate::world::World;

/// Grazers and fruit eaters, on average, that count as animals having taken hold.
pub const ANIMALS: i64 = 20;
/// Hunters alive at once that count as a population.
pub const HUNTERS: i64 = 5;
/// Share of the time that there have to be that many.
pub const LASTING: f64 = 0.9;
/// Share of all creatures at which one way of life has taken over.
pub const CROWDED: f64 = 2.0 / 3.0;
/// And one of the newest parts.
pub const SPREAD: f64 = 0.5;
/// Creatures that have to have a part for it to have found a use.
pub const FOOTHOLD: usize = 5;
/// New parts that have to have found one.
pub const USED: usize = 2;
/// Share of moving animals with mouths that has to have a sense.
pub const SENSING: f64 = 0.1;
/// Ticks before it is fair to judge a world.
pub const SETTLED: i64 = 20_000;

const ROLES: [Role; 7] = [Role::Plant, Role::Mixed, Role::Grazer, Role::Hunter, Role::Scavenger, Role::Soaker, Role::Fruiter];
const NEW_PARTS: [Kind; 4] = [Kind::Tentacle, Kind::Threads, Kind::Fruit, Kind::Holdfast];
const SENSE_ORGANS: [Kind; 4] = [Kind::Eye, Kind::Antenna, Kind::Ear, Kind::Whisker];

#[derive(Clone, Debug, PartialEq)]
pub struct Health {
    pub alive: usize,
    /// Grazers and fruit eaters over the time looked at, on average.
    pub animals: f64,
    /// Share of that time with enough hunters.
    pub hunted: f64,
    /// How many live each way.
    pub ways: [(Role, usize); 7],
    /// How many have each of the newest parts, and each sense organ.
    pub new_parts: [(Kind, usize); 4],
    pub organs: [(Kind, usize); 4],
    /// Moving animals with mouths, and how many of them have a sense organ.
    pub movers: usize,
    pub able: usize,
}

impl Health {
    /// `past` has how many grazers and fruit eaters there were, and how many hunters, at even steps through the time to judge.
    pub fn of(w: &World, past: &[(i64, i64)]) -> Self {
        let living: Vec<&Creature> = w.living.iter().map(|i| &w.bodies[*i]).collect();
        let has = |c: &Creature, kind: Kind| c.design.plan[kind as usize] > 0;
        let bearers = |kind: Kind| (kind, living.iter().filter(|c| has(c, kind)).count());
        let moving = |c: &&&Creature| c.vitals().bite > 0.0 && (c.vitals().swim > 0.0 || c.vitals().speed > 0.0);
        let movers: Vec<_> = living.iter().filter(moving).collect();
        let times = past.len().max(1) as f64;
        Health {
            alive: living.len(),
            animals: past.iter().map(|p| p.0).sum::<i64>() as f64 / times,
            hunted: past.iter().filter(|p| p.1 >= HUNTERS).count() as f64 / times,
            ways: ROLES.map(|role| (role, living.iter().filter(|c| c.role(&w.rules) == role).count())),
            new_parts: NEW_PARTS.map(bearers),
            organs: SENSE_ORGANS.map(bearers),
            movers: movers.len(),
            able: movers.iter().filter(|c| SENSE_ORGANS.iter().any(|kind| has(c, *kind))).count(),
        }
    }

    /// Part of all that are alive.
    pub fn share(&self, count: usize) -> f64 {
        count as f64 / self.alive.max(1) as f64
    }

    /// The most common way of life.
    pub fn commonest(&self) -> (Role, usize) {
        self.ways.iter().rev().copied().max_by_key(|(_, count)| *count).expect("there are seven")
    }

    /// How many of the newest parts have found a use.
    pub fn used(&self) -> usize {
        self.new_parts.iter().filter(|(_, count)| *count >= FOOTHOLD).count()
    }

    /// Whether animals take hold, hunters last, nothing takes over, new parts find a use, and senses spread.
    pub fn signs(&self) -> [bool; 5] {
        let calm = self.share(self.commonest().1) <= CROWDED && self.new_parts.iter().all(|(_, count)| self.share(*count) <= SPREAD);
        [
            self.animals >= ANIMALS as f64,
            self.hunted >= LASTING,
            self.alive > 0 && calm,
            self.used() >= USED,
            self.able as f64 > self.movers as f64 * SENSING,
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::genome::split;
    use crate::rules::Rules;
    use crate::settings::{Settings, Start};

    #[test]
    fn worlds_are_judged_by_who_lives_in_them() {
        let rules = Rules::usual();
        let mut w = World::new(Settings { seed: 3, start: Start::Blank, ..rules.usual.clone() }, false, rules.clone());
        assert_eq!(Health::of(&w, &[]).signs(), [false; 5]);
        w.release(&split(&rules.starters.hunter), 6, false);
        w.release(&split(&rules.starters.plant), 10, false);
        let h = Health::of(&w, &[(20, 5), (20, 5), (20, 0)]);
        assert_eq!((h.alive, h.movers, h.able, h.commonest()), (16, 6, 6, (Role::Plant, 10)));
        assert_eq!(h.signs(), [true, false, true, false, true], "hunters were gone for a third of the time");
        assert!(Health::of(&w, &[(20, 5); 10]).signs()[1]);
        w.release(&split(&rules.starters.plant), 10, false);
        assert!(!Health::of(&w, &[]).signs()[2], "plants have taken over");
    }
}
