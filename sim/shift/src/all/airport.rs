//! The airport, and who comes and goes in the first shift. All of it is made up.

use flight::{Performance, Runway, HEAVY, MEDIUM};
use math::Vec3;
use pilot::{DEGREE, FOOT, MILE};

/// Where departures leave the airspace, in miles from the airport. The gates stand there.
pub const EDGE: f64 = 30.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Airport {
    pub name: String,
    /// The direction that aircraft land and take off in.
    pub runway: Runway,
    /// What it is called.
    pub runway_name: String,
    /// In m.
    pub length: f64,
    pub gates: Vec<Gate>,
    pub high_ground: Vec<HighGround>,
}

/// Where aircraft come in or go out.
#[derive(Clone, Debug, PartialEq)]
pub struct Gate {
    pub name: String,
    /// As seen from the airport, in radians.
    pub bearing: f64,
    /// For departures, or else for arrivals.
    pub is_exit: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct HighGround {
    /// At least three, in m to the east and north. The last one joins the first.
    pub corners: Vec<[f64; 2]>,
    /// Nobody may be lower than this here, in feet.
    pub lowest: u32,
}

impl Gate {
    /// In m to the east and north.
    pub fn place(&self, airport: &Airport) -> [f64; 2] {
        let (east, north) = flight::direction(self.bearing);
        let centre = airport.runway.threshold;
        [centre.x + east * EDGE * MILE, centre.y + north * EDGE * MILE]
    }
}

impl HighGround {
    /// Whether a place is within the corners.
    pub fn is_below(&self, [x, y]: [f64; 2]) -> bool {
        let mut is_inside = false;
        let mut before = self.corners.last().copied().unwrap_or([0.0, 0.0]);
        for &corner in &self.corners {
            let ([x0, y0], [x1, y1]) = (before, corner);
            // Counts the sides that lie to the east. The two ends are never at the same height here.
            if (y0 > y) != (y1 > y) && x < x0 + (y - y0) / (y1 - y0) * (x1 - x0) {
                is_inside = !is_inside;
            }
            before = corner;
        }
        is_inside
    }
}

impl Airport {
    /// Moorfeld without its gates and its high ground.
    pub fn bare() -> Airport {
        Airport {
            name: String::from("Moorfeld"),
            runway: Runway { threshold: Vec3 { x: 0.0, y: 0.0, z: 400.0 * FOOT }, heading: 240.0 * DEGREE },
            runway_name: String::from("24"),
            length: 3_000.0,
            gates: Vec::new(),
            high_ground: Vec::new(),
        }
    }

    /// The least height in feet that is allowed above a place, or 0 where nothing stands.
    pub fn lowest(&self, place: [f64; 2]) -> u32 {
        let mut lowest = 0;
        for ground in &self.high_ground {
            if ground.is_below(place) {
                lowest = lowest.max(ground.lowest);
            }
        }
        lowest
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallSign {
    /// Three letters, as on the radar.
    pub code: &'static str,
    /// As on the radio.
    pub spoken: &'static str,
    pub number: u32,
}

/// One line of the timetable.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Planned {
    /// Since the start of the shift.
    pub second: u64,
    pub call: CallSign,
    pub performance: Performance,
    pub way: Way,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    In {
        /// Where it comes from, as seen from the airport, in degrees and miles.
        bearing: u32,
        miles: u32,
        feet: u32,
        /// Indicated airspeed.
        knots: u32,
    },
    /// It is ready at the runway, and has to leave by this one of the airport's gates.
    Out { gate: usize },
}

const fn call(code: &'static str, spoken: &'static str, number: u32) -> CallSign {
    CallSign { code, spoken, number }
}

const fn arrival(second: u64, call: CallSign, performance: Performance, bearing: u32, feet: u32) -> Planned {
    Planned { second, call, performance, way: Way::In { bearing, miles: 28, feet, knots: 250 } }
}

/// Eight arrivals from all sides. They come a little faster than the runway takes them if each flies straight in, so some
/// have to wait.
pub const FIRST: [Planned; 8] = [
    arrival(2, call("MWE", "Möwe", 308), MEDIUM, 345, 8_000),
    arrival(100, call("FLK", "Falke", 214), MEDIUM, 140, 9_000),
    arrival(200, call("KRA", "Kranich", 171), HEAVY, 20, 9_000),
    arrival(290, call("DOL", "Dohle", 152), MEDIUM, 165, 8_000),
    arrival(370, call("ELS", "Elster", 339), MEDIUM, 330, 10_000),
    arrival(450, call("RAB", "Raabe", 117), HEAVY, 105, 9_000),
    arrival(540, call("SPZ", "Spatz", 186), MEDIUM, 5, 8_000),
    arrival(620, call("MWE", "Möwe", 145), MEDIUM, 190, 10_000),
];

/// The airlines, by their letters and as they are spoken.
pub const AIRLINES: [(&str, &str); 8] = [
    ("MWE", "Möwe"),
    ("FLK", "Falke"),
    ("KRA", "Kranich"),
    ("DOL", "Dohle"),
    ("ELS", "Elster"),
    ("RAB", "Raabe"),
    ("SPZ", "Spatz"),
    ("MIL", "Milan"),
];
