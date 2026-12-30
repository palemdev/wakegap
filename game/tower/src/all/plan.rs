//! Where things are at the airport, and the ways on its ground.
//!
//! The airport's axes: x is how far along the runway from its threshold, y how far to the left of it, and z up from the
//! ground. All that is built stands to the right, so its y is negative.

use flight::Runway;
use math::{vec3, Quat, Vec3, UP};
use std::f64::consts::FRAC_PI_2;

pub const HALF_RUNWAY: f64 = 22.5;
/// Where departures wait. `flight` has the same.
pub const HOLDING: f64 = -90.0;
/// The middle of the taxiway beside the runway, and half its width.
pub const LANE: f64 = -230.0;
pub const HALF_LANE: f64 = 11.5;
/// Where the ways off the runway are.
pub const EXITS: [f64; 6] = [900.0, 1_300.0, 1_700.0, 2_100.0, 2_500.0, 2_940.0];
/// The apron, from its first corner to its last.
pub const APRON: [[f64; 2]; 2] = [[780.0, -425.0], [2_060.0, -300.0]];
/// Where parked aircraft have their middle.
pub const STAND: f64 = -372.0;
const FIRST_STAND: f64 = 840.0;
const STANDS_APART: f64 = 95.0;
pub const STANDS: usize = 13;
/// The tower, and how high the eyes in it are.
pub const TOWER: [f64; 2] = [700.0, -350.0];
pub const EYES: f64 = 48.0;

pub fn stand(number: usize) -> f64 {
    FIRST_STAND + STANDS_APART * number as f64
}

/// From the airport's axes to the world's, whose x is east.
pub fn turn_of(runway: &Runway) -> Quat {
    yaw(runway.heading)
}

/// Turns x to a heading.
pub fn yaw(heading: f64) -> Quat {
    Quat::about(UP, FRAC_PI_2 - heading)
}

/// A way on the ground through some corners, which it cuts.
#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    corners: Vec<[f64; 2]>,
}

/// It begins to turn so many m before a corner.
const CUT: f64 = 24.0;

impl Way {
    pub fn new(corners: Vec<[f64; 2]>) -> Way {
        Way { corners }
    }

    pub fn length(&self) -> f64 {
        self.corners.windows(2).map(|pair| (pair[1][0] - pair[0][0]).hypot(pair[1][1] - pair[0][1])).sum()
    }

    /// So many m from its beginning. Before that and beyond its end it goes straight on.
    fn on(&self, distance: f64) -> [f64; 2] {
        let mut left = distance;
        let count = self.corners.len();
        for i in 1..count {
            let (from, to) = (self.corners[i - 1], self.corners[i]);
            let length = (to[0] - from[0]).hypot(to[1] - from[1]);
            if length <= 0.0 {
                continue;
            }
            if left <= length || i + 1 == count {
                let share = left / length;
                return [from[0] + share * (to[0] - from[0]), from[1] + share * (to[1] - from[1])];
            }
            left -= length;
        }
        self.corners.first().copied().unwrap_or([0.0, 0.0])
    }

    /// The place there, and the angle from x to the left in which the way leads.
    pub fn at(&self, distance: f64) -> (Vec3, f64) {
        let (behind, ahead) = (self.on(distance - CUT), self.on(distance + CUT));
        let place = vec3(0.5 * (behind[0] + ahead[0]), 0.5 * (behind[1] + ahead[1]), 0.0);
        (place, (ahead[1] - behind[1]).atan2(ahead[0] - behind[0]))
    }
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
