//! What a person reads, in the units of the simulation.

pub const KNOT: f64 = 1852.0 / 3600.0;
pub const MILE: f64 = 1852.0;
pub const FOOT: f64 = 0.3048;
pub const DEGREE: f64 = std::f64::consts::PI / 180.0;
/// The steps of a second and of a minute.
pub const SECOND: usize = 20;
pub const MINUTE: usize = 1200;
