//! Functions whose last digit may differ between machines, unless they are computed in plain Rust.
#[cfg(not(feature = "same-everywhere"))]
mod with {
    pub fn atan2(y: f64, x: f64) -> f64 { y.atan2(x) }
    pub fn sin_cos(v: f64) -> (f64, f64) { v.sin_cos() }
    pub fn tanh(v: f64) -> f64 { v.tanh() }
    pub fn cbrt(v: f64) -> f64 { v.powf(1.0 / 3.0) }
    pub fn ln(v: f64) -> f64 { v.ln() }
}
#[cfg(feature = "same-everywhere")]
mod with {
    pub fn atan2(y: f64, x: f64) -> f64 { libm::atan2(y, x) }
    pub fn sin_cos(v: f64) -> (f64, f64) { libm::sincos(v) }
    pub fn tanh(v: f64) -> f64 { libm::tanh(v) }
    pub fn cbrt(v: f64) -> f64 { libm::pow(v, 1.0 / 3.0) }
    pub fn ln(v: f64) -> f64 { libm::log(v) }
}
pub use with::*;

pub fn degrees(x: f64, y: f64) -> f64 { atan2(y, x).to_degrees() }
/// Python's `%`: never negative.
pub fn wrap(v: f64, by: f64) -> f64 { let r = v % by; if r < 0.0 { r + by } else { r } }
/// An angle in degrees as -180 to 180.
pub fn side(v: f64) -> f64 { wrap(v + 180.0, 360.0) - 180.0 }

/// A roll of the dice, worked out from who rolls it, when, and what for. No thread has to wait for another's.
#[derive(Clone, Copy)]
pub struct Dice { key: u64 }
impl Dice {
    pub fn new(seed: u64, tick: u64, id: u64) -> Self { Dice { key: mix(mix(mix(seed) ^ tick) ^ id) } }
    fn unit(self, what: u64) -> f64 { (mix(self.key ^ what) >> 11) as f64 / (1u64 << 53) as f64 }
    pub fn gauss(self, what: u64) -> f64 {
        let (a, b) = (1.0 - self.unit(what * 2), self.unit(what * 2 + 1));
        (-2.0 * ln(a)).sqrt() * sin_cos(std::f64::consts::TAU * b).1
    }
}
fn mix(v: u64) -> u64 {
    let v = v.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let v = (v ^ (v >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let v = (v ^ (v >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    v ^ (v >> 31)
}
