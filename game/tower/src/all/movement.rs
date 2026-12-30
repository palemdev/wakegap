//! Where aircraft are drawn: between the ticks of the shift, so that they move smoothly, and on the ground also where the
//! shift has none.
//!
//! In the shift, all who wait stand at the same place, and whoever has landed is gone once they are slow. Here the first ones
//! queue on the taxiway, and the others go to a stand. That is only a picture: nobody can be in their way. Where somebody
//! plays the tower, the shift has all of that itself, and it is drawn as it is.

use super::plan::{self, Way};
use flight::{Phase, Runway, WakeCategory, STEP};
use ground::Stage;
use math::{blend, blend_angle, clamp, toward, vec3, wrap_turn, Vec3, ZERO};
use shift::{Craft, Id, Parked, Shift};

/// In m/s.
const TAXI: f64 = 11.0;
const CATCHING_UP: f64 = 20.0;
/// Between those who queue.
const APART: f64 = 80.0;
/// How fast a nose rises or sinks, in rad/s.
const PITCHING: f64 = 0.05;
/// The nose is so far above the way through the air at approach speed, in rad.
const LEANING: f64 = 0.085;
const MOST_LEANING: f64 = 0.14;
/// Whoever has landed goes to the first of these that is free. On the others, somebody always stands.
const FOR_ARRIVALS: [usize; 8] = [6, 7, 3, 8, 2, 10, 0, 11];
/// The stands, kinds and codes of those.
const ALWAYS: [(usize, WakeCategory, &str); 5] = [
    (1, WakeCategory::Heavy, "KRA"),
    (4, WakeCategory::Medium, "MWE"),
    (5, WakeCategory::Medium, "FLK"),
    (9, WakeCategory::Heavy, "MIL"),
    (12, WakeCategory::Light, "SPZ"),
];

/// Where an aircraft is and how it lies, with the ground below its wheels as its place.
/// The flaps need so many s to go out or in.
const FLAPS: f64 = 14.0;
/// The spoilers go down below this speed, in m/s.
const SPOILERS: f64 = 24.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub place: Vec3,
    pub heading: f64,
    /// Nose up, and bank to the right.
    pub pitch: f64,
    pub bank: f64,
}

impl Pose {
    fn blend(&self, other: &Pose, share: f64) -> Pose {
        Pose {
            place: self.place.blend(other.place, share),
            heading: wrap_turn(blend_angle(self.heading, other.heading, share)),
            pitch: blend(self.pitch, other.pitch, share),
            bank: blend(self.bank, other.bank, share),
        }
    }
}

/// One to draw.
#[derive(Clone, Copy, Debug)]
pub struct Shown {
    /// `None` once the shift is done with it.
    pub id: Option<Id>,
    pub kind: WakeCategory,
    pub code: &'static str,
    pub pose: Pose,
    pub is_airborne: bool,
    /// How far the flaps are out, 0 to 1.
    pub flaps: f64,
    /// The spoilers stand up, which push it onto its wheels.
    pub has_spoilers: bool,
    pub lamps: Lamps,
}

/// Which of its lamps burn. Those at the wing tips always do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lamps {
    Parked,
    /// Also the red ones, and the one at the nose wheel.
    Taxiing,
    /// Also the flashes, and those for landing.
    Flying,
}

struct Mover {
    id: Id,
    kind: WakeCategory,
    code: &'static str,
    was: Pose,
    is: Pose,
    /// How far back it stands in the queue, in m.
    back: f64,
    is_rolling_out: bool,
    is_airborne: bool,
    flaps: f64,
    has_spoilers: bool,
    lamps: Lamps,
}

struct Guest {
    kind: WakeCategory,
    code: &'static str,
    way: Way,
    /// How far it has come on it.
    gone: f64,
    stand: usize,
    was: Pose,
    is: Pose,
}

pub struct Movement {
    movers: Vec<Mover>,
    /// The newest one is the last.
    guests: Vec<Guest>,
    queue: Way,
    /// Those of a shift that has them. `None` before its first step, and if it has none.
    parked: Option<Vec<Parked>>,
}

impl Movement {
    pub fn new() -> Movement {
        Movement { movers: Vec::new(), guests: Vec::new(), queue: plan::queue(), parked: None }
    }

    /// Once after every step of the shift.
    pub fn watch(&mut self, shift: &Shift) {
        let runway = shift.airport.runway;
        self.parked = if shift.has_tower { Some(shift.parked.clone()) } else { None };
        for guest in self.guests.iter_mut() {
            guest.gone = toward(guest.gone, guest.way.length(), TAXI * STEP);
            guest.was = guest.is;
            guest.is = on_way(&guest.way, guest.gone, &runway);
        }
        let mut movers = std::mem::take(&mut self.movers);
        movers.retain(|mover| {
            let is_there = shift.find(mover.id).is_some();
            if !is_there && mover.is_rolling_out && !shift.has_tower {
                self.come_in(mover, &runway);
            }
            is_there
        });
        self.movers = movers;
        let mut waiting = 0;
        for craft in &shift.craft {
            let wanted = if craft.is_waiting() && !shift.has_tower { APART * waiting as f64 } else { 0.0 };
            waiting += if craft.is_waiting() { 1 } else { 0 };
            self.move_on(craft, wanted, &runway);
        }
    }

    /// `wanted` is how far back in the queue its place is.
    fn move_on(&mut self, craft: &Craft, wanted: f64, runway: &Runway) {
        let old = self.movers.iter().position(|mover| mover.id == craft.id);
        let back = match old {
            Some(i) => toward(self.movers[i].back, wanted, if craft.is_waiting() { TAXI } else { CATCHING_UP } * STEP),
            None => wanted,
        };
        let aircraft = &craft.flight.aircraft;
        let is_airborne = !craft.is_on_ground();
        let pitch = if is_airborne {
            let speed = aircraft.airspeed.max(1.0);
            let slower = craft.flight.performance.approach_speed / speed;
            (aircraft.vertical_speed / speed).atan() + clamp(LEANING * slower * slower, 0.0, MOST_LEANING)
        } else {
            0.0
        };
        let mut is = Pose { place: aircraft.position, heading: aircraft.heading, pitch, bank: aircraft.bank };
        if back > 0.0 {
            let length = self.queue.length();
            let (there, front) = (on_way(&self.queue, length - back, runway), on_way(&self.queue, length, runway));
            is.place += there.place - front.place;
            if craft.is_waiting() {
                is.heading = there.heading;
            }
        }
        let is_slow = !matches!(aircraft.phase, Phase::Free | Phase::Taxi(_) | Phase::Holding(_));
        let flaps = if is_slow { 1.0 } else { 0.0 };
        let has_spoilers = matches!(aircraft.phase, Phase::Ground(_)) && aircraft.airspeed > SPOILERS;
        let lamps = match aircraft.phase {
            Phase::Taxi(_) if craft.taxi.as_ref().is_some_and(|taxi| matches!(taxi.stage, Stage::Parked { .. } | Stage::Arrived { .. })) => Lamps::Parked,
            Phase::Taxi(_) | Phase::Holding(_) => Lamps::Taxiing,
            _ => Lamps::Flying,
        };
        match old {
            Some(i) => {
                let mover = &mut self.movers[i];
                is.pitch = toward(mover.is.pitch, pitch, PITCHING * STEP);
                mover.was = mover.is;
                mover.is = is;
                mover.back = back;
                mover.is_airborne = is_airborne;
                mover.flaps = toward(mover.flaps, flaps, STEP / FLAPS);
                mover.has_spoilers = has_spoilers;
                mover.lamps = lamps;
                mover.is_rolling_out = matches!(aircraft.phase, Phase::Ground(_));
            }
            None => self.movers.push(Mover {
                id: craft.id,
                kind: craft.flight.performance.wake,
                code: craft.call.code,
                was: is,
                is,
                back,
                is_rolling_out: false,
                is_airborne,
                flaps,
                has_spoilers,
                lamps,
            }),
        }
    }

    /// Whoever has landed goes to a stand. If all are taken, whoever has stood there for the longest is gone.
    fn come_in(&mut self, mover: &Mover, runway: &Runway) {
        let free = FOR_ARRIVALS.iter().copied().find(|stand| !self.guests.iter().any(|guest| guest.stand == *stand));
        let stand = match free {
            Some(stand) => stand,
            None => self.guests.remove(0).stand,
        };
        let way = plan::way_in(-runway.seen(mover.is.place).0, stand);
        self.guests.push(Guest { kind: mover.kind, code: mover.code, way, gone: 0.0, stand, was: mover.is, is: mover.is });
    }

    /// All of them, `share` of a step after the one before the last.
    pub fn shown(&self, share: f64, runway: &Runway) -> Vec<Shown> {
        let mut shown = Vec::with_capacity(self.movers.len() + self.guests.len() + ALWAYS.len());
        for mover in &self.movers {
            let pose = mover.was.blend(&mover.is, share);
            shown.push(Shown { id: Some(mover.id), kind: mover.kind, code: mover.code, pose, is_airborne: mover.is_airborne, flaps: mover.flaps, has_spoilers: mover.has_spoilers, lamps: mover.lamps });
        }
        for guest in &self.guests {
            let pose = guest.was.blend(&guest.is, share);
            shown.push(Shown { id: None, kind: guest.kind, code: guest.code, pose, is_airborne: false, flaps: 0.0, has_spoilers: false, lamps: if guest.gone < guest.way.length() { Lamps::Taxiing } else { Lamps::Parked } });
        }
        if let Some(parked) = &self.parked {
            for Parked { stand, call, performance, .. } in parked {
                let (place, heading) = shift::on_stand(runway, *stand);
                let pose = Pose { place, heading, ..LEVEL };
                shown.push(Shown { id: None, kind: performance.wake, code: call.code, pose, is_airborne: false, flaps: 0.0, has_spoilers: false, lamps: Lamps::Parked });
            }
            return shown;
        }
        for (stand, kind, code) in ALWAYS {
            let way = Way::new(vec![[plan::stand(stand), plan::LANE], [plan::stand(stand), plan::STAND]]);
            shown.push(Shown { id: None, kind, code, pose: on_way(&way, way.length(), runway), is_airborne: false, flaps: 0.0, has_spoilers: false, lamps: Lamps::Parked });
        }
        shown
    }
}

/// On the ground of the world, so far along a way of the airport.
fn on_way(way: &Way, distance: f64, runway: &Runway) -> Pose {
    let ([x, y], angle) = way.at(distance);
    let place = runway.threshold + plan::turn_of(runway).rotate(vec3(x, y, 0.0));
    Pose { place, heading: wrap_turn(runway.heading - angle), ..LEVEL }
}

const LEVEL: Pose = Pose { place: ZERO, heading: 0.0, pitch: 0.0, bank: 0.0 };
