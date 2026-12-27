//! Dice.
use crate::maths::{cos, ln, TAU};

pub trait Chance {
    /// Anything from 0 up to 1.
    fn unit(&mut self) -> f64;
    /// A bell curve around 0, with a standard deviation of 1.
    fn bell(&mut self) -> f64 {
        let (a, b) = (1.0 - self.unit(), self.unit());
        (-2.0 * ln(a)).sqrt() * cos(TAU * b)
    }
    /// A whole number below this.
    fn below(&mut self, n: usize) -> usize {
        (self.unit() * n as f64) as usize
    }
    fn between(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.unit()
    }
    fn choose<T: Copy>(&mut self, from: &[T]) -> T {
        from[self.below(from.len())]
    }
}

/// Dice of one creature for one tick. Their rolls follow from who rolls, when and what for, so it doesn't matter which thread
/// gets there first.
#[derive(Clone, Debug)]
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64, tick: u64, id: u64, purpose: u64) -> Self {
        Dice(mix(mix(mix(mix(seed) ^ tick) ^ id) ^ purpose))
    }
}

impl Chance for Dice {
    fn unit(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(STEP);
        (mix(self.0) >> 11) as f64 / (1u64 << 53) as f64
    }
}

const STEP: u64 = 0x9E37_79B9_7F4A_7C15;

/// SplitMix64, by Sebastiano Vigna.
fn mix(v: u64) -> u64 {
    let v = v.wrapping_add(STEP);
    let v = (v ^ (v >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let v = (v ^ (v >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    v ^ (v >> 31)
}
