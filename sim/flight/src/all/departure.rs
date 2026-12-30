//! From the holding point beside the runway into the air.
//!
//! An aircraft goes out to the middle of the runway, turns onto it, rolls until it is fast enough, and climbs straight on
//! to 500 ft before it follows its targets.

use elementary::sin_cos;
use math::{clamp, toward, vec3, wrap_half, wrap_turn, Vec3};
use std::f64::consts::FRAC_PI_2;

use super::{fly_free, true_airspeed, Aircraft, Performance, Phase, Runway, Targets, Turn, STEP};

/// From the holding point to the middle of the runway, which ICAO wants to be at least 90 m.
const HOLDING: f64 = 90.0;
/// How fast it goes there, and how near to the middle it begins to turn. The turn is at 12 degrees a second.
const TAXI: f64 = 6.0;
const TURNING: f64 = 30.0;
const SWING: f64 = 0.20943951023931953;
/// It rolls once it is this near to the middle and to the runway's heading.
const LINED_UP: f64 = 0.5;
const STRAIGHT: f64 = 0.02;
/// It lifts off at its approach speed times this.
const LIFT_OFF: f64 = 1.05;
/// Below this height above the runway it goes straight on: 500 ft.
const STRAIGHT_ON: f64 = 152.4;
/// Whatever its target is, it climbs at least so far above the runway: 1,500 ft.
const LEAST_CLIMB: f64 = 457.2;

impl Aircraft {
    /// Waits beside the beginning of a runway, to the right of it, with its nose towards it.
    pub fn holding(runway: Runway) -> Aircraft {
        let (east, north) = sin_cos(runway.heading);
        let Vec3 { x, y, z } = runway.threshold;
        // To the right of the way that it will take off.
        let position = vec3(x + HOLDING * north, y - HOLDING * east, z);
        Aircraft { phase: Phase::Holding(runway), ..Aircraft::new(position, runway.heading - FRAC_PI_2, 0.0) }
    }
}

/// Goes out to the middle of the runway and turns along it. False once it is there.
fn is_lining_up(aircraft: &mut Aircraft, runway: &Runway) -> bool {
    let (east, north) = sin_cos(runway.heading);
    let from = aircraft.position - runway.threshold;
    let offset = from.x * north - from.y * east;
    let swing = wrap_half(runway.heading - aircraft.heading);
    aircraft.vertical_speed = 0.0;
    aircraft.bank = 0.0;
    aircraft.position.z = runway.threshold.z;
    if offset.abs() > LINED_UP || swing.abs() > STRAIGHT {
        let across = toward(offset, 0.0, TAXI * STEP) - offset;
        aircraft.position = clamped(aircraft.position + vec3(across * north, -across * east, 0.0));
        if offset.abs() < TURNING {
            aircraft.heading = wrap_turn(aircraft.heading + clamp(swing, -SWING * STEP, SWING * STEP));
        }
        aircraft.airspeed = 0.0;
        return true;
    }
    false
}

pub fn line_up(aircraft: &mut Aircraft, runway: &Runway) {
    is_lining_up(aircraft, runway);
}

/// Lines up, and then rolls until it lifts off.
pub fn roll(aircraft: &mut Aircraft, performance: &Performance, runway: &Runway, wind: Vec3) {
    if is_lining_up(aircraft, runway) {
        return;
    }
    let (east, north) = sin_cos(runway.heading);
    let faster = aircraft.airspeed + performance.rolling * STEP;
    let along = 0.5 * (aircraft.airspeed + faster) * STEP;
    aircraft.position = clamped(aircraft.position + vec3(along * east, along * north, 0.0));
    aircraft.heading = wrap_turn(runway.heading);
    aircraft.airspeed = faster.min(super::FASTEST);
    let headwind = -(wind.x * east + wind.y * north);
    if faster + headwind >= true_airspeed(LIFT_OFF * performance.approach_speed, runway.threshold.z) {
        aircraft.airspeed = clamp(faster + headwind, 0.0, super::FASTEST);
        aircraft.phase = Phase::ClimbOut(*runway);
    }
}

pub fn climb_out(aircraft: &mut Aircraft, performance: &Performance, targets: &Targets, runway: &Runway, wind: Vec3) {
    let ground = runway.threshold.z;
    let altitude = if targets.altitude.is_finite() { targets.altitude.max(ground + LEAST_CLIMB) } else { ground + LEAST_CLIMB };
    let straight = Targets { heading: runway.heading, turn: Turn::Shortest, altitude, speed: targets.speed, approach: None };
    fly_free(aircraft, performance, &straight, wind);
    if aircraft.position.z >= ground + STRAIGHT_ON {
        aircraft.phase = Phase::Free;
        aircraft.reached = None;
    }
}

fn clamped(position: Vec3) -> Vec3 {
    let Vec3 { x, y, z } = position;
    let far = super::FARTHEST;
    vec3(clamp(x, -far, far), clamp(y, -far, far), z)
}
