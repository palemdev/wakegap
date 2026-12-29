//! What stays where it is: rings, runways and high ground.

use super::colours::{CENTRELINE, HIGH_GROUND, HIGH_GROUND_TEXT, RING, RING_TEXT, RUNWAY};
use super::drawing::{Pen, Scope};
use super::MILE;
use canvas::Align;

/// Heights of a capital, in units of the design.
const SMALL: f64 = 9.0;
const RUNWAY_WIDTH: f64 = 4.0;
/// Half the length of a tick at each mile, and at each fifth one.
const TICK: f64 = 3.0;
const LONG_TICK: f64 = 7.0;
/// Of miles and of rings, so that no picture gets endless.
const MOST: u32 = 200;

/// Circles around a place, each further out by `step` m.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rings {
    pub middle: [f64; 2],
    pub step: f64,
    pub count: u32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Runway {
    /// Where it begins for whoever lands.
    pub threshold: [f64; 2],
    pub end: [f64; 2],
}

impl Scope<'_> {
    /// With the distance in nautical miles at the north of each.
    pub fn rings(&mut self, rings: &Rings) {
        for i in 1..rings.count.min(MOST) + 1 {
            let radius = i as f64 * rings.step;
            self.circle(rings.middle, radius, Pen::new(1.0, RING));
            let north = [rings.middle[0], rings.middle[1] + radius];
            self.note(north, [5.0, -5.0], Align::Left, SMALL, &format!("{:.0}", radius / MILE), RING_TEXT);
        }
    }

    /// The runway, and the line on which one lands on it, `miles` long and with a tick for each mile.
    pub fn runway(&mut self, runway: &Runway, miles: u32) {
        let Runway { threshold, end } = *runway;
        let (x, y) = (threshold[0] - end[0], threshold[1] - end[1]);
        let length = x.hypot(y);
        if !(length > 0.0 && length.is_finite()) {
            return;
        }
        // Away from the runway, and to the right of that on the screen, where y goes down.
        let (out, across) = ([x / length, y / length], [y / length, x / length]);
        let at = |mile: u32| [threshold[0] + out[0] * MILE * mile as f64, threshold[1] + out[1] * MILE * mile as f64];
        let (miles, pen) = (miles.min(MOST), Pen::new(1.0, CENTRELINE));
        self.line(threshold, at(miles), pen);
        for mile in 1..miles + 1 {
            let half = self.view.scale() * if mile % 5 == 0 { LONG_TICK } else { TICK };
            let [x, y] = self.view.pixel(at(mile));
            let (dx, dy) = (half * across[0], half * across[1]);
            self.path(&[[x - dx, y - dy], [x + dx, y + dy]], pen);
        }
        self.line(threshold, end, Pen::new(RUNWAY_WIDTH, RUNWAY));
    }

    /// The outline of high ground, whose last corner joins the first one, and in its middle the lowest height that may be
    /// given there.
    pub fn high_ground(&mut self, corners: &[[f64; 2]], lowest: &str) {
        let Some(&first) = corners.first() else {
            return;
        };
        let mut line = corners.to_vec();
        line.push(first);
        self.polyline(&line, Pen::new(1.4, HIGH_GROUND));
        let (mut x, mut y) = (0.0, 0.0);
        for corner in corners {
            x += corner[0] / corners.len() as f64;
            y += corner[1] / corners.len() as f64;
        }
        self.note([x, y], [0.0, 0.0], Align::Centre, SMALL, lowest, HIGH_GROUND_TEXT);
    }
}
