//! The airport and the first shift's timetable. Both are made up.

use flight::{Performance, Runway, HEAVY, MEDIUM};
use math::Vec3;
use pilot::{DEGREE, FOOT};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Airport {
    pub name: &'static str,
    /// The direction that arrivals land in.
    pub runway: Runway,
    /// What it is called.
    pub runway_name: &'static str,
    /// In m.
    pub length: f64,
}

/// Above the sea, in m.
pub const ELEVATION: f64 = 400.0 * FOOT;

pub const MOORFELD: Airport = Airport {
    name: "Moorfeld",
    runway: Runway { threshold: Vec3 { x: 0.0, y: 0.0, z: ELEVATION }, heading: 240.0 * DEGREE },
    runway_name: "24",
    length: 3_000.0,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CallSign {
    /// Three letters, as on the radar.
    pub code: &'static str,
    /// As on the radio.
    pub spoken: &'static str,
    pub number: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arrival {
    /// Since the start of the shift.
    pub second: u64,
    pub call: CallSign,
    pub performance: Performance,
    /// Where it comes from, as seen from the airport, in degrees and miles.
    pub bearing: u32,
    pub miles: u32,
    pub feet: u32,
    /// Indicated airspeed.
    pub knots: u32,
}

const fn call(code: &'static str, spoken: &'static str, number: u32) -> CallSign {
    CallSign { code, spoken, number }
}

const fn arrival(second: u64, call: CallSign, performance: Performance, bearing: u32, feet: u32) -> Arrival {
    Arrival { second, call, performance, bearing, miles: 28, feet, knots: 250 }
}

/// Eight arrivals from all sides. They come a little faster than the runway takes them if each flies straight in, so some
/// have to wait.
pub const FIRST: [Arrival; 8] = [
    arrival(2, call("MWE", "Möwe", 308), MEDIUM, 345, 8_000),
    arrival(100, call("FLK", "Falke", 214), MEDIUM, 140, 9_000),
    arrival(200, call("KRA", "Kranich", 71), HEAVY, 20, 9_000),
    arrival(290, call("DOL", "Dohle", 52), MEDIUM, 165, 8_000),
    arrival(370, call("ELS", "Elster", 639), MEDIUM, 330, 10_000),
    arrival(450, call("RAB", "Raabe", 17), HEAVY, 105, 9_000),
    arrival(540, call("SPZ", "Spatz", 486), MEDIUM, 5, 8_000),
    arrival(620, call("MWE", "Möwe", 45), MEDIUM, 190, 10_000),
];
