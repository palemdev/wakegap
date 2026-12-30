//! An aircraft as a point that follows targets: a heading, an altitude, a speed, or a runway's approach. It also takes
//! off.
//!
//! x is east, y north and z up. A heading is clockwise from north, and only this crate turns one into axes. Everything
//! is in m, m/s and radians. Nothing here panics, whatever the numbers.
//!
//! **What moves it:** the bank turns it as in a coordinated turn, and the bank, the vertical speed and the airspeed
//! change at limited rates. The airspeed counts as horizontal, which on a glide path of 3 degrees is 0.14% too fast.
//! There are no forces, so a climb costs no speed and a turn no height.

mod air;
mod approach;
mod departure;
mod guide;
mod hash;
mod performance;
#[cfg(test)]
mod tests;
mod traffic;

use elementary::{atan, atan2, cos, sin, sin_cos};
use math::{clamp, clamp_finite, is_within, toward, vec3, wrap_half, wrap_turn, Vec3};
use std::f64::consts::TAU;

pub use air::{indicated, true_airspeed};
pub use performance::{Performance, WakeCategory, HEAVY, LIGHT, MEDIUM, SUPER};
pub use traffic::{Flight, Traffic};

use approach::Place;
use guide::closing;

/// How far east and north one gets for each metre in a direction.
pub fn direction(heading: f64) -> (f64, f64) {
    sin_cos(heading)
}

/// The heading that leads so far east and north. North if both are 0.
pub fn heading_of(east: f64, north: f64) -> f64 {
    wrap_turn(atan2(east, north))
}

/// The length of a step in seconds. Time is a count of steps, never a sum of seconds.
pub const STEP: f64 = 0.05;

const GRAVITY: f64 = 9.80665;
/// How fast it rolls: 5 degrees a second.
const ROLL_RATE: f64 = 0.08726646259971647;
/// The share of the roll rate that a turn's end is planned with, so that some is left to correct.
const PLANNED_ROLL: f64 = 0.8;
/// How a turn's last degrees fade out, in 1/s.
const HEADING_GAIN: f64 = 0.5;
/// So near to its heading (3 degrees) a turn to a given side is over, and what is left goes the shorter way.
const TURN_DONE: f64 = 0.05235987755982988;
/// The greatest change of the vertical speed in m/s^2, what the end of a climb is planned with, and its fading in 1/s.
const LIFT: f64 = 1.0;
const PLANNED_LIFT: f64 = 0.7;
const HEIGHT_GAIN: f64 = 0.3;
/// The same change while it flares.
const FLARE_LIFT: f64 = 2.0;
const SPEED_GAIN: f64 = 0.5;

/// What a state may hold. Beyond this it is broken, and gets repaired.
const FARTHEST: f64 = 1.0e7;
const LOWEST: f64 = -500.0;
const HIGHEST: f64 = 15_000.0;
const FASTEST: f64 = 500.0;
const STEEPEST: f64 = 100.0;
const GREATEST_BANK: f64 = 1.0;
const STRONGEST_WIND: f64 = 100.0;
/// No target is above this.
const CEILING: f64 = 12_500.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aircraft {
    pub position: Vec3,
    /// Where the nose points, clockwise from north, from 0 to a whole turn.
    pub heading: f64,
    /// True airspeed. On the ground it is the speed over the ground.
    pub airspeed: f64,
    /// Positive upwards.
    pub vertical_speed: f64,
    /// Positive to the right.
    pub bank: f64,
    pub phase: Phase,
    /// The heading target that the present one has already reached, if any. Its turn's side no longer matters then,
    /// or a correction of a tenth of a degree could become a full circle.
    pub reached: Option<f64>,
}

/// What the aircraft is doing, with the runway that it does it for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Phase {
    /// It follows the targets, and looks out for the localiser if it has an approach.
    Free,
    /// On the localiser or turning onto it, at its target altitude.
    Localiser(Runway),
    GlidePath(Runway),
    Flare(Runway),
    /// It has touched down, and slows until it stands. It stays there.
    Ground(Runway),
    /// It waits beside the runway until somebody makes this a `TakeOff`.
    Holding(Runway),
    /// It goes out onto the runway, turns along it and waits there.
    LinedUp(Runway),
    /// It goes out onto the runway and rolls.
    TakeOff(Runway),
    /// It is in the air, and goes straight on up to 500 ft above the runway.
    ClimbOut(Runway),
    /// Somebody else moves it on the ground.
    Taxi(Runway),
}

/// One direction of a runway.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Runway {
    /// The middle of the threshold, on the ground.
    pub threshold: Vec3,
    /// The direction of a landing, clockwise from north.
    pub heading: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Turn {
    Left,
    Right,
    Shortest,
}

/// What a controller asks for. A target that isn't finite means: stay as you are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Targets {
    pub heading: f64,
    pub turn: Turn,
    pub altitude: f64,
    /// Indicated airspeed. What the aircraft can't fly becomes the nearest speed that it can.
    pub speed: f64,
    /// The runway to land on. Until the aircraft is on its localiser the other targets hold, and the altitude holds
    /// until it is on the glide path.
    pub approach: Option<Runway>,
}

impl Runway {
    /// How far a place is before the threshold, and how far to the right of the localiser, looking at the runway.
    pub fn seen(&self, position: Vec3) -> (f64, f64) {
        let (east, north) = sin_cos(self.heading);
        let from = position - self.threshold;
        (-(from.x * east + from.y * north), from.x * north - from.y * east)
    }

    fn is_sound(&self) -> bool {
        let Vec3 { x, y, z } = self.threshold;
        is_within(x, -FARTHEST, FARTHEST)
            && is_within(y, -FARTHEST, FARTHEST)
            && is_within(z, LOWEST, HIGHEST)
            && self.heading.is_finite()
    }
}

impl Phase {
    pub fn runway(&self) -> Option<Runway> {
        match *self {
            Phase::Free => None,
            Phase::Localiser(runway) | Phase::GlidePath(runway) | Phase::Flare(runway) | Phase::Ground(runway) => {
                Some(runway)
            }
            Phase::Holding(runway) | Phase::LinedUp(runway) | Phase::TakeOff(runway) => Some(runway),
            Phase::ClimbOut(runway) | Phase::Taxi(runway) => Some(runway),
        }
    }

    /// On its wheels, on the runway or beside it.
    pub fn is_on_ground(&self) -> bool {
        matches!(self, Phase::Ground(_) | Phase::Holding(_) | Phase::LinedUp(_) | Phase::TakeOff(_) | Phase::Taxi(_))
    }
}

impl Aircraft {
    /// Level, with its wings level.
    pub fn new(position: Vec3, heading: f64, airspeed: f64) -> Aircraft {
        Aircraft {
            position,
            heading: wrap_turn(heading),
            airspeed,
            vertical_speed: 0.0,
            bank: 0.0,
            phase: Phase::Free,
            reached: None,
        }
    }

    /// Whether every part is a number that an aircraft can have. `step` always leaves it so.
    pub fn is_sound(&self) -> bool {
        let Vec3 { x, y, z } = self.position;
        let has_sound_runway = match self.phase.runway() {
            Some(runway) => runway.is_sound(),
            None => true,
        };
        let has_sound_heading = match self.reached {
            Some(heading) => heading.is_finite(),
            None => true,
        };
        is_within(x, -FARTHEST, FARTHEST)
            && is_within(y, -FARTHEST, FARTHEST)
            && is_within(z, LOWEST, HIGHEST)
            && is_within(self.heading, 0.0, TAU)
            && is_within(self.airspeed, 0.0, FASTEST)
            && is_within(self.vertical_speed, -STEEPEST, STEEPEST)
            && is_within(self.bank, -GREATEST_BANK, GREATEST_BANK)
            && has_sound_runway
            && has_sound_heading
    }

    /// The nearest sound state, with 0 for what isn't finite.
    fn repaired(&self) -> Aircraft {
        let Vec3 { x, y, z } = self.position;
        Aircraft {
            position: vec3(
                clamp_finite(x, -FARTHEST, FARTHEST),
                clamp_finite(y, -FARTHEST, FARTHEST),
                clamp_finite(z, LOWEST, HIGHEST),
            ),
            heading: if self.heading.is_finite() { wrap_turn(self.heading) } else { 0.0 },
            airspeed: clamp_finite(self.airspeed, 0.0, FASTEST),
            vertical_speed: clamp_finite(self.vertical_speed, -STEEPEST, STEEPEST),
            bank: clamp_finite(self.bank, -GREATEST_BANK, GREATEST_BANK),
            phase: match self.phase.runway() {
                Some(runway) if !runway.is_sound() => Phase::Free,
                _ => self.phase,
            },
            reached: None,
        }
    }

    /// The velocity over the ground. `wind` is the velocity of the air.
    pub fn ground_velocity(&self, wind: Vec3) -> Vec3 {
        if let Phase::Ground(runway) | Phase::Holding(runway) | Phase::LinedUp(runway) | Phase::TakeOff(runway) = self.phase {
            let (east, north) = sin_cos(runway.heading);
            return vec3(east * self.airspeed, north * self.airspeed, 0.0);
        }
        let (east, north) = sin_cos(self.heading);
        if let Phase::Taxi(_) = self.phase {
            return vec3(east * self.airspeed, north * self.airspeed, 0.0);
        }
        vec3(east * self.airspeed + wind.x, north * self.airspeed + wind.y, self.vertical_speed)
    }
}

/// Moves on by `STEP`. `wind` is the velocity of the air, so a wind from the west has a positive x. Its z is ignored.
///
/// A broken state is repaired first, as `is_sound` tells. A performance that makes no sense counts as `MEDIUM`, and an
/// approach to a runway that isn't finite as none.
pub fn step(aircraft: &mut Aircraft, performance: &Performance, targets: &Targets, wind: Vec3) {
    let performance = if performance.is_valid() { performance } else { &MEDIUM };
    let wind = vec3(
        clamp_finite(wind.x, -STRONGEST_WIND, STRONGEST_WIND),
        clamp_finite(wind.y, -STRONGEST_WIND, STRONGEST_WIND),
        0.0,
    );
    if !aircraft.is_sound() {
        *aircraft = aircraft.repaired();
    }
    match aircraft.phase {
        Phase::Ground(runway) => return approach::roll_out(aircraft, performance, &runway),
        Phase::Holding(_) | Phase::Taxi(_) => return,
        Phase::LinedUp(runway) => return departure::line_up(aircraft, &runway),
        Phase::TakeOff(runway) => return departure::roll(aircraft, performance, &runway, wind),
        Phase::ClimbOut(runway) => return departure::climb_out(aircraft, performance, targets, &runway, wind),
        _ => {}
    }
    let place = approach::follow(aircraft, targets, wind);
    match place {
        Some(place) => fly_approach(aircraft, performance, targets, wind, &place),
        None => fly_free(aircraft, performance, targets, wind),
    }
}

fn fly_free(aircraft: &mut Aircraft, performance: &Performance, targets: &Targets, wind: Vec3) {
    let error = heading_error(aircraft, targets);
    let climb = climb_to(aircraft, performance, targets.altitude);
    let speed = speed_target(aircraft, performance, targets.speed);
    advance(aircraft, performance, wind, Wanted { turn: error, climb, lift: LIFT, speed });
}

fn fly_approach(aircraft: &mut Aircraft, performance: &Performance, targets: &Targets, wind: Vec3, place: &Place) {
    aircraft.reached = None;
    let turn = wrap_half(place.heading(aircraft.airspeed) - aircraft.heading);
    let mut wanted = Wanted { turn, climb: 0.0, lift: LIFT, speed: 0.0 };
    let mut speed = targets.speed;
    match aircraft.phase {
        Phase::GlidePath(_) => {
            wanted.climb = place.climb_on_path();
            if place.is_time_to_slow(aircraft.airspeed, performance) {
                speed = performance.approach_speed;
            }
        }
        Phase::Flare(_) => {
            wanted.climb = place.climb_in_flare();
            wanted.lift = FLARE_LIFT;
            speed = performance.approach_speed;
        }
        _ => wanted.climb = place.held_above_path(climb_to(aircraft, performance, targets.altitude)),
    }
    wanted.speed = speed_target(aircraft, performance, speed);
    advance(aircraft, performance, wind, wanted);
    approach::touch_down(aircraft, wind);
}

struct Wanted {
    /// The angle left to turn, positive to the right.
    turn: f64,
    /// The vertical speed, and how fast it may change.
    climb: f64,
    lift: f64,
    /// True airspeed.
    speed: f64,
}

fn advance(aircraft: &mut Aircraft, performance: &Performance, wind: Vec3, wanted: Wanted) {
    // An aircraft that stands in the air is broken too, but it must not divide by zero.
    let speed = aircraft.airspeed.max(1.0);
    // Turning at `rate` takes the bank whose tangent is `rate * speed / GRAVITY`.
    let rate = closing(wanted.turn, HEADING_GAIN, PLANNED_ROLL * ROLL_RATE * GRAVITY / speed);
    let bank = clamp(atan(rate * speed / GRAVITY), -performance.bank, performance.bank);
    aircraft.bank = toward(aircraft.bank, bank, ROLL_RATE * STEP);
    let turned = GRAVITY * sin(aircraft.bank) / (cos(aircraft.bank) * speed) * STEP;

    let change = clamp(
        SPEED_GAIN * (wanted.speed - aircraft.airspeed),
        -performance.deceleration,
        performance.acceleration,
    );
    let faster = clamp(aircraft.airspeed + change * STEP, 0.0, FASTEST);
    let climb = toward(aircraft.vertical_speed, wanted.climb, wanted.lift * STEP);

    // The middle of the step stands for all of it.
    let (east, north) = sin_cos(aircraft.heading + 0.5 * turned);
    let through_air = 0.5 * (aircraft.airspeed + faster);
    let Vec3 { x, y, z } = aircraft.position;
    aircraft.position = vec3(
        clamp(x + (east * through_air + wind.x) * STEP, -FARTHEST, FARTHEST),
        clamp(y + (north * through_air + wind.y) * STEP, -FARTHEST, FARTHEST),
        clamp(z + 0.5 * (aircraft.vertical_speed + climb) * STEP, LOWEST, HIGHEST),
    );
    aircraft.heading = wrap_turn(aircraft.heading + turned);
    aircraft.airspeed = faster;
    aircraft.vertical_speed = climb;
}

/// The angle left to turn, positive to the right, on the side that the targets ask for.
fn heading_error(aircraft: &mut Aircraft, targets: &Targets) -> f64 {
    if !targets.heading.is_finite() {
        aircraft.reached = None;
        return 0.0;
    }
    let shortest = wrap_half(targets.heading - aircraft.heading);
    if shortest.abs() < TURN_DONE {
        aircraft.reached = Some(targets.heading);
    }
    if aircraft.reached == Some(targets.heading) {
        return shortest;
    }
    aircraft.reached = None;
    match targets.turn {
        Turn::Shortest => shortest,
        Turn::Right => wrap_turn(shortest),
        Turn::Left => -wrap_turn(-shortest),
    }
}

/// The vertical speed that leads to `altitude` and levels off there.
fn climb_to(aircraft: &Aircraft, performance: &Performance, altitude: f64) -> f64 {
    if !altitude.is_finite() {
        return 0.0;
    }
    let height = aircraft.position.z;
    let rate = closing(clamp(altitude, 0.0, CEILING) - height, HEIGHT_GAIN, PLANNED_LIFT);
    clamp(rate, -performance.descent_rate(height), performance.climb_rate(height))
}

/// The true airspeed for an indicated one, within what the aircraft can fly.
fn speed_target(aircraft: &Aircraft, performance: &Performance, speed: f64) -> f64 {
    let height = aircraft.position.z;
    let wanted = if speed.is_finite() { speed } else { indicated(aircraft.airspeed, height) };
    true_airspeed(clamp(wanted, performance.least_speed, performance.greatest_speed), height)
}
