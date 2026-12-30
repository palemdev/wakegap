//! The wind, which changes during a shift and is stronger higher up.

use math::{blend, clamp, vec3, Vec3, ZERO};
use pilot::{degrees_of, knots_of, DEGREE, KNOT};

/// At this height above the runway in m the wind is twice as strong as near the ground, and stays so above it.
const DOUBLED: f64 = 3_000.0;

/// The wind near the ground at one time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wind {
    /// Since the start of the shift, in seconds.
    pub second: f64,
    /// The velocity of the air.
    pub velocity: Vec3,
}

impl Wind {
    /// As it is spoken: where it comes from, in degrees, and its speed.
    pub fn from(minute: f64, degrees: f64, knots: f64) -> Wind {
        let (east, north) = flight::direction(degrees * DEGREE);
        Wind { second: 60.0 * minute, velocity: vec3(-east * knots * KNOT, -north * knots * KNOT, 0.0) }
    }
}

/// Blends the winds of a list in the order of their times. Before the first and after the last one these two stay.
pub fn wind_at(winds: &[Wind], second: f64) -> Vec3 {
    let mut before: Option<Wind> = None;
    for &wind in winds {
        if wind.second > second {
            let Some(old) = before else { return wind.velocity };
            let share = (second - old.second) / (wind.second - old.second);
            let mixed = |a: f64, b: f64| blend(a, b, share);
            return vec3(mixed(old.velocity.x, wind.velocity.x), mixed(old.velocity.y, wind.velocity.y), 0.0);
        }
        before = Some(wind);
    }
    before.map_or(ZERO, |wind| wind.velocity)
}

/// The wind at a height above the runway in m, where it is `ground` at the bottom.
pub fn higher(ground: Vec3, height: f64) -> Vec3 {
    let factor = 1.0 + clamp(height / DOUBLED, 0.0, 1.0);
    vec3(ground.x * factor, ground.y * factor, 0.0)
}

/// In degrees from 1 to 360 and knots, as it is spoken.
pub fn spoken(velocity: Vec3) -> (u32, u32) {
    let speed = (velocity.x * velocity.x + velocity.y * velocity.y).sqrt();
    (degrees_of(flight::heading_of(-velocity.x, -velocity.y)), knots_of(speed))
}
