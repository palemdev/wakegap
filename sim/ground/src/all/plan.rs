//! Where things are at the airport, and the ways on its ground.
//!
//! The airport's axes: x is how far along the runway from its threshold, and y how far to the left of it. All that is
//! built stands to the right, so its y is negative.

use elementary::atan2;

pub const HALF_RUNWAY: f64 = 22.5;
/// Where departures wait. `flight` has the same.
pub const HOLDING: f64 = -90.0;
/// The middle of the taxiway beside the runway. Everybody goes one way on it: towards the threshold.
pub const LANE: f64 = -230.0;
/// Where the ways off the runway are.
pub const EXITS: [f64; 6] = [900.0, 1_300.0, 1_700.0, 2_100.0, 2_500.0, 2_940.0];
/// Where parked aircraft have their middle.
pub const STAND: f64 = -372.0;
const FIRST_STAND: f64 = 840.0;
const STANDS_APART: f64 = 95.0;
pub const STANDS: usize = 13;

/// How far along the runway a stand is.
pub fn stand(number: usize) -> f64 {
    FIRST_STAND + STANDS_APART * number as f64
}

/// A way on the ground through some corners, which it cuts.
#[derive(Clone, Debug, PartialEq)]
pub struct Way {
    corners: Vec<[f64; 2]>,
}

/// It begins to turn so many m before a corner.
pub const CUT: f64 = 24.0;

fn far([x0, y0]: [f64; 2], [x1, y1]: [f64; 2]) -> f64 {
    ((x1 - x0) * (x1 - x0) + (y1 - y0) * (y1 - y0)).sqrt()
}

impl Way {
    pub fn new(corners: Vec<[f64; 2]>) -> Way {
        Way { corners }
    }

    pub fn length(&self) -> f64 {
        self.corners.windows(2).map(|pair| far(pair[0], pair[1])).sum()
    }

    /// So many m from its beginning. Before that and beyond its end it goes straight on.
    fn on(&self, distance: f64) -> [f64; 2] {
        let mut left = distance;
        let count = self.corners.len();
        for i in 1..count {
            let (from, to) = (self.corners[i - 1], self.corners[i]);
            let length = far(from, to);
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
    pub fn at(&self, distance: f64) -> ([f64; 2], f64) {
        let (behind, ahead) = (self.on(distance - CUT), self.on(distance + CUT));
        let place = [0.5 * (behind[0] + ahead[0]), 0.5 * (behind[1] + ahead[1])];
        (place, atan2(ahead[1] - behind[1], ahead[0] - behind[0]))
    }
}
