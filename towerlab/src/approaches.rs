//! Whole approaches, measured from the runway's geometry alone.
//!
//! The glide path and the localiser are worked out here anew, so that a mistake in `flight` can't hide itself.

use crate::units::{DEGREE, FOOT, KNOT, MILE, MINUTE};
use elementary::sin_cos;
use flight::{indicated, step, Aircraft, Performance, Phase, Runway, Targets, Turn, HEAVY, LIGHT, MEDIUM, SUPER};
use math::{vec3, Vec3};

pub const TYPES: [Performance; 4] = [LIGHT, MEDIUM, HEAVY, SUPER];

/// 3 degrees are 318.4 ft for each NM, and the path crosses the threshold at 50 ft.
const PATH_FEET_PER_MILE: f64 = 318.4;
const CROSSING_FEET: f64 = 50.0;

/// Miles before the threshold, miles to the right of the localiser as the pilot sees it, and feet above the threshold.
pub struct Seen {
    pub ahead: f64,
    pub right: f64,
    pub height: f64,
}

pub fn seen(position: Vec3, runway: &Runway) -> Seen {
    let (east, north) = sin_cos(runway.heading);
    let from = position - runway.threshold;
    Seen {
        ahead: -(from.x * east + from.y * north) / MILE,
        right: (from.x * north - from.y * east) / MILE,
        height: from.z / FOOT,
    }
}

/// The opposite of `seen`.
pub fn place(runway: &Runway, ahead: f64, right: f64, height: f64) -> Vec3 {
    let (east, north) = sin_cos(runway.heading);
    let (ahead, right) = (ahead * MILE, right * MILE);
    runway.threshold + vec3(right * north - ahead * east, -right * east - ahead * north, height * FOOT)
}

/// A wind of `knots` that blows to the right across the runway.
pub fn crosswind(runway: &Runway, knots: f64) -> Vec3 {
    let (east, north) = sin_cos(runway.heading);
    vec3(north * knots * KNOT, -east * knots * KNOT, 0.0)
}

/// An aircraft that is told to intercept at 30 degrees from `side`, 18 NM out and 3 NM from the localiser.
pub fn vectored(performance: &Performance, runway: Runway, side: f64) -> (Aircraft, Targets) {
    let position = place(&runway, 18.0, 3.0 * side, 3000.0);
    let heading = runway.heading - side * 30.0 * DEGREE;
    let speed = (180.0 * KNOT).min(1.3 * performance.approach_speed);
    let targets =
        Targets { heading, turn: Turn::Shortest, altitude: position.z, speed, approach: Some(runway) };
    (Aircraft::new(position, heading, flight::true_airspeed(speed, position.z)), targets)
}

/// The worst of all approaches that were added.
pub struct Landings {
    pub count: usize,
    pub stopped: usize,
    /// Feet off the glide path and miles off the localiser, from the start of the descent until 0.5 NM out.
    pub off_path: f64,
    pub off_line: f64,
    /// Miles off the localiser when it had sunk by 20 ft.
    pub descent_off_line: f64,
    /// Miles out when it had sunk by 20 ft, at the least.
    pub descent_ahead: f64,
    /// Feet for each NM between 4 NM and 1 NM out.
    pub least_slope: f64,
    pub greatest_slope: f64,
    /// Metres behind the threshold.
    pub nearest_touch: f64,
    pub farthest_touch: f64,
    pub farthest_stop: f64,
    /// Metres off the middle of the runway from the touchdown on.
    pub off_middle: f64,
    /// Feet a minute at touchdown.
    pub hardest_touch: f64,
}

impl Landings {
    pub fn new() -> Landings {
        Landings {
            count: 0,
            stopped: 0,
            off_path: 0.0,
            off_line: 0.0,
            descent_off_line: 0.0,
            descent_ahead: 1e9,
            least_slope: 1e9,
            greatest_slope: 0.0,
            nearest_touch: 1e9,
            farthest_touch: -1e9,
            farthest_stop: -1e9,
            off_middle: 0.0,
            hardest_touch: 0.0,
        }
    }

    pub fn add(&mut self, performance: &Performance, runway: Runway, side: f64, wind: Vec3) {
        self.count += 1;
        let (mut aircraft, targets) = vectored(performance, runway, side);
        let start = seen(aircraft.position, &runway).height;
        let mut is_descending = false;
        let (mut at_four, mut at_one) = (f64::NAN, f64::NAN);
        for _ in 0..25 * MINUTE {
            let sink = -aircraft.vertical_speed / FOOT * 60.0;
            let was_flying = !matches!(aircraft.phase, Phase::Ground(_));
            step(&mut aircraft, performance, &targets, wind);
            let now = seen(aircraft.position, &runway);
            if !is_descending && now.height < start - 20.0 {
                is_descending = true;
                self.descent_off_line = self.descent_off_line.max(now.right.abs());
                self.descent_ahead = self.descent_ahead.min(now.ahead);
            }
            if is_descending && now.ahead >= 0.5 {
                let path = CROSSING_FEET + PATH_FEET_PER_MILE * now.ahead;
                self.off_path = self.off_path.max((now.height - path).abs());
                self.off_line = self.off_line.max(now.right.abs());
            }
            if at_four.is_nan() && now.ahead <= 4.0 {
                at_four = now.height;
            }
            if at_one.is_nan() && now.ahead <= 1.0 {
                at_one = now.height;
            }
            if let Phase::Ground(_) = aircraft.phase {
                let behind = -now.ahead * MILE;
                if was_flying {
                    self.nearest_touch = self.nearest_touch.min(behind);
                    self.farthest_touch = self.farthest_touch.max(behind);
                    self.hardest_touch = self.hardest_touch.max(sink);
                }
                self.off_middle = self.off_middle.max((now.right * MILE).abs());
                if aircraft.airspeed == 0.0 {
                    self.stopped += 1;
                    self.farthest_stop = self.farthest_stop.max(behind);
                    break;
                }
            }
        }
        // NaN if it never came so far, and then neither comparison holds, but `stopped` tells.
        let slope = (at_four - at_one) / 3.0;
        self.least_slope = self.least_slope.min(slope);
        self.greatest_slope = self.greatest_slope.max(slope);
    }
}

/// Two aircraft on the same final, both at 140 kt over the ground.
pub struct Pair {
    /// Miles between them as the first passes the threshold.
    pub apart: f64,
    /// Knots over the ground of the second, on average from there to the threshold.
    pub speed: f64,
    /// Seconds between them at the threshold.
    pub seconds: f64,
}

/// The same airspeed is a little faster over the ground higher up. So it is 140 kt halfway along the 4 NM.
pub fn pair() -> Pair {
    let runway = Runway { threshold: vec3(0.0, 0.0, 0.0), heading: 90.0 * DEGREE };
    let halfway = (CROSSING_FEET + 2.0 * PATH_FEET_PER_MILE) * FOOT;
    let speed = indicated(140.0 * KNOT, halfway);
    let performance = Performance { approach_speed: speed, ..MEDIUM };
    let pass = |ahead: f64| -> Vec<Seen> {
        let position = place(&runway, ahead, 0.0, 2500.0);
        let mut aircraft = Aircraft::new(position, runway.heading, flight::true_airspeed(speed, position.z));
        let targets = Targets {
            heading: runway.heading,
            turn: Turn::Shortest,
            altitude: position.z,
            speed,
            approach: Some(runway),
        };
        let mut places = Vec::new();
        while places.len() < 10 * MINUTE {
            places.push(seen(aircraft.position, &runway));
            step(&mut aircraft, &performance, &targets, vec3(0.0, 0.0, 0.0));
        }
        places
    };
    // When it passes the threshold, in steps.
    let passing = |places: &[Seen]| -> f64 {
        for i in 1..places.len() {
            if places[i].ahead <= 0.0 {
                return i as f64 - places[i].ahead / (places[i].ahead - places[i - 1].ahead);
            }
        }
        f64::NAN
    };
    let first = passing(&pass(9.0));
    // They start as far apart as makes 4 NM when the first one lands.
    let mut start = 13.0;
    let mut apart = f64::NAN;
    let mut second = f64::NAN;
    for _ in 0..5 {
        let places = pass(start);
        second = passing(&places);
        let at = first as usize;
        apart = if at < places.len() { places[at].ahead } else { f64::NAN };
        if (apart - 4.0).abs() > 1e-4 {
            start += 4.0 - apart;
        }
    }
    let seconds = (second - first) * flight::STEP;
    Pair { apart, speed: apart / seconds * 3600.0, seconds }
}
