//! What stands at the airport beside what `ground` has, in the same axes, with z up from the ground.

pub use ground::{stand, Way, CUT, EXITS, HALF_RUNWAY, HOLDING, LANE, STAND, STANDS};

use flight::Runway;
use math::{Quat, UP};
use std::f64::consts::FRAC_PI_2;

/// Half the width of the taxiway beside the runway.
pub const HALF_LANE: f64 = 11.5;
/// The apron, from its first corner to its last.
pub const APRON: [[f64; 2]; 2] = [[780.0, -425.0], [2_060.0, -300.0]];
/// The tower, and how high the eyes in it are.
pub const TOWER: [f64; 2] = [700.0, -350.0];
pub const EYES: f64 = 48.0;

/// From the airport's axes to the world's, whose x is east.
pub fn turn_of(runway: &Runway) -> Quat {
    yaw(runway.heading)
}

/// Turns x to a heading.
pub fn yaw(heading: f64) -> Quat {
    Quat::about(UP, FRAC_PI_2 - heading)
}

/// How those who wait for their take-off come to the runway. It ends where the first of them stands.
pub fn queue() -> Way {
    Way::new(vec![[2_000.0, LANE], [0.0, LANE], [0.0, HOLDING]])
}

/// From where an aircraft has slowed down on the runway to a stand.
pub fn way_in(along: f64, stand_number: usize) -> Way {
    let last = EXITS[EXITS.len() - 1];
    let exit = EXITS.iter().copied().find(|exit| *exit >= along + 2.0 * CUT).unwrap_or(last.max(along + 2.0 * CUT));
    let x = stand(stand_number);
    Way::new(vec![[along, 0.0], [exit, 0.0], [exit, LANE], [x, LANE], [x, STAND]])
}
