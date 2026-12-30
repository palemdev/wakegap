use super::*;
use std::f64::consts::{FRAC_PI_2, PI};

const CALM: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
const NORTH: Runway = Runway { threshold: Vec3 { x: 0.0, y: 0.0, z: 100.0 }, heading: 0.0 };

fn level(heading: f64) -> (Aircraft, Targets) {
    let aircraft = Aircraft::new(vec3(0.0, 0.0, 1000.0), heading, 110.0);
    let targets =
        Targets { heading, turn: Turn::Shortest, altitude: 1000.0, speed: indicated(110.0, 1000.0), approach: None };
    (aircraft, targets)
}

fn fly(aircraft: &mut Aircraft, targets: &Targets, wind: Vec3, steps: usize) {
    for _ in 0..steps {
        step(aircraft, &MEDIUM, targets, wind);
    }
}

fn near(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

#[test]
fn the_given_performances_are_valid() {
    assert!(LIGHT.is_valid() && MEDIUM.is_valid() && HEAVY.is_valid() && SUPER.is_valid());
    assert!(!Performance { bank: f64::NAN, ..MEDIUM }.is_valid());
    assert!(!Performance { approach_speed: 10.0, ..MEDIUM }.is_valid());
}

#[test]
fn rates_are_blended_between_altitudes() {
    assert!(MEDIUM.climb_rate(-100.0) == 13.0 && MEDIUM.climb_rate(20_000.0) == 3.0);
    assert!(near(MEDIUM.climb_rate(4500.0), 10.0, 1e-9) && near(MEDIUM.climb_rate(9000.0), 6.0, 1e-9));
}

#[test]
fn airspeeds_follow_the_standard_atmosphere() {
    assert!(true_airspeed(100.0, 0.0) == 100.0);
    // The square roots of the densities 0.9093, 0.7423, 0.5389 and 0.2978 of the standard's table, as shares.
    assert!(near(true_airspeed(100.0, 1000.0), 104.97, 0.1));
    assert!(near(true_airspeed(100.0, 3000.0), 116.07, 0.1));
    assert!(near(true_airspeed(100.0, 6000.0), 136.25, 0.1));
    assert!(near(true_airspeed(100.0, 11_000.0), 183.4, 0.3));
    assert!(near(indicated(true_airspeed(100.0, 5000.0), 5000.0), 100.0, 1e-9));
}

#[test]
fn it_flies_straight_with_the_wind() {
    let (mut aircraft, targets) = level(FRAC_PI_2);
    fly(&mut aircraft, &targets, vec3(5.0, -3.0, 9.0), 2000);
    assert!(near(aircraft.position.x, 11_500.0, 0.01));
    assert!(near(aircraft.position.y, -300.0, 0.01));
    assert!(near(aircraft.position.z, 1000.0, 0.01));
}

#[test]
fn it_turns_to_the_side_it_was_told() {
    for (turn, side) in [(Turn::Left, -1.0), (Turn::Right, 1.0)] {
        for target in [0.2, 1.5, 4.0, 6.1] {
            let (mut aircraft, mut targets) = level(0.0);
            targets.heading = target;
            targets.turn = turn;
            let mut turned = 0.0;
            for _ in 0..6000 {
                let before = aircraft.heading;
                step(&mut aircraft, &MEDIUM, &targets, CALM);
                turned += wrap_half(aircraft.heading - before);
            }
            let expected = if side > 0.0 { target } else { target - TAU };
            assert!(near(turned, expected, 1e-3));
        }
    }
}

#[test]
fn a_reached_heading_is_not_circled_for() {
    let (mut aircraft, mut targets) = level(1.0);
    targets.turn = Turn::Right;
    fly(&mut aircraft, &targets, CALM, 10);
    aircraft.heading = 1.001;
    fly(&mut aircraft, &targets, CALM, 200);
    assert!(near(aircraft.heading, 1.0, 1e-3) && aircraft.bank.abs() < 0.01);
}

#[test]
fn it_lands_and_stops() {
    let mut aircraft = Aircraft::new(vec3(3000.0, -25_000.0, 1000.0), -0.5 + TAU, 90.0);
    let targets = Targets {
        heading: -0.5,
        turn: Turn::Shortest,
        altitude: 1000.0,
        speed: 85.0,
        approach: Some(NORTH),
    };
    fly(&mut aircraft, &targets, vec3(8.0, -3.0, 0.0), 12_000);
    assert!(aircraft.phase == Phase::Ground(NORTH));
    assert!(aircraft.airspeed == 0.0 && aircraft.position.z == 100.0);
    assert!(aircraft.position.x.abs() < 5.0);
    assert!(aircraft.position.y > 1000.0 && aircraft.position.y < 2500.0);
}

#[test]
fn it_ignores_the_localiser_from_behind_or_too_steep() {
    for (x, y, heading) in [(3000.0, 9000.0, -0.5), (3000.0, -20_000.0, -1.2), (3000.0, -20_000.0, 0.5), (3000.0, -20_000.0, PI)] {
        let mut aircraft = Aircraft::new(vec3(x, y, 1000.0), wrap_turn(heading), 90.0);
        let targets =
            Targets { heading, turn: Turn::Shortest, altitude: 1000.0, speed: 85.0, approach: Some(NORTH) };
        for _ in 0..4000 {
            step(&mut aircraft, &MEDIUM, &targets, CALM);
            assert!(aircraft.phase == Phase::Free);
        }
    }
}

#[test]
fn it_catches_the_glide_path_from_above_without_diving_through() {
    // 200 m above the path, and cleared far below it.
    let mut aircraft = Aircraft::new(vec3(0.0, -15_000.0, 1100.0), 0.0, 80.0);
    let targets =
        Targets { heading: 0.0, turn: Turn::Shortest, altitude: 300.0, speed: 75.0, approach: Some(NORTH) };
    let path = |aircraft: &Aircraft| 100.0 + 15.24 - 0.0524078 * aircraft.position.y;
    let mut is_caught = false;
    for _ in 0..3000 {
        step(&mut aircraft, &MEDIUM, &targets, CALM);
        assert!(aircraft.position.z > path(&aircraft) - 3.0);
        is_caught = is_caught || aircraft.phase == Phase::GlidePath(NORTH);
    }
    assert!(is_caught && near(aircraft.position.z, path(&aircraft), 1.0));
}

#[test]
fn a_cancelled_approach_frees_it() {
    let mut aircraft = Aircraft::new(vec3(0.0, -15_000.0, 800.0), 0.0, 80.0);
    let mut targets =
        Targets { heading: 1.0, turn: Turn::Shortest, altitude: 800.0, speed: 78.0, approach: Some(NORTH) };
    fly(&mut aircraft, &targets, CALM, 1000);
    assert!(aircraft.phase == Phase::GlidePath(NORTH));
    targets.approach = None;
    fly(&mut aircraft, &targets, CALM, 2000);
    assert!(aircraft.phase == Phase::Free && near(aircraft.heading, 1.0, 1e-3));
    assert!(near(aircraft.position.z, 800.0, 0.5));
}

#[test]
fn broken_states_are_repaired_and_counted() {
    let (mut aircraft, mut targets) = level(1.0);
    aircraft.position.x = f64::NAN;
    aircraft.airspeed = f64::INFINITY;
    aircraft.bank = f64::NEG_INFINITY;
    aircraft.phase = Phase::Flare(Runway { threshold: CALM, heading: f64::NAN });
    targets.heading = f64::NAN;
    targets.altitude = f64::INFINITY;
    targets.speed = f64::NAN;
    let mut traffic = Traffic::new(vec3(f64::NAN, f64::INFINITY, 0.0));
    traffic.flights.push(Flight { aircraft, performance: Performance { bank: f64::NAN, ..MEDIUM }, targets });
    for _ in 0..100 {
        traffic.step();
        assert!(traffic.flights[0].aircraft.is_sound());
    }
    assert!(traffic.repairs == 1 && traffic.tick == 100);
}

#[test]
fn the_hash_sees_each_part() {
    let (aircraft, targets) = level(1.0);
    let mut traffic = Traffic::new(CALM);
    traffic.flights.push(Flight { aircraft, performance: MEDIUM, targets });
    let first = traffic.hash();
    let mut other = traffic.clone();
    assert!(other.hash() == first);
    other.flights[0].targets.turn = Turn::Left;
    assert!(other.hash() != first);
    let mut other = traffic.clone();
    other.flights[0].aircraft.reached = Some(0.0);
    assert!(other.hash() != first);
    let mut other = traffic.clone();
    other.repairs = 1;
    assert!(other.hash() != first);
}

#[test]
fn headings_and_directions_belong_together() {
    for degrees in 0..360 {
        let heading = (degrees as f64).to_radians();
        let (east, north) = direction(heading);
        assert!(near(wrap_half(heading_of(3.0 * east, 3.0 * north) - heading), 0.0, 1e-9));
    }
    assert!(heading_of(0.0, 0.0) == 0.0);
    // West of the localiser of a landing to the north is left.
    let (ahead, right) = NORTH.seen(vec3(-200.0, -5000.0, 0.0));
    assert!(near(ahead, 5000.0, 1e-6) && near(right, -200.0, 1e-6));
}

#[test]
fn it_takes_off_and_climbs_straight_on_before_it_turns() {
    for (performance, headwind) in [(LIGHT, 0.0), (MEDIUM, 0.0), (HEAVY, 10.0), (SUPER, -3.0)] {
        let mut aircraft = Aircraft::holding(NORTH);
        let targets = Targets { heading: FRAC_PI_2, turn: Turn::Shortest, altitude: 700.0, speed: 110.0, approach: None };
        let wind = vec3(0.0, -headwind, 0.0);
        for _ in 0..200 {
            step(&mut aircraft, &performance, &targets, wind);
        }
        assert!(aircraft == Aircraft::holding(NORTH) && aircraft.position.x == 90.0);
        aircraft.phase = Phase::TakeOff(NORTH);
        let (mut rolled, mut steps) = (0.0, 0);
        while aircraft.phase != Phase::Free {
            assert!(steps < 2400);
            if aircraft.phase == Phase::TakeOff(NORTH) {
                assert!(aircraft.position.z == 100.0);
                rolled = aircraft.position.y;
            }
            step(&mut aircraft, &performance, &targets, wind);
            steps += 1;
        }
        assert!(rolled > 300.0 && rolled < 2200.0);
        assert!(aircraft.position.x.abs() < 2.0 && aircraft.position.z >= 252.0);
        for _ in 0..4000 {
            step(&mut aircraft, &performance, &targets, wind);
        }
        assert!(near(aircraft.heading, FRAC_PI_2, 1e-3) && near(aircraft.position.z, 700.0, 1.0));
    }
}
