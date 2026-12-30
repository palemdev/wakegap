//! A shift at one airport: aircraft come in by a timetable, do what they are told, and land. The judge watches.
//!
//! The same instructions at the same ticks give the same shift to the last bit.

mod airport;
mod files;
mod foresight;
mod judging;
mod sky;
mod surface;
#[cfg(test)]
mod tests;
mod timetable;
mod wind;

pub use airport::{Airport, CallSign, Gate, HighGround, Planned, Way, AIRLINES, EDGE, FIRST};
pub use files::{aircraft, airport, fleet, moorfeld, plan, Plan, SHIFTS};
pub use foresight::{Gap, Looming};
pub use judging::{miles_behind, seconds_behind, Kind};
pub use sky::{Sky, AFTERNOON, CLEAR};
pub use surface::{on_stand, Parked};
pub use timetable::{timetable, Fleet, LEAST_NUMBER, NUMBERS};
pub use wind::{spoken, Wind};

use flight::{Aircraft, Flight, Performance, Phase, Runway, Targets, Traffic, Turn, WakeCategory};
use ground::Taxi;
use math::{vec3, wrap_half, wrap_turn, Vec3};
use occupancy::{Report, Use};
use pilot::{feet_of, is_about_to_land, Called, Field, Order, Pilot, Told, Word, DEGREE, FOOT, KNOT, LAST_LOOK, MILE};
use sky::Weather;
use std::f64::consts::PI;

/// The ticks of a second.
pub const SECOND: u64 = 20;
/// An arrival that gets further from the airport than this has left the airspace.
const BORDER: f64 = 45.0 * MILE;
/// An aircraft that has slowed to this rolls off the runway.
const TAXI: f64 = 8.0;
/// A pilot takes 2 to 4 s.
const LEAST_DELAY: u64 = 40;
const DELAYS: u32 = 5;
const DELAY_STEP: u64 = 10;
/// What a departure does after its take-off until it is told something else.
const OUT_FEET: f64 = 5_000.0;
const OUT_KNOTS: f64 = 250.0;
/// It has to pass the edge of the airspace at least so high in feet, and at most so far beside its gate, as an angle at the
/// airport: 15 degrees.
pub const LEAST_OUT: u32 = 8_000;
const BESIDE_GATE: f64 = 15.0 * DEGREE;
/// The shortest way in goes straight to a point 10 NM before the runway at some 240 kt over the ground. From there to the
/// end of the roll it takes 255 s. What an arrival needs beyond that is its delay.
const LAST_PART: f64 = 10.0 * MILE;
const LAST_SECONDS: f64 = 255.0;
const FIRST_SPEED: f64 = 240.0 * KNOT;

/// In low visibility the runway has to be free, and cleared, from so far away, in m: 2 NM. Whoever stands beside the runway
/// would bend the beam that leads down to it, and nobody can see whether it is free.
const LOW_LAST_LOOK: f64 = 2.0 * MILE;
/// Rules don't change for whoever is nearer than this on the glide path, in m.
const SETTLED: f64 = 3.0 * MILE;

/// Counts aircraft from 0 on, in the order in which they come. No two of a shift share one.
pub type Id = u32;

#[derive(Clone, Debug, PartialEq)]
pub struct Craft {
    pub id: Id,
    pub call: CallSign,
    pub flight: Flight,
    pub pilot: Pilot,
    /// While it is on a stand or a taxiway, in a shift in which somebody plays the tower.
    pub taxi: Option<Taxi>,
    /// The gate that a departure has to leave by, as a place in the airport's list.
    pub gate: Option<usize>,
    /// The tick at which it came or was ready.
    pub came: u64,
    /// The least time that it could take from there, in seconds.
    least: f64,
}

impl Craft {
    pub fn told(&self) -> Told {
        self.pilot.told(&self.flight)
    }

    pub fn is_on_ground(&self) -> bool {
        self.flight.aircraft.phase.is_on_ground()
    }

    /// It waits beside the runway for its take-off.
    pub fn is_waiting(&self) -> bool {
        matches!(self.flight.aircraft.phase, Phase::Holding(_))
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

/// Two aircraft that came too close, or one that was too low.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Incident {
    pub kind: Kind,
    /// The lower one first. Both are the same if it is about the ground.
    pub between: (Id, Id),
    pub calls: (CallSign, CallSign),
    pub from: u64,
    /// `None` while they still are.
    pub to: Option<u64>,
}

/// An aircraft that has done what it came for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Done {
    pub call: CallSign,
    pub is_arrival: bool,
    /// How much longer it took than it had to, in seconds. For a departure that is the wait for its take-off.
    pub delay: u64,
}

/// The last take-off, for the wake that it left on the runway.
#[derive(Clone, Copy, Debug, PartialEq)]
struct LastRoll {
    tick: u64,
    id: Id,
    call: CallSign,
    wake: WakeCategory,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shift {
    /// Steps since the start.
    pub tick: u64,
    pub airport: Airport,
    /// The velocity of the air near the ground now.
    pub ground_wind: Vec3,
    pub craft: Vec<Craft>,
    pub said: Vec<Said>,
    pub incidents: Vec<Incident>,
    pub landed: u32,
    /// How many departures left by their gates.
    pub departed: u32,
    /// How many left the airspace in another way.
    pub lost: u32,
    pub gone_around: u32,
    /// In the order in which they landed and took off.
    pub done: Vec<Done>,
    /// Every order with its tick. With these and the timetable, `replay` gives the same shift.
    pub orders: Vec<(u64, Id, Order)>,
    winds: Vec<Wind>,
    weather: Weather,
    /// Somebody plays the tower: aircraft taxi, and nobody lands without a clearance.
    pub has_tower: bool,
    pub parked: Vec<Parked>,
    /// The runway's state, which only `occupancy` changes.
    uses: Vec<Use>,
    reports: Vec<Report>,
    /// How many of these became incidents.
    told_reports: usize,
    /// The departures that are due and have no aircraft yet, with their ticks.
    late: Vec<(usize, u64)>,
    timetable: Vec<Planned>,
    /// How many of these have come.
    come: usize,
    last_roll: Option<LastRoll>,
}

impl Shift {
    /// The first one, on the plan of `FIRST`.
    pub fn first() -> Shift {
        Shift::new(Airport::bare(), &FIRST, &[])
    }

    /// One of `SHIFTS`, with the timetable that this seed gives. It fails if one of the game's own files is wrong, or if
    /// there is no such shift.
    pub fn load(number: usize, seed: u64) -> Result<Shift, String> {
        let text = SHIFTS.get(number).ok_or_else(|| format!("there is no shift {number}"))?;
        let plan = plan(text).map_err(|error| format!("shift {number}, {error}"))?;
        let airport = moorfeld().map_err(|error| format!("moorfeld.airport, {error}"))?;
        let fleet = fleet().map_err(|error| format!("an aircraft's file, {error}"))?;
        let timetable = timetable(&plan, &airport, &fleet, seed);
        let shift = Shift::new(airport, &timetable, &plan.winds);
        let shift = shift.with_sky(plan.start, &plan.skies);
        Ok(if plan.has_tower { shift.with_tower() } else { shift })
    }

    /// The timetable and the winds have to be in the order of their times, or some come later than they say.
    pub fn new(airport: Airport, timetable: &[Planned], winds: &[Wind]) -> Shift {
        Shift {
            tick: 0,
            airport,
            ground_wind: wind::wind_at(winds, 0.0),
            craft: Vec::new(),
            said: Vec::new(),
            incidents: Vec::new(),
            landed: 0,
            departed: 0,
            lost: 0,
            gone_around: 0,
            done: Vec::new(),
            orders: Vec::new(),
            winds: winds.to_vec(),
            weather: Weather::new(AFTERNOON, &[]),
            has_tower: false,
            parked: Vec::new(),
            uses: Vec::new(),
            reports: Vec::new(),
            told_reports: 0,
            late: Vec::new(),
            timetable: timetable.to_vec(),
            come: 0,
            last_roll: None,
        }
    }

    /// The same one, but somebody plays the tower. Only before its first step.
    pub fn with_tower(mut self) -> Shift {
        self.has_tower = true;
        self.prepare();
        self
    }

    /// The same one, but it begins at this hour, from 0 to 24, and has this weather, in the order of its times. Only before its
    /// first step.
    pub fn with_sky(mut self, start: f64, skies: &[Sky]) -> Shift {
        self.weather = Weather::new(start, skies);
        self
    }

    /// The hour now, from 0 to 24.
    pub fn hour(&self) -> f64 {
        (self.weather.start + self.tick as f64 / (3600 * SECOND) as f64) % 24.0
    }

    pub fn sky(&self) -> Sky {
        self.weather.now
    }

    /// How wet the runway is, from 0 to 1, and how much of its braking an aircraft has left on it.
    pub fn wetness(&self) -> f64 {
        self.weather.wet
    }

    pub fn grip(&self) -> f64 {
        self.weather.grip()
    }

    /// The rules for low visibility are in force.
    pub fn is_low_visibility(&self) -> bool {
        self.weather.is_low
    }

    /// So near to the threshold in m, the runway has to be free, and somebody cleared to land on it.
    pub fn last_look(&self) -> f64 {
        if self.weather.is_low { LOW_LAST_LOOK } else { LAST_LOOK }
    }

    /// The same shift from its beginning.
    pub fn again(&self) -> Shift {
        let shift = Shift::new(self.airport.clone(), &self.timetable, &self.winds).with_sky(self.weather.start, &self.weather.skies);
        if self.has_tower { shift.with_tower() } else { shift }
    }

    /// Plays this shift again up to the present tick, with the same orders.
    pub fn replay(&self) -> Shift {
        self.before(self.tick)
    }

    /// Plays this shift again up to an earlier tick.
    pub fn before(&self, tick: u64) -> Shift {
        let mut shift = self.again();
        let mut next = 0;
        while shift.tick < tick.min(self.tick) {
            while next < self.orders.len() && self.orders[next].0 <= shift.tick {
                let (_, id, order) = self.orders[next];
                shift.instruct(id, order);
                next += 1;
            }
            shift.step();
        }
        shift
    }

    /// The velocity of the air at a height above the sea in m.
    pub fn wind_at(&self, altitude: f64) -> Vec3 {
        wind::higher(self.ground_wind, altitude - self.airport.runway.threshold.z)
    }

    /// The seconds until the wake of the last take-off has left the runway for this one.
    pub fn wake_wait(&self, craft: &Craft) -> u64 {
        let Some(last) = self.last_roll else { return 0 };
        let needed = seconds_behind(last.wake, craft.flight.performance.wake) * SECOND;
        needed.saturating_sub(self.tick.saturating_sub(last.tick)).div_ceil(SECOND)
    }

    /// How many departures the whole shift has.
    pub fn planned_departures(&self) -> usize {
        self.timetable.iter().filter(|planned| matches!(planned.way, Way::Out { .. })).count()
    }

    /// The mean delay of those that have landed or taken off, in seconds.
    pub fn mean_delay(&self) -> u64 {
        let sum: u64 = self.done.iter().map(|done| done.delay).sum();
        if self.done.is_empty() { 0 } else { sum / self.done.len() as u64 }
    }

    /// Whom somebody calls. A number alone will do if only one has it.
    pub fn called(&self, called: &Called) -> Option<Id> {
        let mut found = self.craft.iter().filter(|craft| {
            craft.call.number == called.number && (called.code.is_empty() || called.code == craft.call.code)
        });
        let first = found.next()?.id;
        if found.next().is_none() { Some(first) } else { None }
    }

    /// How many aircraft the whole shift has.
    pub fn planned(&self) -> usize {
        self.timetable.len()
    }

    /// Whether all have come and gone.
    pub fn is_over(&self) -> bool {
        self.come == self.timetable.len() && self.craft.is_empty() && self.late.is_empty()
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
                self.orders.push((self.tick, id, order));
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
        if self.tick % SECOND == 0 && !self.winds.is_empty() {
            self.ground_wind = wind::wind_at(&self.winds, (self.tick / SECOND) as f64);
        }
        let runway = self.airport.runway;
        if self.tick % SECOND == 0 {
            let is_near = self.craft.iter().any(|craft| is_about_to_land(&craft.flight.aircraft.phase, craft.flight.aircraft.position, SETTLED));
            self.weather.pass(self.tick / SECOND, is_near);
        }
        let (last_look, grip) = (self.last_look(), self.grip());
        let mut words = Vec::new();
        for i in 0..self.craft.len() {
            let is_free = !self.craft.iter().enumerate().any(|(j, craft)| j != i && craft.is_on_runway());
            let is_landing = |craft: &Craft| is_about_to_land(&craft.flight.aircraft.phase, craft.flight.aircraft.position, last_look);
            let is_clear = !self.craft.iter().any(is_landing);
            let may_line_up = is_clear && self.has_room_to_line_up(i);
            let field = Field { runway, is_free, may_enter: is_free && is_clear, may_line_up, has_tower: self.has_tower, last_look };
            let wind = self.wind_at(self.craft[i].flight.aircraft.position.z);
            let craft = &mut self.craft[i];
            let was_rolling = matches!(craft.flight.aircraft.phase, Phase::TakeOff(_));
            craft.pilot.act(self.tick, &mut craft.flight, &field, &mut words);
            let is_entering = !was_rolling && matches!(craft.flight.aircraft.phase, Phase::TakeOff(_));
            let Flight { aircraft, performance, targets } = &mut craft.flight;
            // In the dry this is the same number, to the last bit.
            let braked = Performance { braking: performance.braking * grip, ..*performance };
            flight::step(aircraft, &braked, targets, wind);
            let feet = feet_of(aircraft.position.z);
            for word in words.drain(..) {
                if matches!(word, Word::GoesAround(_)) {
                    self.gone_around += 1;
                }
                self.said.push(Said { tick: self.tick, call: craft.call, voice: Voice::Pilot(word), feet });
            }
            if is_entering {
                self.begin_roll(i);
            }
        }
        if self.has_tower {
            self.taxi();
            self.watch_runway();
        }
        self.leave();
        self.tick = self.tick.saturating_add(1);
        if self.tick % SECOND == 0 {
            self.judge();
        }
    }

    /// A pilot speaks.
    fn say(&mut self, i: usize, word: Word) {
        let craft = &self.craft[i];
        let feet = feet_of(craft.flight.aircraft.position.z);
        self.said.push(Said { tick: self.tick, call: craft.call, voice: Voice::Pilot(word), feet });
    }

    fn begin_roll(&mut self, i: usize) {
        let too_early = self.wake_wait(&self.craft[i]) > 0;
        let craft = &self.craft[i];
        if let (true, Some(last)) = (too_early, self.last_roll) {
            self.incidents.push(Incident {
                kind: Kind::Wake,
                between: (last.id.min(craft.id), last.id.max(craft.id)),
                calls: (last.call, craft.call),
                from: self.tick,
                to: Some(self.tick),
            });
        }
        let delay = (self.tick.saturating_sub(craft.came) / SECOND).saturating_sub(craft.least as u64);
        self.done.push(Done { call: craft.call, is_arrival: false, delay });
        self.last_roll = Some(LastRoll { tick: self.tick, id: craft.id, call: craft.call, wake: craft.flight.performance.wake });
    }

    fn enter(&mut self) {
        while self.come < self.timetable.len() && self.timetable[self.come].second * SECOND <= self.tick {
            let Planned { call, performance, way, .. } = self.timetable[self.come];
            if self.has_tower && matches!(way, Way::Out { .. }) {
                self.late.push((self.come, self.tick));
                self.come += 1;
                continue;
            }
            let id = self.come as Id;
            let runway = self.airport.runway;
            let (aircraft, targets, gate, least, word) = match way {
                Way::In { bearing, miles, feet, knots } => {
                    let bearing = bearing as f64 * DEGREE;
                    let (east, north) = flight::direction(bearing);
                    let far = miles as f64 * MILE;
                    let (altitude, speed) = (feet as f64 * FOOT, knots as f64 * KNOT);
                    // Straight to the airport, and on beyond it if nobody says anything.
                    let heading = wrap_turn(bearing + PI);
                    let position = vec3(runway.threshold.x + east * far, runway.threshold.y + north * far, altitude);
                    let aircraft = Aircraft::new(position, heading, flight::true_airspeed(speed, altitude));
                    let targets = Targets { heading, turn: Turn::Shortest, altitude, speed, approach: None };
                    (aircraft, targets, None, shortest(&runway, position), Word::CheckIn { feet })
                }
                Way::Out { gate } => {
                    let (altitude, speed) = (OUT_FEET * FOOT, (OUT_KNOTS * KNOT).min(performance.greatest_speed));
                    let targets = Targets { heading: runway.heading, turn: Turn::Shortest, altitude, speed, approach: None };
                    (Aircraft::holding(runway), targets, Some(gate), 0.0, Word::Ready)
                }
            };
            let feet = feet_of(aircraft.position.z);
            let delay = LEAST_DELAY + DELAY_STEP * (call.number % DELAYS) as u64;
            let flight = Flight { aircraft, performance, targets };
            self.craft.push(Craft { id, call, flight, pilot: Pilot::new(delay), taxi: None, gate, came: self.tick, least });
            self.said.push(Said { tick: self.tick, call, voice: Voice::Pilot(word), feet });
            self.come += 1;
        }
        self.enter_from_stands();
    }

    /// The departures that are due, as soon as there is an aircraft for each.
    fn enter_from_stands(&mut self) {
        for (line, due) in std::mem::take(&mut self.late) {
            let Way::Out { gate } = self.timetable[line].way else { continue };
            let Some(parked) = self.take_parked(line, due) else {
                self.late.push((line, due));
                continue;
            };
            let runway = self.airport.runway;
            let (aircraft, taxi) = surface::at_stand(runway, parked.stand);
            // The airline is that of the aircraft, and the number that of the timetable.
            let call = CallSign { number: self.timetable[line].call.number, ..parked.call };
            let performance = parked.performance;
            let (altitude, speed) = (OUT_FEET * FOOT, (OUT_KNOTS * KNOT).min(performance.greatest_speed));
            let targets = Targets { heading: runway.heading, turn: Turn::Shortest, altitude, speed, approach: None };
            let delay = LEAST_DELAY + DELAY_STEP * (call.number % DELAYS) as u64;
            let least = taxi.least_seconds();
            self.craft.push(Craft {
                id: line as Id,
                call,
                flight: Flight { aircraft, performance, targets },
                pilot: Pilot::new(delay),
                taxi: Some(taxi),
                gate: Some(gate),
                came: self.tick,
                least,
            });
            self.say(self.craft.len() - 1, Word::ReadyAtStand { stand: parked.stand as u32 + 1 });
        }
    }

    fn leave(&mut self) {
        let mut i = 0;
        while i < self.craft.len() {
            let craft = &self.craft[i];
            let aircraft = &craft.flight.aircraft;
            let from = aircraft.position - self.airport.runway.threshold;
            let far = (from.x * from.x + from.y * from.y).sqrt();
            let is_landed = !self.has_tower && matches!(aircraft.phase, Phase::Ground(_)) && aircraft.airspeed <= TAXI;
            let edge = if craft.gate.is_some() { EDGE * MILE } else { BORDER };
            if is_landed {
                self.landed += 1;
                let seconds = (self.tick.saturating_sub(craft.came) / SECOND) as f64;
                let delay = (seconds - craft.least).max(0.0) as u64;
                self.done.push(Done { call: craft.call, is_arrival: true, delay });
            } else if craft.is_on_ground() || far <= edge {
                i += 1;
                continue;
            } else if self.is_at_gate(craft) {
                self.departed += 1;
            } else {
                self.lost += 1;
            }
            self.craft.remove(i);
        }
    }

    /// Whether a departure at the edge of the airspace leaves it as it should.
    fn is_at_gate(&self, craft: &Craft) -> bool {
        let Some(gate) = craft.gate.and_then(|gate| self.airport.gates.get(gate)) else { return false };
        let from = craft.flight.aircraft.position - self.airport.runway.threshold;
        let beside = wrap_half(flight::heading_of(from.x, from.y) - gate.bearing);
        beside.abs() <= BESIDE_GATE && feet_of(craft.flight.aircraft.position.z) >= LEAST_OUT
    }

    /// Whoever is on the ground no longer counts.
    fn judge(&mut self) {
        let airborne: Vec<&Craft> = self.craft.iter().filter(|craft| !craft.is_on_ground()).collect();
        let mut now = judging::judge(&airborne, |place| self.airport.lowest(place));
        for incident in self.incidents.iter_mut().filter(|incident| incident.to.is_none() && incident.kind != Kind::Runway) {
            match now.remove(&incident.between) {
                // Who gets nearer still was in the wake before, and that is one incident.
                Some(Kind::Near) => incident.kind = Kind::Near,
                Some(_) => {}
                None => incident.to = Some(self.tick),
            }
        }
        for (between, kind) in now {
            let (Some(one), Some(other)) = (self.find(between.0), self.find(between.1)) else { continue };
            let calls = (one.call, other.call);
            self.incidents.push(Incident { kind, between, calls, from: self.tick, to: None });
        }
    }

    /// A fingerprint of where everything is and what the score is, so that two runs can be compared. What a pilot has
    /// heard and not yet done shows in it only once it is done.
    pub fn hash(&self) -> u64 {
        let mut flights = Vec::with_capacity(self.craft.len());
        for craft in &self.craft {
            flights.push(craft.flight);
        }
        let score = [self.landed + self.departed, self.lost, self.gone_around, self.incidents.len() as u32];
        let mut repairs = 0u64;
        for part in score {
            repairs = repairs.wrapping_mul(65_536).wrapping_add(part as u64);
        }
        Traffic { tick: self.tick, wind: self.ground_wind, flights, repairs }.hash()
    }
}

/// The least seconds from a place to the end of the landing roll.
fn shortest(runway: &Runway, position: Vec3) -> f64 {
    let (east, north) = flight::direction(runway.heading);
    let x = position.x - (runway.threshold.x - east * LAST_PART);
    let y = position.y - (runway.threshold.y - north * LAST_PART);
    (x * x + y * y).sqrt() / FIRST_SPEED + LAST_SECONDS
}
