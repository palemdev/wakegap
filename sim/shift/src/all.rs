//! A shift at one airport: aircraft come in by a timetable, do what they are told, and land. The judge watches.
//!
//! The same instructions at the same ticks give the same shift to the last bit.

mod airport;
#[cfg(test)]
mod tests;

pub use airport::{Airport, Arrival, CallSign, ELEVATION, FIRST, MOORFELD};

use flight::{Aircraft, Flight, Phase, Targets, Traffic, Turn};
use math::{vec3, wrap_turn, Vec3};
use pilot::{feet_of, Order, Pilot, Told, Word, DEGREE, FOOT, KNOT, MILE};
use separation::{conflicts, Place, RADAR_LIMIT};
use std::f64::consts::PI;

/// The ticks of a second.
pub const SECOND: u64 = 20;
/// Who gets further from the airport than this has left the airspace.
const BORDER: f64 = 45.0 * MILE;
/// An aircraft that has slowed to this rolls off the runway.
const TAXI: f64 = 8.0;
/// A pilot takes 2 to 4 s.
const LEAST_DELAY: u64 = 40;
const DELAYS: u32 = 5;
const DELAY_STEP: u64 = 10;

/// Counts aircraft from 0 on, in the order in which they come. No two of a shift share one.
pub type Id = u32;

#[derive(Clone, Debug, PartialEq)]
pub struct Craft {
    pub id: Id,
    pub call: CallSign,
    pub flight: Flight,
    pub pilot: Pilot,
}

impl Craft {
    pub fn told(&self) -> Told {
        self.pilot.told(&self.flight)
    }

    pub fn is_on_ground(&self) -> bool {
        matches!(self.flight.aircraft.phase, Phase::Ground(_))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Voice {
    Controller(Order),
    Pilot(Word),
}

/// What was said on the radio.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Said {
    pub tick: u64,
    /// The aircraft that spoke or was spoken to.
    pub call: CallSign,
    pub voice: Voice,
    /// How high it was, in feet.
    pub feet: u32,
}

/// Two aircraft that came too close.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Incident {
    /// The lower one first.
    pub between: (Id, Id),
    pub calls: (CallSign, CallSign),
    pub from: u64,
    /// `None` while they still are.
    pub to: Option<u64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shift {
    /// Steps since the start.
    pub tick: u64,
    pub airport: Airport,
    pub wind: Vec3,
    pub craft: Vec<Craft>,
    pub said: Vec<Said>,
    pub incidents: Vec<Incident>,
    pub landed: u32,
    /// How many left the airspace without landing.
    pub lost: u32,
    pub gone_around: u32,
    timetable: Vec<Arrival>,
    /// How many of these have come.
    come: usize,
}

impl Shift {
    /// The first one, on the plan of `FIRST`.
    pub fn first() -> Shift {
        Shift::new(MOORFELD, &FIRST, vec3(0.0, 0.0, 0.0))
    }

    /// The timetable has to be in the order of its times, or some come later than it says. `wind` is the velocity of the
    /// air.
    pub fn new(airport: Airport, timetable: &[Arrival], wind: Vec3) -> Shift {
        Shift {
            tick: 0,
            airport,
            wind,
            craft: Vec::new(),
            said: Vec::new(),
            incidents: Vec::new(),
            landed: 0,
            lost: 0,
            gone_around: 0,
            timetable: timetable.to_vec(),
            come: 0,
        }
    }

    /// How many aircraft the whole shift has.
    pub fn planned(&self) -> usize {
        self.timetable.len()
    }

    /// Whether all have come and gone.
    pub fn is_over(&self) -> bool {
        self.come == self.timetable.len() && self.craft.is_empty()
    }

    pub fn find(&self, id: Id) -> Option<&Craft> {
        self.craft.iter().find(|craft| craft.id == id)
    }

    /// Whether an aircraft is too close to another one now.
    pub fn is_too_close(&self, id: Id) -> bool {
        self.incidents.iter().any(|incident| incident.to.is_none() && (incident.between.0 == id || incident.between.1 == id))
    }

    /// The controller speaks. False if nobody with this number is there any more.
    pub fn instruct(&mut self, id: Id, order: Order) -> bool {
        for craft in self.craft.iter_mut() {
            if craft.id == id {
                craft.pilot.hear(self.tick, order);
                let feet = feet_of(craft.flight.aircraft.position.z);
                self.said.push(Said { tick: self.tick, call: craft.call, voice: Voice::Controller(order), feet });
                return true;
            }
        }
        false
    }

    /// Moves everything on by `flight::STEP`.
    pub fn step(&mut self) {
        self.enter();
        let runway = self.airport.runway;
        let mut words = Vec::new();
        for i in 0..self.craft.len() {
            let is_free = !self.craft.iter().any(Craft::is_on_ground);
            let craft = &mut self.craft[i];
            craft.pilot.act(self.tick, &mut craft.flight, &runway, is_free, &mut words);
            let Flight { aircraft, performance, targets } = &mut craft.flight;
            flight::step(aircraft, performance, targets, self.wind);
            let feet = feet_of(aircraft.position.z);
            for word in words.drain(..) {
                if matches!(word, Word::GoesAround(_)) {
                    self.gone_around += 1;
                }
                self.said.push(Said { tick: self.tick, call: craft.call, voice: Voice::Pilot(word), feet });
            }
        }
        self.leave();
        self.tick = self.tick.saturating_add(1);
        if self.tick % SECOND == 0 {
            self.judge();
        }
    }

    fn enter(&mut self) {
        while self.come < self.timetable.len() && self.timetable[self.come].second * SECOND <= self.tick {
            let arrival = self.timetable[self.come];
            let id = self.come as Id;
            let (east, north) = flight::direction(arrival.bearing as f64 * DEGREE);
            let far = arrival.miles as f64 * MILE;
            let centre = self.airport.runway.threshold;
            let altitude = arrival.feet as f64 * FOOT;
            let speed = arrival.knots as f64 * KNOT;
            // Straight to the airport, and on beyond it if nobody says anything.
            let heading = wrap_turn(arrival.bearing as f64 * DEGREE + PI);
            let position = vec3(centre.x + east * far, centre.y + north * far, altitude);
            let aircraft = Aircraft::new(position, heading, flight::true_airspeed(speed, altitude));
            let targets = Targets { heading, turn: Turn::Shortest, altitude, speed, approach: None };
            let delay = LEAST_DELAY + DELAY_STEP * (arrival.call.number % DELAYS) as u64;
            let flight = Flight { aircraft, performance: arrival.performance, targets };
            self.craft.push(Craft { id, call: arrival.call, flight, pilot: Pilot::new(delay) });
            let voice = Voice::Pilot(Word::CheckIn { feet: arrival.feet });
            self.said.push(Said { tick: self.tick, call: arrival.call, voice, feet: arrival.feet });
            self.come += 1;
        }
    }

    fn leave(&mut self) {
        let centre = self.airport.runway.threshold;
        let mut i = 0;
        while i < self.craft.len() {
            let aircraft = &self.craft[i].flight.aircraft;
            let (x, y) = (aircraft.position.x - centre.x, aircraft.position.y - centre.y);
            if self.craft[i].is_on_ground() {
                if aircraft.airspeed > TAXI {
                    i += 1;
                    continue;
                }
                self.landed += 1;
            } else if x * x + y * y <= BORDER * BORDER {
                i += 1;
                continue;
            } else {
                self.lost += 1;
            }
            self.craft.remove(i);
        }
    }

    /// Whoever is on the ground no longer counts.
    fn judge(&mut self) {
        let (mut places, mut who) = (Vec::new(), Vec::new());
        for craft in &self.craft {
            if !craft.is_on_ground() {
                places.push(place_of(craft.flight.aircraft.position));
                who.push((craft.id, craft.call));
            }
        }
        let mut now = Vec::new();
        for (one, other) in conflicts(RADAR_LIMIT, &places) {
            now.push((who[one], who[other]));
        }
        for incident in self.incidents.iter_mut() {
            if incident.to.is_none() && !now.iter().any(|(one, other)| incident.between == (one.0, other.0)) {
                incident.to = Some(self.tick);
            }
        }
        for (one, other) in now {
            let between = (one.0, other.0);
            if !self.incidents.iter().any(|incident| incident.to.is_none() && incident.between == between) {
                self.incidents.push(Incident { between, calls: (one.1, other.1), from: self.tick, to: None });
            }
        }
    }

    /// A fingerprint of where everything is and what the score is, so that two runs can be compared. What a pilot has
    /// heard and not yet done shows in it only once it is done.
    pub fn hash(&self) -> u64 {
        let mut flights = Vec::with_capacity(self.craft.len());
        for craft in &self.craft {
            flights.push(craft.flight);
        }
        let score = [self.landed, self.lost, self.gone_around, self.incidents.len() as u32];
        let mut repairs = 0u64;
        for part in score {
            repairs = repairs.wrapping_mul(65_536).wrapping_add(part as u64);
        }
        Traffic { tick: self.tick, wind: self.wind, flights, repairs }.hash()
    }
}

/// In whole metres and feet, as the judge wants it.
fn place_of(position: Vec3) -> Place {
    Place { x: position.x.round() as i32, y: position.y.round() as i32, altitude: (position.z / FOOT).round() as i32 }
}
