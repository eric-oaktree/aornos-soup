//! Functions whose last digit differs between machines unless they are worked out in plain Rust.
pub use std::f64::consts::TAU;
pub use with::{atan2, cos, exp, ln, sin, tanh};

#[cfg(not(feature = "system-maths"))]
mod with {
    pub use libm::{atan2, cos, exp, log as ln, pow, sin, tanh};
}
/// The system's own, which Python uses too. With these, worlds can be compared with Python's to the last bit.
#[cfg(feature = "system-maths")]
mod with {
    mod c {
        extern "C" {
            pub fn atan2(y: f64, x: f64) -> f64;
            pub fn cos(v: f64) -> f64;
            pub fn exp(v: f64) -> f64;
            pub fn log(v: f64) -> f64;
            pub fn pow(v: f64, by: f64) -> f64;
            pub fn sin(v: f64) -> f64;
            pub fn tanh(v: f64) -> f64;
        }
    }
    // Safe, as they are plain functions of numbers.
    pub fn atan2(y: f64, x: f64) -> f64 {
        unsafe { c::atan2(y, x) }
    }
    pub fn cos(v: f64) -> f64 {
        unsafe { c::cos(v) }
    }
    pub fn exp(v: f64) -> f64 {
        unsafe { c::exp(v) }
    }
    pub fn ln(v: f64) -> f64 {
        unsafe { c::log(v) }
    }
    pub fn pow(v: f64, by: f64) -> f64 {
        // Otherwise a known `v` such as 4 makes the compiler use another function, whose last digit differs.
        unsafe { c::pow(std::hint::black_box(v), by) }
    }
    pub fn sin(v: f64) -> f64 {
        unsafe { c::sin(v) }
    }
    pub fn tanh(v: f64) -> f64 {
        unsafe { c::tanh(v) }
    }
}

pub fn pow(v: f64, by: f64) -> f64 {
    if by == 2.0 {
        v * v
    } else {
        with::pow(v, by)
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

/// Python's `%`: never negative.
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
        // Something just below 0 ends up at `by` itself, as in Python.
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
