//! The physical checks. Each expected value is worked out here or written down, and not taken from `flight`.

use crate::approaches::{crosswind, pair, place, seen, Landings, TYPES};
use crate::random::Random;
use crate::report::Report;
use crate::scenario::{hashes, RUNWAYS};
use crate::units::{DEGREE, FOOT, KNOT, MILE, MINUTE};
use flight::{indicated, step, true_airspeed, Aircraft, Flight, Performance, Phase, Runway, Targets, Traffic, Turn, MEDIUM};
use math::{vec3, wrap_half, Vec3};

const CALM: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 0.0 };

pub fn run() -> bool {
    let mut report = Report::new();
    radius(&mut report);
    sides(&mut report);
    wind(&mut report);
    airspeed(&mut report);
    headings(&mut report);
    altitudes(&mut report);
    landings(&mut report);
    intercepts(&mut report);
    refusals(&mut report);
    spacing(&mut report);
    mad_targets(&mut report);
    repeats(&mut report);
    report.finish()
}

/// Level at `altitude`, at an indicated speed, and told to stay so.
fn cruising(altitude: f64, heading: f64, speed: f64) -> (Aircraft, Targets) {
    let aircraft = Aircraft::new(vec3(0.0, 0.0, altitude), heading, true_airspeed(speed, altitude));
    (aircraft, Targets { heading, turn: Turn::Shortest, altitude, speed, approach: None })
}

/// The radius of the circle through three points of the steady part of a turn.
fn radius(report: &mut Report) {
    let altitude = 1000.0;
    let (mut aircraft, mut targets) = cruising(altitude, 0.0, indicated(220.0 * KNOT, altitude));
    targets.heading = 350.0 * DEGREE;
    targets.turn = Turn::Right;
    let mut points = Vec::new();
    for _ in 0..10 * MINUTE {
        step(&mut aircraft, &MEDIUM, &targets, CALM);
        if (aircraft.bank - 25.0 * DEGREE).abs() < 1e-6 {
            points.push(aircraft.position);
        }
    }
    let radius = if points.len() < 3 {
        f64::NAN
    } else {
        let (a, b, c) = (points[0], points[points.len() / 3], points[2 * points.len() / 3]);
        let (ab, bc, ca) = ((b - a).length(), (c - b).length(), (a - c).length());
        ab * bc * ca / (2.0 * (b - a).cross(c - a).length())
    };
    report.within("turn at 220 kt true and 25 degrees of bank: radius", radius / MILE, 0.99 * 1.51, 1.01 * 1.51, "NM");
}

/// The angle that it turns through, to the right, until it holds its heading.
fn turned(performance: &Performance, targets: &Targets, mut aircraft: Aircraft) -> (f64, f64) {
    let (mut sum, mut most) = (0.0_f64, 0.0_f64);
    for _ in 0..8 * MINUTE {
        let before = aircraft.heading;
        step(&mut aircraft, performance, targets, CALM);
        sum += wrap_half(aircraft.heading - before);
        most = most.max(sum.abs());
    }
    (sum / DEGREE, most / DEGREE)
}

fn sides(report: &mut Report) {
    for (turn, name, expected) in [
        (Turn::Right, "from 010 right to 280: turned to the right", 270.0),
        (Turn::Left, "from 010 left to 280: turned to the right", -90.0),
        (Turn::Shortest, "from 010 the shortest way to 280: turned to the right", -90.0),
    ] {
        let (aircraft, mut targets) = cruising(1000.0, 10.0 * DEGREE, 210.0 * KNOT);
        targets.heading = 280.0 * DEGREE;
        targets.turn = turn;
        let (angle, _) = turned(&MEDIUM, &targets, aircraft);
        report.within(name, angle, expected - 0.1, expected + 0.1, "degrees");
    }
}

fn wind(report: &mut Report) {
    let (mut aircraft, targets) = cruising(1000.0, 0.0, 200.0 * KNOT);
    for _ in 0..6 * MINUTE {
        step(&mut aircraft, &MEDIUM, &targets, vec3(20.0 * KNOT, 0.0, 0.0));
    }
    report.within("6 min to the north in 20 kt from the west: drift to the east", aircraft.position.x / MILE, 1.99, 2.01, "NM");
}

/// The standard atmosphere has 73.85% of the density of sea level at 10,000 ft.
fn airspeed(report: &mut Report) {
    let (mut aircraft, mut targets) = cruising(10_000.0 * FOOT, 0.0, 200.0 * KNOT);
    targets.speed = 250.0 * KNOT;
    for _ in 0..5 * MINUTE {
        step(&mut aircraft, &MEDIUM, &targets, CALM);
    }
    let expected = 250.0 / 0.7385_f64.sqrt();
    report.within("250 kt indicated at 10,000 ft: true airspeed", aircraft.airspeed / KNOT, 0.99 * expected, 1.01 * expected, "kt");
}

fn headings(report: &mut Report) {
    let (mut overshoot, mut left) = (0.0_f64, 0.0_f64);
    for performance in TYPES {
        for speed in [performance.least_speed, performance.approach_speed, performance.greatest_speed] {
            for altitude in [500.0, 6000.0] {
                for angle in [2.0, 5.0, 10.0, 20.0, 45.0, 90.0, 180.0, 300.0] {
                    for side in [-1.0, 1.0] {
                        let (aircraft, mut targets) = cruising(altitude, 1.0, speed);
                        targets.heading = 1.0 + side * angle * DEGREE;
                        targets.turn = if side > 0.0 { Turn::Right } else { Turn::Left };
                        let (sum, most) = turned(&performance, &targets, aircraft);
                        overshoot = overshoot.max(most - angle);
                        left = left.max((sum - side * angle).abs());
                    }
                }
            }
        }
    }
    report.at_most("384 turns: worst overshoot of the heading", overshoot, 2.0, "degrees");
    report.at_most("384 turns: worst error in the end", left, 0.1, "degrees");
}

fn altitudes(report: &mut Report) {
    let (mut overshoot, mut left) = (0.0_f64, 0.0_f64);
    let levels = [1000.0, 1500.0, 3000.0, 3100.0, 9000.0, 12_000.0];
    for performance in TYPES {
        for from in levels {
            for to in levels {
                let (mut aircraft, mut targets) = cruising(from * FOOT, 0.0, performance.approach_speed);
                targets.altitude = to * FOOT;
                let side = if to > from { 1.0 } else { -1.0 };
                for _ in 0..40 * MINUTE {
                    step(&mut aircraft, &performance, &targets, CALM);
                    overshoot = overshoot.max(side * (aircraft.position.z / FOOT - to));
                }
                left = left.max((aircraft.position.z / FOOT - to).abs());
            }
        }
    }
    report.at_most("144 climbs and descents: worst overshoot of the altitude", overshoot, 50.0, "ft");
    report.at_most("144 climbs and descents: worst error in the end", left, 1.0, "ft");
}

fn landings(report: &mut Report) {
    let flat = Runway { threshold: CALM, heading: 0.0 };
    for (name, winds) in [("calm", [0.0, 0.0]), ("20 kt across", [-20.0, 20.0])] {
        let mut all = Landings::new();
        for performance in TYPES {
            for runway in [flat, RUNWAYS[0]] {
                for side in [-1.0, 1.0] {
                    for knots in winds {
                        all.add(&performance, runway, side, crosswind(&runway, knots));
                    }
                }
            }
        }
        report.holds(
            &format!("{name}: approaches that end at a standstill"),
            all.stopped == all.count,
            &format!("{} of {}", all.stopped, all.count),
            "all",
        );
        report.at_most(&format!("{name}: off the localiser as the descent starts"), all.descent_off_line, 0.1, "NM");
        report.within(&format!("{name}: descent starts before the threshold, latest"), all.descent_ahead, 5.0, 18.0, "NM");
        report.at_most(&format!("{name}: off the glide path until 0.5 NM out"), all.off_path, 50.0, "ft");
        report.at_most(&format!("{name}: off the localiser until 0.5 NM out"), all.off_line, 0.1, "NM");
        report.within(&format!("{name}: least height lost for each NM"), all.least_slope, 0.99 * 318.0, 1.01 * 318.0, "ft");
        report.within(&format!("{name}: greatest height lost for each NM"), all.greatest_slope, 0.99 * 318.0, 1.01 * 318.0, "ft");
        report.within(&format!("{name}: nearest touchdown past the threshold"), all.nearest_touch, 300.0, 600.0, "m");
        report.within(&format!("{name}: farthest touchdown past the threshold"), all.farthest_touch, 300.0, 600.0, "m");
        report.at_most(&format!("{name}: farthest stop past the threshold"), all.farthest_stop, 2500.0, "m");
        report.at_most(&format!("{name}: off the runway's middle on the ground"), all.off_middle, 10.0, "m");
        report.at_most(&format!("{name}: sink rate at touchdown"), all.hardest_touch, 300.0, "ft/min");
    }
}

/// How far an aircraft passes the localiser as it turns onto it, also when it is fast and comes in steeply.
fn intercepts(report: &mut Report) {
    let runway = RUNWAYS[0];
    let (mut caught, mut count, mut overshoot) = (0, 0, 0.0_f64);
    for performance in TYPES {
        for speed in [performance.approach_speed, performance.greatest_speed.min(250.0 * KNOT)] {
            // At a smaller angle, 20 kt of wind can keep a light aircraft from ever getting there.
            for angle in [25.0, 35.0, 45.0] {
                for side in [-1.0, 1.0] {
                    for knots in [-20.0, 0.0, 20.0] {
                        let position = place(&runway, 23.0, 1.5 * side, 3000.0);
                        let heading = runway.heading - side * angle * DEGREE;
                        let (mut aircraft, mut targets) = cruising(position.z, heading, speed);
                        aircraft.position = position;
                        targets.approach = Some(runway);
                        count += 1;
                        for _ in 0..15 * MINUTE {
                            step(&mut aircraft, &performance, &targets, crosswind(&runway, knots));
                            let now = seen(aircraft.position, &runway);
                            if now.ahead < 0.5 {
                                break;
                            }
                            overshoot = overshoot.max(-side * now.right);
                        }
                        if seen(aircraft.position, &runway).right.abs() < 0.1 {
                            caught += 1;
                        }
                    }
                }
            }
        }
    }
    report.holds("intercepts at 25 to 45 degrees: on the localiser 0.5 NM out", caught == count, &format!("{caught} of {count}"), "all");
    report.at_most("intercepts at 25 to 45 degrees: worst overshoot", overshoot, 0.1, "NM");
}

/// Aircraft that must neither turn onto the localiser nor descend.
fn refusals(report: &mut Report) {
    let runway = RUNWAYS[0];
    let mut wrong = 0;
    // Miles ahead and to the right, and degrees from the runway's heading.
    let cases = [(12.0, 3.0, -80.0), (12.0, 3.0, 30.0), (12.0, -3.0, -30.0), (12.0, 3.0, 180.0), (-4.0, 3.0, -30.0), (35.0, 3.0, 180.0)];
    for (ahead, right, angle) in cases {
        let position = place(&runway, ahead, right, 3000.0);
        let (mut aircraft, mut targets) = cruising(position.z, runway.heading + angle * DEGREE, 180.0 * KNOT);
        aircraft.position = position;
        targets.approach = Some(runway);
        let heading = aircraft.heading;
        for _ in 0..10 * MINUTE {
            step(&mut aircraft, &MEDIUM, &targets, CALM);
        }
        let is_changed = wrap_half(aircraft.heading - heading).abs() > 0.01 || (aircraft.position.z - position.z).abs() > 1.0;
        if is_changed {
            wrong += 1;
        }
    }
    report.holds("wrong side, too steep or behind: caught the localiser", wrong == 0, &format!("{wrong} of {}", cases.len()), "none");
    // On the localiser, but 1,000 ft above the glide path.
    let position = place(&runway, 8.0, 0.0, 3600.0);
    let (mut aircraft, mut targets) = cruising(position.z, runway.heading, 180.0 * KNOT);
    aircraft.position = position;
    targets.approach = Some(runway);
    for _ in 0..5 * MINUTE {
        step(&mut aircraft, &MEDIUM, &targets, CALM);
    }
    let lost = (position.z - aircraft.position.z) / FOOT;
    report.at_most("1,000 ft above the glide path and told to stay: height lost", lost, 1.0, "ft");
}

fn spacing(report: &mut Report) {
    let pair = pair();
    report.within("pair on final: apart as the first passes the threshold", pair.apart, 3.99, 4.01, "NM");
    report.within("pair on final: speed over the ground", pair.speed, 139.0, 141.0, "kt");
    report.within("pair on final: time between them at the threshold", pair.seconds, 101.0, 105.0, "s");
}

fn mad_targets(report: &mut Report) {
    let mut random = Random::new(4_004);
    let mut traffic = Traffic::new(CALM);
    for i in 0..200 {
        let runway = RUNWAYS[i % 2];
        let position = place(&runway, random.between(5.0, 25.0), random.between(-5.0, 5.0), random.between(500.0, 6000.0));
        let aircraft = Aircraft::new(position, random.between(0.0, 6.28), random.between(60.0, 150.0));
        traffic.flights.push(Flight { aircraft, performance: TYPES[i % 4], targets: random.mad_targets(runway) });
    }
    let (mut unsound, mut landed, mut steps) = (0u64, 0u64, 0u64);
    for tick in 0..60 * MINUTE {
        if tick % 100 == 0 {
            traffic.wind = random.mad_vector(20.0);
            for i in 0..traffic.flights.len() {
                let runway = RUNWAYS[i % 2];
                let flight = &mut traffic.flights[i];
                // One in four keeps its targets for long, so that some get as far as the runway.
                if i % 4 != 0 || random.below(100) == 0 {
                    if random.below(3) == 0 {
                        flight.targets = random.mad_targets(runway);
                    }
                    if random.below(20) == 0 {
                        random.break_aircraft(&mut flight.aircraft);
                    }
                    if random.below(200) == 0 {
                        flight.performance = TYPES[i / 4 % 4];
                        random.break_performance(&mut flight.performance);
                    }
                }
                // Those that stand begin anew.
                if matches!(flight.aircraft.phase, Phase::Ground(_)) && flight.aircraft.airspeed == 0.0 {
                    landed += 1;
                    let position = place(&runway, 15.0, 0.5, 3000.0);
                    flight.aircraft = Aircraft::new(position, runway.heading, 90.0);
                    flight.targets = Targets {
                        heading: runway.heading - 0.3,
                        turn: Turn::Shortest,
                        altitude: position.z,
                        speed: 80.0,
                        approach: Some(runway),
                    };
                }
            }
        }
        traffic.step();
        for flight in &traffic.flights {
            steps += 1;
            let Aircraft { position, heading, airspeed, vertical_speed, bank, .. } = flight.aircraft;
            let is_finite = position.is_finite()
                && heading.is_finite()
                && airspeed.is_finite()
                && vertical_speed.is_finite()
                && bank.is_finite();
            if !is_finite || !flight.aircraft.is_sound() {
                unsound += 1;
            }
        }
    }
    println!("      mad targets: {steps} steps, {} broken states repaired, {landed} standstills", traffic.repairs);
    report.holds("mad targets, winds and states: states that aren't finite", unsound == 0, &format!("{unsound}"), "0");
    report.holds("mad targets: broken states were among them", traffic.repairs > 1000, &format!("{}", traffic.repairs), "more than 1000");
}

fn repeats(report: &mut Report) {
    let (first, second) = (hashes(), hashes());
    let last = if first.is_empty() { 0 } else { first[first.len() - 1] };
    report.holds("two runs of an hour with 60 aircraft: same hash each minute", first == second, &format!("{last:016x}"), "equal");
}
