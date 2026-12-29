//! Functions whose last digit differs between machines unless they are worked out in plain Rust.
pub use libm::{atan2, cos, exp, log as ln, sin, tanh};
pub use std::f64::consts::TAU;

pub fn pow(v: f64, by: f64) -> f64 {
    if by == 2.0 {
        v * v
    } else {
        libm::pow(v, by)
    }
}

pub fn hypot(x: f64, y: f64) -> f64 {
    (x * x + y * y).sqrt()
}

pub fn degrees(radians: f64) -> f64 {
    radians / (std::f64::consts::PI / 180.0)
}

/// The direction of a step, in degrees.
pub fn direction(across: f64, down: f64) -> f64 {
    degrees(atan2(down, across))
}

/// What is left after dividing, and never negative.
#[inline]
pub fn wrap(v: f64, by: f64) -> f64 {
    if v >= 0.0 {
        if v < by {
            v
        } else if v < 2.0 * by {
            v - by // exact, and much faster than a division
        } else {
            v % by
        }
    } else if v >= -by {
        // Something just below 0 ends up at `by` itself.
        if v == -by {
            0.0
        } else {
            v + by
        }
    } else {
        let r = v % by;
        if r < 0.0 {
            r + by
        } else {
            0.0
        }
    }
}

/// An angle in degrees as -180 to 180.
pub fn side(degrees: f64) -> f64 {
    wrap(degrees + 180.0, 360.0) - 180.0
}
