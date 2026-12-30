//! What a controller can say, and the pilot who does it: they take a moment, read it back, and sometimes refuse.
//!
//! Orders are in whole degrees, feet and knots, as they are spoken. Any numbers may come in.

#[cfg(test)]
mod tests;
mod typed;

pub use typed::{read, Called, Mistake, Typed};

use flight::{Flight, Phase, Runway, Targets, Turn};
use math::wrap_turn;
use std::f64::consts::PI;

pub const FOOT: f64 = 0.3048;
pub const KNOT: f64 = 1852.0 / 3600.0;
pub const MILE: f64 = 1852.0;
pub const DEGREE: f64 = PI / 180.0;

/// Nobody may be sent lower or higher than this. Above it is another controller's airspace.
pub const LEAST_FEET: u32 = 2_000;
pub const MOST_FEET: u32 = 12_000;

/// Who isn't on the glide path so near to the threshold is too high to land.
const DECISION: f64 = 1.5 * MILE;
/// So near to the threshold the runway has to be free, in m. That is some 15 s before the wheels touch.
const LAST_LOOK: f64 = 1_000.0;
/// What a pilot does without being told after an approach that didn't work.
const AROUND_FEET: f64 = 4_000.0;
const AROUND_KNOTS: f64 = 200.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    /// From 1 to 360. An aircraft on the localiser leaves it for this.
    Heading { degrees: u32, turn: Turn },
    Altitude { feet: u32 },
    /// Indicated airspeed.
    Speed { knots: u32 },
    /// Cleared for the ILS approach, and to land.
    Approach,
    /// Cleared for take-off. The pilot goes as soon as nobody is on the runway or about to land on it.
    TakeOff,
}

impl Order {
    /// Whether a later order makes this one pointless.
    fn is_replaced_by(&self, later: &Order) -> bool {
        matches!(
            (self, later),
            (Order::Heading { .. }, Order::Heading { .. })
                | (Order::Altitude { .. }, Order::Altitude { .. })
                | (Order::Speed { .. }, Order::Speed { .. })
                | (Order::Approach, Order::Approach)
                | (Order::TakeOff, Order::TakeOff)
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    NoSuchHeading,
    TooLow,
    TooHigh,
    TooSlow,
    TooFast,
    OnGlidePath,
    Landing,
    /// It is on the ground, so it can't approach.
    NotFlying,
    /// It doesn't wait at the runway, so it can't take off.
    NotWaiting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    TooHigh,
    RunwayOccupied,
}

/// What a pilot says.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Word {
    /// The first call, with the altitude in feet.
    CheckIn { feet: u32 },
    Does(Order),
    Refuses(Order, Refusal),
    /// On the localiser.
    Established,
    GoesAround(Reason),
    /// Waiting at the runway.
    Ready,
    /// In the air after its take-off, on the way to this height in feet.
    Airborne { feet: u32 },
}

/// What an aircraft was told last, whether the pilot has begun with it or not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Told {
    /// From 1 to 360.
    pub degrees: u32,
    pub feet: u32,
    pub knots: u32,
    pub is_cleared: bool,
    /// For take-off.
    pub is_released: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pending {
    /// The tick at which the pilot has understood it.
    due: u64,
    order: Order,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pilot {
    /// How many ticks this one takes to react.
    delay: u64,
    pending: Vec<Pending>,
    is_established: bool,
    /// Cleared for take-off.
    is_released: bool,
    /// Whether it was on its wheels in the last step.
    was_rolling: bool,
}

/// What a pilot sees of the runway in use.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    pub runway: Runway,
    /// Nobody else is on it.
    pub is_free: bool,
    /// Nobody else is about to land on it either.
    pub may_enter: bool,
}

/// Whether an aircraft that hasn't touched down is so near to its runway that nobody may enter it any more.
pub fn is_about_to_land(phase: &Phase, position: math::Vec3) -> bool {
    match phase {
        Phase::GlidePath(runway) => runway.seen(position).0 < LAST_LOOK,
        Phase::Flare(_) => true,
        _ => false,
    }
}

/// An angle as a whole heading from 1 to 360.
pub fn degrees_of(heading: f64) -> u32 {
    let degrees = (wrap_turn(heading) / DEGREE).round() as u32;
    if degrees == 0 { 360 } else { degrees.min(360) }
}

pub fn feet_of(altitude: f64) -> u32 {
    (altitude / FOOT).round().max(0.0) as u32
}

pub fn knots_of(speed: f64) -> u32 {
    (speed / KNOT).round().max(0.0) as u32
}

impl Pilot {
    pub fn new(delay: u64) -> Pilot {
        Pilot { delay, pending: Vec::new(), is_established: false, is_released: false, was_rolling: false }
    }

    /// Takes in an order at `tick`. One of the same kind that still waits is forgotten.
    pub fn hear(&mut self, tick: u64, order: Order) {
        let mut kept = Vec::with_capacity(self.pending.len() + 1);
        for &pending in &self.pending {
            if !pending.order.is_replaced_by(&order) {
                kept.push(pending);
            }
        }
        kept.push(Pending { due: tick.saturating_add(self.delay), order });
        self.pending = kept;
    }

    pub fn told(&self, flight: &Flight) -> Told {
        let Targets { heading, altitude, speed, approach, .. } = flight.targets;
        let mut told = Told {
            degrees: degrees_of(heading),
            feet: feet_of(altitude),
            knots: knots_of(speed),
            is_cleared: approach.is_some(),
            is_released: self.is_released,
        };
        for pending in &self.pending {
            if refusal(&pending.order, flight).is_some() {
                continue;
            }
            match pending.order {
                Order::Heading { degrees, .. } => {
                    told.degrees = degrees;
                    told.is_cleared = told.is_cleared && flight.aircraft.phase == Phase::Free;
                }
                Order::Altitude { feet } => told.feet = feet,
                Order::Speed { knots } => told.knots = knots,
                Order::Approach => told.is_cleared = true,
                Order::TakeOff => told.is_released = true,
            }
        }
        told
    }

    /// Does what is due at `tick`, goes around if it has to, and adds what is said meanwhile to `words`. Call it once
    /// for each step.
    pub fn act(&mut self, tick: u64, flight: &mut Flight, field: &Field, words: &mut Vec<Word>) {
        let mut waiting = Vec::new();
        for pending in std::mem::take(&mut self.pending) {
            if pending.due > tick {
                waiting.push(pending);
                continue;
            }
            match refusal(&pending.order, flight) {
                Some(refusal) => words.push(Word::Refuses(pending.order, refusal)),
                None => {
                    match pending.order {
                        Order::TakeOff => self.is_released = true,
                        _ => follow(&pending.order, flight, &field.runway),
                    }
                    words.push(Word::Does(pending.order));
                }
            }
        }
        self.pending = waiting;

        if let Some(reason) = why_around(flight, field) {
            flight.targets = Targets {
                heading: field.runway.heading,
                turn: Turn::Shortest,
                altitude: AROUND_FEET * FOOT,
                speed: AROUND_KNOTS * KNOT,
                approach: None,
            };
            self.pending.clear();
            words.push(Word::GoesAround(reason));
        }

        let is_established = flight.targets.approach.is_some() && flight.aircraft.phase != Phase::Free;
        if is_established && !self.is_established {
            words.push(Word::Established);
        }
        self.is_established = is_established;

        if let (Phase::Holding(runway), true, true) = (flight.aircraft.phase, self.is_released, field.may_enter) {
            flight.aircraft.phase = Phase::TakeOff(runway);
        }
        let is_rolling = matches!(flight.aircraft.phase, Phase::TakeOff(_));
        if self.was_rolling && !is_rolling {
            words.push(Word::Airborne { feet: feet_of(flight.targets.altitude) });
        }
        self.was_rolling = is_rolling;
    }
}

fn refusal(order: &Order, flight: &Flight) -> Option<Refusal> {
    let phase = flight.aircraft.phase;
    if matches!(phase, Phase::Flare(_) | Phase::Ground(_)) {
        return Some(Refusal::Landing);
    }
    match *order {
        Order::Approach if phase.is_on_ground() => Some(Refusal::NotFlying),
        Order::TakeOff if !matches!(phase, Phase::Holding(_)) => Some(Refusal::NotWaiting),
        Order::Heading { degrees, .. } if degrees == 0 || degrees > 360 => Some(Refusal::NoSuchHeading),
        Order::Altitude { .. } if matches!(phase, Phase::GlidePath(_)) => Some(Refusal::OnGlidePath),
        Order::Altitude { feet } if feet < LEAST_FEET => Some(Refusal::TooLow),
        Order::Altitude { feet } if feet > MOST_FEET => Some(Refusal::TooHigh),
        Order::Speed { knots } if (knots as f64) * KNOT < flight.performance.least_speed => Some(Refusal::TooSlow),
        Order::Speed { knots } if (knots as f64) * KNOT > flight.performance.greatest_speed => Some(Refusal::TooFast),
        _ => None,
    }
}

fn follow(order: &Order, flight: &mut Flight, runway: &Runway) {
    match *order {
        Order::Heading { degrees, turn } => {
            if flight.aircraft.phase != Phase::Free {
                flight.targets.approach = None;
            }
            flight.targets.heading = wrap_turn(degrees as f64 * DEGREE);
            flight.targets.turn = turn;
        }
        Order::Altitude { feet } => flight.targets.altitude = feet as f64 * FOOT,
        Order::Speed { knots } => flight.targets.speed = knots as f64 * KNOT,
        Order::Approach => flight.targets.approach = Some(*runway),
        // The pilot waits with it until the runway is free.
        Order::TakeOff => {}
    }
}

fn why_around(flight: &Flight, field: &Field) -> Option<Reason> {
    let (ahead, _) = field.runway.seen(flight.aircraft.position);
    match flight.aircraft.phase {
        Phase::Localiser(_) if ahead < DECISION => Some(Reason::TooHigh),
        Phase::GlidePath(_) if ahead < LAST_LOOK && !field.is_free => Some(Reason::RunwayOccupied),
        _ => None,
    }
}
