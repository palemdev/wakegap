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
pub const LAST_LOOK: f64 = 1_000.0;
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
    /// Cleared for the ILS approach. Where nobody plays the tower, that is to land too.
    Approach,
    /// Cleared to land.
    Land,
    /// To give up the approach, and fly on.
    GoAround,
    /// Cleared for take-off. The pilot goes as soon as nobody is on the runway or about to land on it.
    TakeOff,
    /// Onto the runway behind whoever is ahead there, and to wait on it.
    LineUp,
    /// From the stand or the exit to where it wants to go, or on after a `Hold`.
    Taxi,
    /// To stop on the ground, and to forget a clearance for the runway that it hasn't used yet.
    Hold,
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
                | (Order::Land | Order::GoAround, Order::Land | Order::GoAround)
                | (Order::LineUp | Order::Hold, Order::LineUp | Order::Hold)
                | (Order::Taxi, Order::Taxi | Order::Hold)
                | (Order::TakeOff, Order::Hold)
                | (Order::Hold, Order::Taxi | Order::TakeOff)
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
    /// It isn't on an approach, so it can't land.
    NotApproaching,
    /// It isn't on a taxiway or a stand.
    NotTaxiing,
    /// It rolls already.
    TakingOff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    TooHigh,
    RunwayOccupied,
    /// Nobody has cleared it to land.
    NotCleared,
    /// The controller wanted it.
    Told,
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
    /// On its stand, counted from 1, and ready to be pushed back.
    ReadyAtStand { stand: u32 },
    /// It has left the runway, and waits beyond the exit.
    Vacated,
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
    /// To land.
    pub may_land: bool,
    /// Onto the runway, to wait there.
    pub may_line_up: bool,
    pub may_taxi: bool,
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
    may_land: bool,
    may_line_up: bool,
    may_taxi: bool,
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
    /// Nobody else is about to land on it or stands at its beginning, so one can line up behind whoever is further on.
    pub may_line_up: bool,
    /// Somebody plays the tower, so nobody lands without a clearance.
    pub has_tower: bool,
    /// So near to the threshold the runway has to be free, in m: `LAST_LOOK`, or more if nobody can see it.
    pub last_look: f64,
}

/// Whether an aircraft that hasn't touched down is so near to its runway that nobody may enter it any more.
pub fn is_about_to_land(phase: &Phase, position: math::Vec3, last_look: f64) -> bool {
    match phase {
        Phase::GlidePath(runway) => runway.seen(position).0 < last_look,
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
        Pilot {
            delay,
            pending: Vec::new(),
            is_established: false,
            is_released: false,
            may_land: false,
            may_line_up: false,
            may_taxi: false,
            was_rolling: false,
        }
    }

    /// Whether it does what it was cleared for: to land, to take off, to line up, and to taxi. Unlike with `told`, an order
    /// that the pilot hasn't answered yet doesn't count.
    pub fn may_land(&self) -> bool {
        self.may_land
    }

    pub fn is_released(&self) -> bool {
        self.is_released
    }

    pub fn may_line_up(&self) -> bool {
        self.may_line_up
    }

    pub fn may_taxi(&self) -> bool {
        self.may_taxi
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
            may_land: self.may_land,
            may_line_up: self.may_line_up,
            may_taxi: self.may_taxi,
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
                Order::Land => told.may_land = true,
                Order::GoAround => (told.is_cleared, told.may_land) = (false, false),
                Order::LineUp => told.may_line_up = true,
                Order::Taxi => told.may_taxi = true,
                Order::Hold => (told.is_released, told.may_line_up, told.may_taxi) = (false, false, false),
            }
        }
        told
    }

    /// Does what is due at `tick`, goes around if it has to, and adds what is said meanwhile to `words`. Call it once
    /// for each step.
    pub fn act(&mut self, tick: u64, flight: &mut Flight, field: &Field, words: &mut Vec<Word>) {
        let mut waiting = Vec::new();
        let mut is_told_around = false;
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
                        Order::Land => self.may_land = true,
                        Order::GoAround => is_told_around = true,
                        Order::LineUp => self.may_line_up = true,
                        Order::Taxi => self.may_taxi = true,
                        Order::Hold => (self.is_released, self.may_line_up, self.may_taxi) = (false, false, false),
                        _ => follow(&pending.order, flight, &field.runway),
                    }
                    // Who goes around says so below.
                    if pending.order != Order::GoAround {
                        words.push(Word::Does(pending.order));
                    }
                }
            }
        }
        self.pending = waiting;

        let reason = if is_told_around { Some(Reason::Told) } else { why_around(flight, field, self.may_land) };
        if let Some(reason) = reason {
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
        // Without an approach there is nothing to land from.
        self.may_land = self.may_land && flight.targets.approach.is_some();

        match flight.aircraft.phase {
            Phase::Holding(runway) if self.is_released && field.may_enter => flight.aircraft.phase = Phase::TakeOff(runway),
            Phase::Holding(runway) if self.may_line_up && field.may_line_up => flight.aircraft.phase = Phase::LinedUp(runway),
            Phase::LinedUp(runway) if self.is_released && field.is_free => flight.aircraft.phase = Phase::TakeOff(runway),
            _ => {}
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
        Order::TakeOff if !matches!(phase, Phase::Holding(_) | Phase::LinedUp(_)) => Some(Refusal::NotWaiting),
        Order::LineUp if !matches!(phase, Phase::Holding(_)) => Some(Refusal::NotWaiting),
        Order::Land | Order::GoAround if phase.is_on_ground() => Some(Refusal::NotFlying),
        Order::Land if flight.targets.approach.is_none() => Some(Refusal::NotApproaching),
        Order::GoAround if phase == Phase::Free => Some(Refusal::NotApproaching),
        Order::GoAround if matches!(phase, Phase::ClimbOut(_)) => Some(Refusal::NotApproaching),
        Order::Hold if matches!(phase, Phase::TakeOff(_)) => Some(Refusal::TakingOff),
        Order::Hold if !phase.is_on_ground() => Some(Refusal::NotTaxiing),
        Order::Taxi if !matches!(phase, Phase::Taxi(_)) => Some(Refusal::NotTaxiing),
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
        // The pilot remembers these, and waits with them until it is time.
        Order::TakeOff | Order::LineUp | Order::Land | Order::GoAround | Order::Taxi | Order::Hold => {}
    }
}

fn why_around(flight: &Flight, field: &Field, may_land: bool) -> Option<Reason> {
    let (ahead, _) = field.runway.seen(flight.aircraft.position);
    match flight.aircraft.phase {
        Phase::Localiser(_) if ahead < DECISION => Some(Reason::TooHigh),
        Phase::GlidePath(_) if ahead < field.last_look && !field.is_free => Some(Reason::RunwayOccupied),
        Phase::GlidePath(_) if ahead < field.last_look && field.has_tower && !may_land => Some(Reason::NotCleared),
        _ => None,
    }
}
