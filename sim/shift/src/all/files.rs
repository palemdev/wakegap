//! Reads airports, aircraft and shifts. Any text may come in.

use super::airport::{Airport, Gate, HighGround};
use super::sky::{Sky, AFTERNOON, CLEAR};
use super::timetable::Fleet;
use super::wind::Wind;
use flight::{Performance, Runway, WakeCategory};
use math::Vec3;
use pilot::{DEGREE, FOOT, KNOT, MILE};
use tb_text::{read, Reader, TextError};

/// More of them than this is a mistake.
const MOST: usize = 50;

/// What a file of a shift says.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub name: String,
    pub text: String,
    /// Aircraft come during this time, in minutes.
    pub minutes: f64,
    /// So many an hour.
    pub arrivals: f64,
    pub departures: f64,
    /// How many of each category there are compared with the others: light, medium, heavy and super.
    pub shares: [f64; 4],
    pub winds: Vec<Wind>,
    /// The hour at which it begins, from 0 to 24, and the weather.
    pub start: f64,
    pub skies: Vec<Sky>,
    /// Whoever plays it is the tower too.
    pub has_tower: bool,
}

/// A number from `least` to `most`. A wrong one is refused and becomes `least`.
fn ranged(reader: &mut Reader<'_>, section: &str, name: &str, least: f64, most: f64) -> f64 {
    let value = reader.number(section, name);
    checked(reader, section, name, value, least, most)
}

fn checked(reader: &mut Reader<'_>, section: &str, name: &str, value: f64, least: f64, most: f64) -> f64 {
    if value >= least && value <= most {
        return value;
    }
    let line = reader.line_of(section, name);
    // Without the field it was refused already.
    if line > 0 {
        reader.refuse(line, format!("`{name}` has to be from {least} to {most}, found {value}"));
    }
    least
}

pub fn airport(text: &str) -> Result<Airport, TextError> {
    read(text, |reader| {
        let name = reader.words("airport", "name");
        let elevation = ranged(reader, "airport", "elevation", -1_000.0, 5_000.0) * FOOT;
        let runway_name = reader.words("runway", "name");
        let heading = ranged(reader, "runway", "heading", 1.0, 360.0) * DEGREE;
        let length = ranged(reader, "runway", "length", 2_500.0, 6_000.0);
        let threshold = Vec3 { x: 0.0, y: 0.0, z: elevation };
        let mut gates = Vec::new();
        for i in 1..MOST {
            let section = format!("gate {i}");
            if !reader.has_section(&section) {
                break;
            }
            let name = reader.words(&section, "name");
            let bearing = ranged(reader, &section, "bearing", 1.0, 360.0) * DEGREE;
            let is_exit = reader.choice(&section, "use", &["arrivals", "departures"]) == 1;
            gates.push(Gate { name, bearing, is_exit });
        }
        let mut high_ground = Vec::new();
        for i in 1..MOST {
            let section = format!("high ground {i}");
            if !reader.has_section(&section) {
                break;
            }
            let lowest = ranged(reader, &section, "lowest", 0.0, 12_000.0) as u32;
            let mut corners = Vec::new();
            for row in reader.rows(&section, ["east", "north"]) {
                corners.push([row.values[0] * MILE, row.values[1] * MILE]);
            }
            if corners.len() < 3 {
                let line = reader.line_of(&section, "columns");
                reader.refuse(line, String::from("high ground needs at least 3 corners"));
            }
            high_ground.push(HighGround { corners, lowest });
        }
        Airport { name, runway: Runway { threshold, heading }, runway_name, length, gates, high_ground }
    })
}

fn rates(reader: &mut Reader<'_>, name: &str) -> [f64; 4] {
    let list = reader.list("aircraft", name);
    if let [a, b, c, d] = list[..] {
        return [a, b, c, d];
    }
    let line = reader.line_of("aircraft", name);
    reader.refuse(line, format!("`{name}` needs 4 numbers, found {}", list.len()));
    [0.0; 4]
}

pub fn aircraft(text: &str) -> Result<Performance, TextError> {
    read(text, |reader| {
        let place = reader.choice("aircraft", "wake", &["light", "medium", "heavy", "super"]);
        let wake = [WakeCategory::Light, WakeCategory::Medium, WakeCategory::Heavy, WakeCategory::Super][place];
        let performance = Performance {
            wake,
            climb: rates(reader, "climb"),
            descent: rates(reader, "descent"),
            acceleration: reader.number("aircraft", "acceleration"),
            deceleration: reader.number("aircraft", "deceleration"),
            braking: reader.number("aircraft", "braking"),
            rolling: reader.number("aircraft", "rolling"),
            bank: reader.number("aircraft", "bank") * DEGREE,
            least_speed: reader.number("aircraft", "least_speed") * KNOT,
            greatest_speed: reader.number("aircraft", "greatest_speed") * KNOT,
            approach_speed: reader.number("aircraft", "approach_speed") * KNOT,
        };
        if !performance.is_valid() {
            reader.refuse(0, String::from("no aircraft can fly with these numbers"));
        }
        performance
    })
}

pub fn plan(text: &str) -> Result<Plan, TextError> {
    read(text, |reader| {
        let mut plan = Plan {
            name: reader.words("shift", "name"),
            text: reader.words("shift", "text"),
            minutes: ranged(reader, "shift", "minutes", 1.0, 240.0),
            arrivals: ranged(reader, "shift", "arrivals", 0.0, 60.0),
            departures: ranged(reader, "shift", "departures", 0.0, 60.0),
            shares: [0.0; 4],
            winds: Vec::new(),
            start: reader.number_or("shift", "start", AFTERNOON, 0.0, 24.0),
            skies: Vec::new(),
            has_tower: reader.choice_or("shift", "tower", &["nobody", "player"], 0) == 1,
        };
        for (i, name) in ["light", "medium", "heavy", "super"].iter().enumerate() {
            plan.shares[i] = ranged(reader, "traffic", name, 0.0, 1_000.0);
        }
        if !(plan.shares.iter().sum::<f64>() > 0.0) {
            reader.refuse(0, String::from("[traffic] needs at least one kind of aircraft"));
        }
        for row in reader.rows("wind", ["minute", "from", "knots"]) {
            let [minute, from, knots] = row.values;
            let is_later = plan.winds.last().is_none_or(|last: &Wind| last.second < 60.0 * minute);
            if !is_later || !(0.0..=1_000.0).contains(&minute) || !(0.0..=360.0).contains(&from) || !(0.0..=40.0).contains(&knots) {
                reader.refuse(row.line, String::from("a wind needs a later minute than the one before, 0 to 360 degrees, and at most 40 kt"));
                continue;
            }
            plan.winds.push(Wind::from(minute, from, knots));
        }
        let skies = if reader.has_section("sky") { reader.rows("sky", ["minute", "visibility", "rain"]) } else { Vec::new() };
        for row in skies {
            let [minute, visibility, rain] = row.values;
            let is_later = plan.skies.last().is_none_or(|last: &Sky| last.second < 60.0 * minute);
            if !is_later || !(0.0..=1_000.0).contains(&minute) || !(50.0..=CLEAR).contains(&visibility) || !(0.0..=1.0).contains(&rain) {
                reader.refuse(row.line, format!("a sky needs a later minute than the one before, 50 to {CLEAR} m, and rain from 0 to 1"));
                continue;
            }
            plan.skies.push(Sky { second: 60.0 * minute, visibility, rain });
        }
        plan
    })
}

const MOORFELD: &str = include_str!("content/moorfeld.airport");
const LIGHT: &str = include_str!("content/light.aircraft");
const MEDIUM: &str = include_str!("content/medium.aircraft");
const HEAVY: &str = include_str!("content/heavy.aircraft");
const SUPER: &str = include_str!("content/super.aircraft");

/// The shifts that come with the game, after the first one.
pub const SHIFTS: [&str; 6] = [
    include_str!("content/crosswinds.shift"),
    include_str!("content/both.shift"),
    include_str!("content/rush.shift"),
    include_str!("content/tower.shift"),
    include_str!("content/night.shift"),
    include_str!("content/fog.shift"),
];

pub fn moorfeld() -> Result<Airport, TextError> {
    airport(MOORFELD)
}

pub fn fleet() -> Result<Fleet, TextError> {
    Ok(Fleet { kinds: [aircraft(LIGHT)?, aircraft(MEDIUM)?, aircraft(HEAVY)?, aircraft(SUPER)?] })
}
