//! Functions whose last digit differs between machines unless they are worked out in plain Rust.
pub use libm::{atan2, cos, log as ln, pow, sin, tanh};
pub use std::f64::consts::TAU;

/// Python's `%`: never negative.
pub fn wrap(v: f64, by: f64) -> f64 {
    let r = v % by;
    if r < 0.0 {
        r + by
    } else {
        r
    }
}
