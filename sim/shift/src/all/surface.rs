//! The ground, in shifts in which somebody plays the tower: stands, taxiing, and who may use the runway.
//!
//! Whether two may have the runway at once is for `occupancy` to say, which is proved never to miss it. What is here decides
//! from an aircraft's state what it uses the runway for, and that is only tested.
//!
//! An aircraft that has landed stays on its stand, and later leaves as one of the timetable's departures. The first
//! departures are on their stands from the start.

use super::{CallSign, Craft, Done, Id, Incident, Kind, Shift, Way, SECOND};
use flight::{Aircraft, Performance, Phase, Runway};
use ground::{nearest_stand, Span, Stage, Taxi, EXITS, STANDS};
use math::{vec3, wrap_turn, Vec3};
use occupancy::{clashes, grant, release, Use};
use pilot::{Order, Word};

/// So many of the first departures are there from the start, on these stands.
const PREPARED: [usize; 6] = [3, 6, 1, 8, 4, 10];
/// An aircraft that has landed can leave again after so many ticks.
const TURN_ROUND: u64 = 300 * SECOND;
/// A departure without an aircraft gets a new one after so many ticks.
const PATIENCE: u64 = 600 * SECOND;
/// Slower than this in m/s it turns off the runway.
const TURNS_OFF: f64 = 14.0;
/// Whoever is so far along the runway in m leaves room for another one at its beginning.
const FURTHER_ON: f64 = 300.0;

/// An aircraft on a stand that nobody is in contact with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Parked {
    pub stand: usize,
    /// Its airline and its last number, or its next one if it has a departure.
    pub call: CallSign,
    pub performance: Performance,
    pub since: u64,
    /// The line of the timetable that it leaves by, if it is known already.
    departure: Option<usize>,
}

/// From the airport's axes to the world's.
fn world(runway: &Runway, [x, y]: [f64; 2]) -> Vec3 {
    let (east, north) = flight::direction(runway.heading);
    let threshold = runway.threshold;
    vec3(threshold.x + x * east - y * north, threshold.y + x * north + y * east, threshold.z)
}

/// Where an aircraft is that is parked on a stand.
pub fn on_stand(runway: &Runway, stand: usize) -> (Vec3, f64) {
    let taxi = Taxi::parked(stand);
    (world(runway, taxi.place()), wrap_turn(runway.heading - taxi.angle()))
}

fn put(aircraft: &mut Aircraft, taxi: &Taxi, runway: &Runway) {
    aircraft.position = world(runway, taxi.place());
    aircraft.heading = wrap_turn(runway.heading - taxi.angle());
    aircraft.airspeed = taxi.speed;
    (aircraft.vertical_speed, aircraft.bank) = (0.0, 0.0);
}

/// On its stand, for a craft that has just come.
pub(super) fn at_stand(runway: Runway, stand: usize) -> (Aircraft, Taxi) {
    let taxi = Taxi::parked(stand);
    let mut aircraft = Aircraft::new(runway.threshold, 0.0, 0.0);
    aircraft.phase = Phase::Taxi(runway);
    put(&mut aircraft, &taxi, &runway);
    (aircraft, taxi)
}

impl Craft {
    pub(super) fn is_on_runway(&self) -> bool {
        matches!(self.flight.aircraft.phase, Phase::Ground(_) | Phase::TakeOff(_) | Phase::LinedUp(_))
            || self.taxi.as_ref().is_some_and(Taxi::is_on_runway)
    }

    /// What it uses the runway for, or may.
    pub(super) fn runway_use(&self) -> Option<occupancy::Kind> {
        let pilot = &self.pilot;
        match self.flight.aircraft.phase {
            Phase::TakeOff(_) => Some(occupancy::Kind::TakingOff),
            Phase::Holding(_) | Phase::LinedUp(_) if pilot.is_released() => Some(occupancy::Kind::TakingOff),
            Phase::LinedUp(_) => Some(occupancy::Kind::LinedUp),
            Phase::Holding(_) if pilot.may_line_up() => Some(occupancy::Kind::LinedUp),
            Phase::Ground(_) => Some(occupancy::Kind::RollingOut),
            Phase::Taxi(_) if self.is_on_runway() => Some(occupancy::Kind::RollingOut),
            Phase::Taxi(_) | Phase::Holding(_) => None,
            _ if pilot.may_land() => Some(occupancy::Kind::Landing),
            _ => None,
        }
    }

    /// The part of the taxiway that it has.
    fn span(&self, runway: &Runway) -> Option<Span> {
        if let Some(taxi) = &self.taxi {
            return taxi.span();
        }
        if !matches!(self.flight.aircraft.phase, Phase::Holding(_) | Phase::LinedUp(_) | Phase::TakeOff(_)) {
            return None;
        }
        let (ahead, right) = runway.seen(self.flight.aircraft.position);
        if ahead.abs() < 50.0 { Some(ground::at_runway(right)) } else { None }
    }

    /// The order that it waits for on the ground and on final, in a shift in which somebody plays the tower.
    pub fn waits_for(&self) -> Option<Order> {
        let told = self.told();
        match self.flight.aircraft.phase {
            Phase::Taxi(_) if !told.may_taxi && !self.is_on_runway() => match self.taxi.as_ref().map(|taxi| taxi.stage) {
                Some(Stage::Leaving { .. }) | None => None,
                _ => Some(Order::Taxi),
            },
            Phase::Holding(_) | Phase::LinedUp(_) if !told.is_released => Some(Order::TakeOff),
            Phase::GlidePath(_) if !told.may_land => Some(Order::Land),
            _ => None,
        }
    }
}

impl Shift {
    /// Puts the first departures on their stands.
    pub(super) fn prepare(&mut self) {
        let mut stands = PREPARED.iter();
        for (i, planned) in self.timetable.iter().enumerate() {
            if !matches!(planned.way, Way::Out { .. }) {
                continue;
            }
            let Some(&stand) = stands.next() else { break };
            self.parked.push(Parked { stand, call: planned.call, performance: planned.performance, since: 0, departure: Some(i) });
        }
    }

    /// An aircraft for a departure of the timetable: the one that is there for it, or one that has landed long enough ago.
    /// `since` is when the departure was due.
    pub(super) fn take_parked(&mut self, line: usize, since: u64) -> Option<Parked> {
        let mut found = self.parked.iter().position(|parked| parked.departure == Some(line));
        if found.is_none() {
            // They are in the order in which they came.
            found = self.parked.iter().position(|parked| parked.departure.is_none() && parked.since + TURN_ROUND <= self.tick);
        }
        if let Some(i) = found {
            return Some(self.parked.remove(i));
        }
        let planned = self.timetable[line];
        let stands = self.stands_taken();
        let stand = (0..STANDS).find(|&i| !stands[i]).filter(|_| since + PATIENCE <= self.tick)?;
        Some(Parked { stand, call: planned.call, performance: planned.performance, since: self.tick, departure: Some(line) })
    }

    fn stands_taken(&self) -> [bool; STANDS] {
        let mut taken = [false; STANDS];
        let moving = self.craft.iter().filter_map(|craft| craft.taxi.as_ref().and_then(Taxi::stand));
        for stand in moving.chain(self.parked.iter().map(|parked| parked.stand)) {
            taken[stand] = true;
        }
        taken
    }

    fn exits_taken(&self) -> [bool; EXITS.len()] {
        let mut taken = [false; EXITS.len()];
        for exit in self.craft.iter().filter_map(|craft| craft.taxi.as_ref().and_then(Taxi::exit)) {
            taken[exit] = true;
        }
        taken
    }

    /// Whether somebody can line up behind all who are on the runway now, but for this one.
    pub(super) fn has_room_to_line_up(&self, but: usize) -> bool {
        self.craft.iter().enumerate().filter(|(i, craft)| *i != but && craft.is_on_runway()).all(|(_, craft)| {
            -self.airport.runway.seen(craft.flight.aircraft.position).0 > FURTHER_ON
        })
    }

    /// Moves all on the ground by a step.
    pub(super) fn taxi(&mut self) {
        let runway = self.airport.runway;
        for i in 0..self.craft.len() {
            self.turn_off(i);
            let others: Vec<Span> =
                self.craft.iter().enumerate().filter(|(j, _)| *j != i).filter_map(|(_, craft)| craft.span(&runway)).collect();
            let craft = &mut self.craft[i];
            let was_on_runway = craft.is_on_runway();
            let Some(taxi) = &mut craft.taxi else { continue };
            taxi.advance(flight::STEP, craft.pilot.may_taxi(), &others);
            put(&mut craft.flight.aircraft, taxi, &runway);
            if taxi.stage == Stage::AtRunway {
                craft.taxi = None;
                craft.flight.aircraft = Aircraft::holding(runway);
                self.say(i, Word::Ready);
            } else if was_on_runway && !craft.is_on_runway() {
                self.landed += 1;
                self.say(i, Word::Vacated);
            }
            self.find_stand(i);
        }
        let mut i = 0;
        while i < self.craft.len() {
            let Some(Stage::Arrived { stand }) = self.craft[i].taxi.as_ref().map(|taxi| taxi.stage) else {
                i += 1;
                continue;
            };
            let craft = self.craft.remove(i);
            let seconds = (self.tick.saturating_sub(craft.came) / SECOND) as f64;
            let delay = (seconds - craft.least).max(0.0) as u64;
            self.done.push(Done { call: craft.call, is_arrival: true, delay });
            self.parked.push(Parked {
                stand,
                call: craft.call,
                performance: craft.flight.performance,
                since: self.tick,
                departure: None,
            });
        }
    }

    /// Whoever has landed and is slow enough looks for an exit.
    fn turn_off(&mut self, i: usize) {
        let runway = self.airport.runway;
        let aircraft = &self.craft[i].flight.aircraft;
        if !matches!(aircraft.phase, Phase::Ground(_)) || aircraft.airspeed > TURNS_OFF {
            return;
        }
        let along = -runway.seen(aircraft.position).0;
        let Some(taxi) = Taxi::leaving(along, aircraft.airspeed, &self.stands_taken(), &self.exits_taken()) else { return };
        let craft = &mut self.craft[i];
        craft.least += taxi.least_seconds();
        craft.flight.aircraft.phase = Phase::Taxi(runway);
        craft.taxi = Some(taxi);
    }

    /// A stand for one that has none, and waits beyond its exit. If all that lie ahead of it are taken, one that has long
    /// landed there is towed away.
    fn find_stand(&mut self, i: usize) {
        let Some(Taxi { stage: Stage::Vacated { exit }, goal: None, .. }) = self.craft[i].taxi else { return };
        let mut goal = nearest_stand(exit, &self.stands_taken());
        if goal.is_none() {
            let is_idle = |parked: &Parked| parked.departure.is_none() && parked.since + TURN_ROUND <= self.tick;
            let mut stands = [true; STANDS];
            for parked in self.parked.iter().filter(|parked| is_idle(parked)) {
                stands[parked.stand] = false;
            }
            goal = nearest_stand(exit, &stands);
            self.parked.retain(|parked| Some(parked.stand) != goal);
        }
        if let Some(taxi) = &mut self.craft[i].taxi {
            taxi.goal = goal;
        }
    }

    /// Brings the runway's state up to date, and reports whoever has it together with somebody else.
    pub(super) fn watch_runway(&mut self) {
        let now: Vec<(Id, Option<occupancy::Kind>)> = self.craft.iter().map(|craft| (craft.id, craft.runway_use())).collect();
        let is_done = |used: &Use| !now.iter().any(|(id, kind)| *id == used.id && kind.is_some());
        for id in self.uses.iter().filter(|used| is_done(used)).map(|used| used.id).collect::<Vec<Id>>() {
            release(&mut self.uses, id);
        }
        for (id, kind) in now {
            let Some(kind) = kind else { continue };
            if !self.uses.contains(&Use { id, kind }) {
                grant(&mut self.uses, &mut self.reports, Use { id, kind });
            }
        }
        for incident in self.incidents.iter_mut().filter(|incident| incident.kind == Kind::Runway && incident.to.is_none()) {
            let kind = |id: Id| self.uses.iter().find(|used| used.id == id).map(|used| used.kind);
            let is_over = match (kind(incident.between.0), kind(incident.between.1)) {
                (Some(one), Some(other)) => !clashes(one, other),
                _ => true,
            };
            if is_over {
                incident.to = Some(self.tick);
            }
        }
        while self.told_reports < self.reports.len() {
            let report = self.reports[self.told_reports];
            self.told_reports += 1;
            let between = (report.one.min(report.other), report.one.max(report.other));
            // One that goes on from its landing to its roll clashes with the same one again.
            let is_open = |incident: &Incident| incident.kind == Kind::Runway && incident.between == between && incident.to.is_none();
            let (Some(one), Some(other)) = (self.find(between.0), self.find(between.1)) else { continue };
            let calls = (one.call, other.call);
            if !self.incidents.iter().any(is_open) {
                self.incidents.push(Incident { kind: Kind::Runway, between, calls, from: self.tick, to: None });
            }
        }
    }

    /// Who may use the runway now, in the order in which they were allowed to.
    pub fn runway_uses(&self) -> &[Use] {
        &self.uses
    }

    /// Somebody with whom this one would clash, if it were allowed that now.
    pub fn clashes_with(&self, id: Id, kind: occupancy::Kind) -> Option<Id> {
        self.uses.iter().find(|used| used.id != id && clashes(used.kind, kind)).map(|used| used.id)
    }
}
