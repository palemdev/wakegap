//! How long things take: the way in, a take-off, and leaving the runway.

use super::Leg;
use flight::Phase;
use pilot::{KNOT, MILE};
use shift::{Craft, Shift};

/// On the way in it flies one speed up to so many miles before the runway, then the next one, and its approach speed for
/// the last miles.
const FIRST_KNOTS: f64 = 190.0;
const SECOND_FROM: f64 = 13.0;
const SECOND_KNOTS: f64 = 170.0;
const LAST_FROM: f64 = 3.7;
/// More than the rules ask for, in miles.
const MARGIN: f64 = 0.6;
/// Until an arrival has left the runway after its touch-down, in seconds, and what a departure needs from then on until the
/// next arrival may be at its last look, with that arrival's way from there.
const ROLL_OUT: f64 = 35.0;
const TAKE_OFF: f64 = 92.0;
/// Where somebody plays the tower, an arrival has the runway for so many seconds after the threshold, and the next one needs
/// it, and the pilot's answer, some seconds before that.
const ROLL_OUT_TO_EXIT: f64 = 75.0;
const LAST_LOOK: f64 = 25.0;
/// So much longer it takes on a runway that is quite wet.
const WET: f64 = 30.0;
/// The speed on the last miles of whoever is slowest there, in m/s.
const LAST_SPEED: f64 = 55.0;
/// Slower than this it leaves the runway, in m/s.
const TAXI: f64 = 8.0;

/// How long an arrival has the runway, in seconds after the threshold.
pub fn roll_out(shift: &Shift) -> f64 {
    WET * shift.wetness() + if shift.has_tower { ROLL_OUT_TO_EXIT } else { ROLL_OUT }
}

/// How much earlier than usual the runway has to be free, because nobody can see it, in seconds.
fn earlier(shift: &Shift) -> f64 {
    (shift.last_look() - pilot::LAST_LOOK) / LAST_SPEED
}

/// How long before the threshold the next one needs the runway, and the pilot's answer.
pub fn last_look(shift: &Shift) -> f64 {
    LAST_LOOK + earlier(shift)
}

/// The miles left to the threshold, from a place so far ahead of it and so far beside the final.
pub fn left(leg: Leg, ahead: f64, beside: f64) -> f64 {
    match leg {
        // The turn leads further out first.
        Leg::Out => ahead + beside + 0.8,
        Leg::Back => ahead + beside - 2.6,
        // It cuts the corner at 30 degrees.
        Leg::Base => ahead + (beside - 1.9).max(0.0),
        Leg::Final => ahead + 0.27 * beside,
    }
}

/// The wind against an aircraft on final, some 1,000 ft up, in kt.
fn headwind(shift: &Shift) -> f64 {
    let runway = shift.airport.runway;
    let (east, north) = flight::direction(runway.heading);
    let wind = shift.wind_at(runway.threshold.z + 500.0);
    -(wind.x * east + wind.y * north) / KNOT
}

/// Seconds for the last so many miles.
pub fn seconds_in(shift: &Shift, craft: &Craft, miles: f64) -> f64 {
    let wind = headwind(shift);
    let last = craft.flight.performance.approach_speed / KNOT;
    let told = craft.told().knots as f64;
    let mut seconds = 0.0;
    let mut from = 0.0;
    for (to, knots) in [(LAST_FROM, last), (SECOND_FROM, SECOND_KNOTS.min(told)), (f64::MAX, FIRST_KNOTS.min(told))] {
        let part = miles.min(to) - from;
        if part <= 0.0 {
            break;
        }
        seconds += part * MILE / ((knots - wind).max(50.0) * KNOT);
        from = to;
    }
    seconds
}

/// The seconds that have to be between the one before and this one at the threshold, so that this one is still so many
/// miles out when that one lands.
pub fn needed_gap(shift: &Shift, craft: &Craft, miles: f64) -> f64 {
    seconds_in(shift, craft, miles + MARGIN)
}

/// The same if somebody takes off between the two.
pub fn needed_for_take_off(shift: &Shift) -> f64 {
    roll_out(shift) + needed_after_that(shift)
}

/// What a departure needs before an arrival, once the runway is free.
pub fn needed_after_that(shift: &Shift) -> f64 {
    TAKE_OFF + earlier(shift)
}

/// Until the runway is free, if somebody rolls out on it.
pub fn seconds_to_vacate(shift: &Shift) -> f64 {
    let mut seconds: f64 = 0.0;
    for craft in &shift.craft {
        if let Phase::Ground(_) = craft.flight.aircraft.phase {
            seconds = seconds.max((craft.flight.aircraft.airspeed - TAXI) / (craft.flight.performance.braking * shift.grip()));
        }
    }
    seconds
}
