//! Aircraft on the ground between the runway and their stands.
//!
//! **Nobody meets anybody head on**, since everybody goes one way on the taxiway: towards the threshold. An arrival leaves
//! the runway by an exit, stops beyond it, and later goes along the taxiway to a stand that lies ahead. A departure is
//! pushed back out of its stand onto the taxiway, and goes to the runway.
//!
//! **Nobody touches anybody**: whoever is on the taxiway keeps `GAP` behind the next one, and whoever wants to get onto it
//! waits until there is room. So they all get on as long as the first ones do.

mod plan;
#[cfg(test)]
mod tests;

pub use plan::{stand, Way, CUT, EXITS, HALF_RUNWAY, HOLDING, LANE, STAND, STANDS};

use math::{clamp, toward};
use std::f64::consts::PI;

/// From middle to middle, in m. The longest aircraft has 73.
pub const GAP: f64 = 90.0;
/// How far a departure is pushed along the taxiway.
const PUSH: f64 = 70.0;
/// Beyond an exit an arrival stops here, clear of the runway and of the taxiway.
const STOP: f64 = -150.0;
/// The tail has left the runway.
const CLEAR: f64 = -80.0;
/// An arrival that turned off to its stand is out of the way of those behind it.
const OFF_LANE: f64 = LANE - 70.0;
/// In m/s, and m/s^2.
const TAXI: f64 = 10.0;
const ON_RUNWAY: f64 = 15.0;
const TURNING: f64 = 7.0;
const PUSHING: f64 = 1.8;
const FASTER: f64 = 0.7;
const SLOWER: f64 = 1.2;
/// What it plans to stop with, so that some is left.
const PLANNED: f64 = 0.9;
/// Whoever wants onto the taxiway leaves those who come along so much room to slow down, in m.
const ROOM: f64 = 60.0;
/// So near to the end counts as there.
const THERE: f64 = 0.05;
/// A stand has to lie so far ahead of the exit, so that there is room to turn twice.
const AHEAD: f64 = 60.0;

/// From the taxiway's middle to where the first departure waits.
const LAST_PART: f64 = HOLDING - LANE;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    /// On its stand, ready to go.
    Parked { stand: usize },
    PushedBack { stand: usize },
    /// On the way to the runway.
    Out,
    /// It is where the first departure waits, and no longer in this crate's hands.
    AtRunway,
    /// It leaves the runway, up to where it stops beyond the exit.
    Leaving { exit: usize },
    /// It waits beyond the exit.
    Vacated { exit: usize },
    In { exit: usize, stand: usize },
    /// On its stand, and done.
    Arrived { stand: usize },
}

/// A part of the taxiway that somebody has, as the way that is left from there to where the first departure waits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub low: f64,
    pub high: f64,
}

/// One on the ground.
#[derive(Clone, Debug, PartialEq)]
pub struct Taxi {
    pub stage: Stage,
    /// The stand that an arrival goes to, once there is one.
    pub goal: Option<usize>,
    pub speed: f64,
    way: Way,
    gone: f64,
}

/// The way that is left to the runway from a place on the taxiway.
fn left_from(x: f64) -> f64 {
    x + LAST_PART
}

/// The part that the first departure has, `offset` m beside the middle of the runway.
pub fn at_runway(offset: f64) -> Span {
    let left = offset.abs() + HOLDING;
    Span { low: left, high: left }
}

impl Taxi {
    pub fn parked(stand: usize) -> Taxi {
        let x = plan::stand(stand);
        let way = Way::new(vec![[x, STAND], [x, LANE], [x + PUSH, LANE]]);
        Taxi { stage: Stage::Parked { stand }, goal: None, speed: 0.0, way, gone: 0.0 }
    }

    /// Off the runway, from so far along it. `None` if every exit ahead that will do is taken. Without a stand that is
    /// free ahead of any exit, it gets none yet.
    pub fn leaving(along: f64, speed: f64, stands: &[bool; STANDS], exits: &[bool; EXITS.len()]) -> Option<Taxi> {
        let is_ahead = |i: usize| EXITS[i] >= along + 2.0 * CUT || i + 1 == EXITS.len();
        let mut found = None;
        for exit in (0..EXITS.len()).filter(|&i| is_ahead(i) && !exits[i]) {
            let goal = nearest_stand(exit, stands);
            if goal.is_some() {
                found = Some((exit, goal));
                break;
            }
            found = found.or(Some((exit, None)));
        }
        let (exit, goal) = found?;
        let x = EXITS[exit].max(along + 2.0 * CUT);
        let way = Way::new(vec![[along, 0.0], [x, 0.0], [x, STOP]]);
        Some(Taxi { stage: Stage::Leaving { exit }, goal, speed, way, gone: 0.0 })
    }

    /// Along the runway and to the left of it.
    pub fn place(&self) -> [f64; 2] {
        self.way.at(self.gone).0
    }

    /// Where the nose points, as an angle from the runway's direction to the left.
    pub fn angle(&self) -> f64 {
        let angle = self.way.at(self.gone).1;
        // Departures are pushed tail first.
        if matches!(self.stage, Stage::Parked { .. } | Stage::PushedBack { .. }) { angle + PI } else { angle }
    }

    pub fn is_on_runway(&self) -> bool {
        matches!(self.stage, Stage::Leaving { .. }) && self.place()[1] > CLEAR
    }

    /// The stand that nobody else can have.
    pub fn stand(&self) -> Option<usize> {
        match self.stage {
            Stage::Parked { stand } | Stage::PushedBack { stand } | Stage::Arrived { stand } => Some(stand),
            Stage::In { stand, .. } => Some(stand),
            _ => self.goal,
        }
    }

    /// The exit that nobody else can have.
    pub fn exit(&self) -> Option<usize> {
        match self.stage {
            Stage::Leaving { exit } | Stage::Vacated { exit } => Some(exit),
            Stage::In { exit, .. } if self.gone < STOP - LANE + GAP => Some(exit),
            _ => None,
        }
    }

    /// The part of the taxiway that it has.
    pub fn span(&self) -> Option<Span> {
        let at = |left: f64| Some(Span { low: left, high: left });
        match self.stage {
            Stage::PushedBack { stand } => {
                let x = plan::stand(stand);
                Some(Span { low: left_from(x), high: left_from(x + PUSH) })
            }
            Stage::Out => at(self.way.length() - self.gone),
            Stage::AtRunway => at(0.0),
            Stage::In { .. } => {
                let [x, y] = self.place();
                if y < OFF_LANE { None } else { at(left_from(x)) }
            }
            _ => None,
        }
    }

    /// Moves on by `step` seconds. `is_cleared` says whether it may leave its stand, go on to one, or taxi on. `others` are
    /// the parts of the taxiway that others have.
    pub fn advance(&mut self, step: f64, is_cleared: bool, others: &[Span]) {
        match self.stage {
            Stage::Parked { stand } => {
                let x = plan::stand(stand);
                if is_cleared && has_room(x, x + PUSH, others) {
                    self.stage = Stage::PushedBack { stand };
                }
            }
            Stage::Vacated { exit } => {
                if let (true, Some(stand)) = (is_cleared, self.goal) {
                    let x = self.place()[0];
                    if has_room(x, x, others) {
                        let to = plan::stand(stand);
                        self.way = Way::new(vec![[x, STOP], [x, LANE], [to, LANE], [to, STAND]]);
                        self.gone = 0.0;
                        self.stage = Stage::In { exit, stand };
                    }
                }
            }
            Stage::PushedBack { .. } => {
                self.roll(step, if is_cleared { PUSHING } else { 0.0 }, f64::MAX);
                if self.is_there() {
                    let from = self.place()[0];
                    self.way = Way::new(vec![[from, LANE], [0.0, LANE], [0.0, HOLDING]]);
                    self.gone = 0.0;
                    self.speed = 0.0;
                    self.stage = Stage::Out;
                }
            }
            Stage::Out => {
                let room = self.room(others, f64::MIN);
                self.roll(step, if is_cleared { self.usual() } else { 0.0 }, room);
                if self.is_there() {
                    self.stage = Stage::AtRunway;
                    self.speed = 0.0;
                }
            }
            Stage::In { stand, .. } => {
                let turn = left_from(plan::stand(stand));
                let room = if self.span().is_some() { self.room(others, turn) } else { f64::MAX };
                self.roll(step, if is_cleared { self.usual() } else { 0.0 }, room);
                if self.is_there() {
                    self.stage = Stage::Arrived { stand };
                    self.speed = 0.0;
                }
            }
            // It never stops on the runway.
            Stage::Leaving { exit } => {
                self.roll(step, if self.is_turning() { TURNING } else { ON_RUNWAY }, f64::MAX);
                if self.is_there() {
                    self.stage = Stage::Vacated { exit };
                    self.speed = 0.0;
                }
            }
            Stage::AtRunway | Stage::Arrived { .. } => {}
        }
    }

    fn usual(&self) -> f64 {
        if self.is_turning() { TURNING } else { TAXI }
    }

    /// Whether the way turns here or soon.
    fn is_turning(&self) -> bool {
        let (_, here) = self.way.at(self.gone);
        let (_, soon) = self.way.at(self.gone + 30.0);
        (here - soon).abs() > 0.05
    }

    /// How far it can go until it is `GAP` behind the next one. Whoever is further on than where it leaves the taxiway
    /// doesn't matter.
    fn room(&self, others: &[Span], leaves: f64) -> f64 {
        let Some(own) = self.span() else { return f64::MAX };
        let mut room = f64::MAX;
        for other in others {
            if other.high < own.low && other.high > leaves - GAP {
                room = room.min(own.low - other.high - GAP);
            }
        }
        room
    }

    /// Goes on at up to `fastest`, and stops at the end of the way or of the room.
    fn roll(&mut self, step: f64, fastest: f64, room: f64) {
        let left = (self.way.length() - self.gone).min(room).max(0.0);
        let safe = (2.0 * PLANNED * left).sqrt();
        // The last bit would take for ever.
        let wanted = fastest.min(safe.max(if left > 0.0 { 0.3 } else { 0.0 }));
        let change = if wanted < self.speed { SLOWER } else { FASTER };
        self.speed = toward(self.speed, wanted, change * step);
        self.gone += clamp(self.speed * step, 0.0, left);
    }

    fn is_there(&self) -> bool {
        self.way.length() - self.gone < THERE
    }

    /// The seconds that the way in to a stand takes at least, once it is beyond the exit, or the way out to the runway.
    pub fn least_seconds(&self) -> f64 {
        match self.stage {
            Stage::Parked { stand } => (PUSH + LANE - STAND) / PUSHING + (plan::stand(stand) + PUSH + LAST_PART) / TAXI + 20.0,
            Stage::Leaving { exit } => {
                let along = self.goal.map_or(0.0, |goal| EXITS[exit] - plan::stand(goal));
                self.way.length() / ON_RUNWAY + (STOP - STAND + along) / TAXI + 40.0
            }
            _ => 0.0,
        }
    }
}

/// The free stand that is nearest to an exit, ahead of it on the taxiway. `true` means taken.
pub fn nearest_stand(exit: usize, stands: &[bool; STANDS]) -> Option<usize> {
    let from = EXITS.get(exit).copied()? - AHEAD;
    (0..STANDS).rev().find(|&i| !stands[i] && plan::stand(i) <= from)
}

/// Whether one can get onto the taxiway between two places on it.
fn has_room(low: f64, high: f64, others: &[Span]) -> bool {
    let (low, high) = (left_from(low) - GAP, left_from(high) + GAP + ROOM);
    others.iter().all(|other| other.high <= low || other.low >= high)
}
