//! The International Standard Atmosphere, in the little that an airspeed needs.
//!
//! Up to 11,000 m the temperature falls by 6.5 K for each km from 288.15 K at sea level. With `t` as the temperature's
//! share of that at sea level, the density's share is `t^4.2559`. An airspeed indicator measures the pressure of the
//! oncoming air, so
//!
//!     true airspeed = indicated airspeed / sqrt(density's share) = indicated airspeed / t^2.128
//!
//! Three simplifications: the exponent here is 2.125, which three square roots and a product give to the same bit in
//! every compiler (0.1% off at 11,000 m). Air that is squeezed at high speed is left out, which makes 250 kt at
//! 10,000 ft 1% too slow. And above 11,000 m the density stays as it is there.

use math::clamp;

const COOLING: f64 = 0.0065 / 288.15;
const TROPOPAUSE: f64 = 11_000.0;

/// The square root of the density's share of that at sea level.
fn thinness(altitude: f64) -> f64 {
    let t = 1.0 - COOLING * clamp(altitude, -1000.0, TROPOPAUSE);
    t * t * t.sqrt().sqrt().sqrt()
}

pub fn true_airspeed(indicated: f64, altitude: f64) -> f64 {
    indicated / thinness(altitude)
}

pub fn indicated(true_airspeed: f64, altitude: f64) -> f64 {
    true_airspeed * thinness(altitude)
}
