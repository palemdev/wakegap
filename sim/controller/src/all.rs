//! A controller that needs no player. It shows that a shift can be solved, and gives the player a result to beat. It is
//! no example of style.
//!
//! **Arrivals** wait in a stack on their side of the final approach, each 1,000 ft above the one before, on a racetrack
//! beside the final. The lowest one leaves it once its way in takes so much longer than that of the one before that the
//! wake and the radar both have their distance when that one lands. If somebody waits to take off, it leaves room for that.
//!
//! **Departures** go one at a time, when the wake is gone, the one before is far enough away, and the next arrival leaves
//! enough time. In the air they turn to their gates and climb.
//!
//! **On the ground**, where it plays the tower too: everybody taxies as soon as they want to, but only a few departures at a
//! time. The runway goes to one after the other, and an arrival gets its clearance late enough to leave room for a
//! departure before it.
//!
//! Distances here are in miles, `ahead` of the threshold and to the `right` of the final looking at the runway.

mod times;
#[cfg(test)]
mod tests;

use flight::{Phase, Turn};
use math::wrap_turn;
use pilot::{degrees_of, Order, DEGREE, FOOT, MILE};
use shift::{miles_behind, Craft, Id, Shift, SECOND};
use times::{left, needed_gap, needed_for_take_off, seconds_in, seconds_to_vacate};

/// The racetrack: outwards at one distance beside the final and back at another, between two distances from the runway.
const OUT: f64 = 7.0;
const BACK: f64 = 11.0;
const NEAR_END: f64 = 10.0;
const FAR_END: f64 = 17.0;
/// How far ahead of itself an aircraft aims on these lines.
const AIM: f64 = 4.0;
/// The lowest place of the stack and the step to the next one.
const LOWEST: u32 = 5_000;
const STEP: u32 = 1_000;
/// Turning in from here on leads to the glide path from below. Further out than this nobody turns in.
const LEAST_AHEAD: f64 = 12.0;
const LEAST_AHEAD_BACK: f64 = 15.5;
const MOST_LEFT: f64 = 32.0;
/// Turning onto the final approach begins here.
const CLOSE_IN: f64 = 2.6;
/// How much height it can lose in a mile, in feet, and how many miles before the runway it has to be down at 3,000 ft.
const LOSES: f64 = 300.0;
const DOWN: f64 = 10.0;
/// Others on the same side that are further away than this in miles don't matter for the height.
const FAR: f64 = 9.0;
/// So many departures are between their stands and the runway at most.
const MOST_OUT: usize = 3;
/// Whoever is nearer than this is cleared to land, if the runway is free.
const CLEARS_FROM: f64 = 3.2;
/// All that a departure climbs to.
const TOP: u32 = 12_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Leg {
    /// On the racetrack, outwards or back.
    Out,
    Back,
    Base,
    Final,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Plan {
    id: Id,
    /// 1 to the right of the final approach, looking at the runway, and -1 to the left.
    side: f64,
    leg: Leg,
}

impl Plan {
    fn is_waiting(&self) -> bool {
        matches!(self.leg, Leg::Out | Leg::Back)
    }
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Controller {
    /// The arrivals, in the order in which they came.
    plans: Vec<Plan>,
    /// Those that turned in, in the order in which they land.
    sequence: Vec<Id>,
}

impl Controller {
    pub fn new() -> Controller {
        Controller::default()
    }

    /// What to say now. Call it before each step. It looks once a second.
    pub fn think(&mut self, shift: &Shift) -> Vec<(Id, Order)> {
        let mut orders = Vec::new();
        if shift.tick % SECOND != 0 {
            return orders;
        }
        self.take_in(shift);
        self.turn_one_in(shift);
        for i in 0..self.plans.len() {
            let plan = self.plans[i];
            if let Some(craft) = shift.find(plan.id) {
                self.plans[i].leg = self.guide(shift, craft, plan, &mut orders);
            }
        }
        self.release(shift, &mut orders);
        if shift.has_tower {
            self.play_tower(shift, &mut orders);
        }
        for craft in shift.craft.iter().filter(|craft| craft.gate.is_some() && craft.flight.aircraft.phase == Phase::Free) {
            send_out(shift, craft, &mut orders);
        }
        orders
    }

    /// Learns who came, who left, and who went around.
    fn take_in(&mut self, shift: &Shift) {
        self.plans.retain(|plan| shift.find(plan.id).is_some());
        self.sequence.retain(|&id| shift.find(id).is_some_and(|craft| !craft.is_on_ground()));
        for craft in shift.craft.iter().filter(|craft| craft.gate.is_none()) {
            let (_, right) = place(shift, craft);
            let side = if right < 0.0 { -1.0 } else { 1.0 };
            let new = Plan { id: craft.id, side, leg: Leg::Out };
            let is_loose = craft.flight.targets.approach.is_none() && !craft.told().is_cleared;
            match self.plans.iter().position(|plan| plan.id == craft.id) {
                Some(i) if self.plans[i].leg == Leg::Final && is_loose && self.sequence.contains(&craft.id) && has_gone_around(craft) => {
                    self.plans.remove(i);
                    self.plans.push(new);
                    self.sequence.retain(|&id| id != craft.id);
                }
                Some(_) => {}
                None => self.plans.push(new),
            }
        }
    }

    fn plan_of(&self, id: Id) -> Option<Plan> {
        self.plans.iter().find(|plan| plan.id == id).copied()
    }

    /// The seconds until an aircraft that turned in is at the threshold.
    fn seconds_left(&self, shift: &Shift, craft: &Craft) -> f64 {
        let (ahead, right) = place(shift, craft);
        let leg = self.plan_of(craft.id).map_or(Leg::Final, |plan| plan.leg);
        seconds_in(shift, craft, left(leg, ahead, right.abs()))
    }

    /// How many seconds there are to spare behind the one that lands before it. Without one, there are many.
    fn spare(&self, shift: &Shift, craft: &Craft, seconds: f64, before: Option<Id>, is_wide: bool) -> f64 {
        let Some(ahead) = before.and_then(|id| shift.find(id)) else { return f64::MAX };
        let mut gap = needed_gap(shift, craft, miles_behind(ahead, craft));
        if shift.has_tower {
            gap = gap.max(times::ROLL_OUT_TO_EXIT + times::LAST_LOOK);
        }
        if is_wide {
            gap = gap.max(needed_for_take_off(shift));
        }
        seconds - self.seconds_left(shift, ahead) - gap
    }

    /// The lowest one of a stack turns in if there is room behind the one that did so last.
    fn turn_one_in(&mut self, shift: &Shift) {
        // Whoever is on the way to the runway will need it by then.
        let is_wide = shift.craft.iter().any(|craft| craft.is_waiting() || (craft.gate.is_some() && craft.taxi.is_some()));
        let mut next: Option<(usize, f64)> = None;
        for side in [1.0, -1.0] {
            let Some(i) = self.plans.iter().position(|plan| plan.is_waiting() && plan.side == side) else { continue };
            let Some(craft) = shift.find(self.plans[i].id) else { continue };
            let (ahead, right) = place(shift, craft);
            let leg = self.plans[i].leg;
            let left = left(leg, ahead, right.abs());
            let least = if leg == Leg::Back { LEAST_AHEAD_BACK } else { LEAST_AHEAD };
            let feet = craft.flight.aircraft.position.z / FOOT;
            let is_ready = ahead > least
                && right * side > CLOSE_IN + 1.0
                && left < MOST_LEFT
                && feet < 3_000.0 + LOSES * (left - DOWN)
                && self.floor(shift, craft, self.plans[i]) <= LOWEST;
            let seconds = seconds_in(shift, craft, left);
            if is_ready
                && self.spare(shift, craft, seconds, self.sequence.last().copied(), is_wide) >= 0.0
                && next.is_none_or(|(_, least)| seconds < least)
            {
                next = Some((i, seconds));
            }
        }
        if let Some((i, _)) = next {
            self.plans[i].leg = Leg::Base;
            self.sequence.push(self.plans[i].id);
        }
    }

    /// How low this one may go above all that came before it on its side.
    fn floor(&self, shift: &Shift, craft: &Craft, plan: Plan) -> u32 {
        let mut floor = LOWEST;
        for before in self.plans.iter().take_while(|before| before.id != plan.id).filter(|before| before.side == plan.side) {
            let Some(other) = shift.find(before.id) else { continue };
            if before.is_waiting() {
                floor += STEP;
            }
            let between = other.flight.aircraft.position - craft.flight.aircraft.position;
            if between.x.hypot_of(between.y) < FAR * MILE && !other.is_on_ground() {
                // Within 50 ft of its height it counts as there.
                let feet = (other.flight.aircraft.position.z / FOOT - 50.0).max(0.0);
                floor = floor.max((feet / STEP as f64).ceil() as u32 * STEP + STEP);
            }
        }
        floor
    }

    /// Says what this arrival needs on its leg, unless it was told already, and gives the next leg.
    fn guide(&self, shift: &Shift, craft: &Craft, plan: Plan, orders: &mut Vec<(Id, Order)>) -> Leg {
        let landing = shift.airport.runway.heading;
        let (ahead, right) = place(shift, craft);
        let (told, id) = (craft.told(), craft.id);
        if craft.is_on_ground() || matches!(craft.flight.aircraft.phase, Phase::GlidePath(_) | Phase::Flare(_)) {
            if matches!(craft.flight.aircraft.phase, Phase::GlidePath(_)) && ahead > 5.0 {
                self.slow_down(shift, craft, orders);
            }
            return plan.leg;
        }
        if craft.flight.aircraft.phase != Phase::Free {
            self.slow_down(shift, craft, orders);
            return plan.leg;
        }
        let beside = right * plan.side;
        let leg = match plan.leg {
            Leg::Out if ahead > FAR_END && beside < BACK + AIM => Leg::Back,
            Leg::Back if ahead < NEAR_END => Leg::Out,
            Leg::Base if beside <= CLOSE_IN => Leg::Final,
            leg => leg,
        };
        let heading = match leg {
            Leg::Out | Leg::Back => {
                let is_out = leg == Leg::Out;
                let across = if is_out { OUT } else { BACK } - beside;
                // The angle to the line, positive away from the final.
                let along = AIM.max(0.3 * across.abs());
                let turned = plan.side * flight::heading_of(across, along).min_turn();
                if is_out { landing + 180.0 * DEGREE - turned } else { landing + turned }
            }
            Leg::Base => landing - plan.side * 90.0 * DEGREE,
            Leg::Final => landing - plan.side * 30.0 * DEGREE,
        };
        let degrees = (degrees_of(wrap_turn(heading)) + 2) / 5 * 5;
        let degrees = if degrees == 0 { 360 } else { degrees };
        // The racetrack is steered to roughly, or the radio would never be quiet.
        let off = degrees.abs_diff(told.degrees);
        if off.min(360 - off.min(360)) >= if plan.is_waiting() && leg == plan.leg { 15 } else { 1 } {
            orders.push((id, Order::Heading { degrees, turn: self.side_of_turn(plan, leg) }));
        }
        match leg {
            Leg::Out | Leg::Back => {
                let floor = self.floor(shift, craft, plan);
                if floor < told.feet || (floor > told.feet && self.is_alone(shift, craft)) {
                    orders.push((id, Order::Altitude { feet: floor.min(pilot::MOST_FEET) }));
                }
                if told.knots != 220 {
                    orders.push((id, Order::Speed { knots: 220 }));
                }
            }
            Leg::Base | Leg::Final => {
                let feet = if leg == Leg::Base { 4_000 } else { 3_000 };
                if told.feet > feet {
                    orders.push((id, Order::Altitude { feet }));
                }
                self.slow_down(shift, craft, orders);
            }
        }
        if leg == Leg::Final && !told.is_cleared && ahead > 0.0 {
            orders.push((id, Order::Approach));
        }
        leg
    }

    /// At the ends of the racetrack it turns away from the final, and back towards it.
    fn side_of_turn(&self, plan: Plan, leg: Leg) -> Turn {
        match (plan.leg, leg) {
            (Leg::Out, Leg::Back) | (Leg::Back, Leg::Out) if plan.side > 0.0 => Turn::Left,
            (Leg::Out, Leg::Back) | (Leg::Back, Leg::Out) => Turn::Right,
            _ => Turn::Shortest,
        }
    }

    /// Nobody else is near enough to matter if it climbs.
    fn is_alone(&self, shift: &Shift, craft: &Craft) -> bool {
        let here = craft.flight.aircraft.position;
        shift.craft.iter().filter(|other| other.id != craft.id && !other.is_on_ground()).all(|other| {
            let between = other.flight.aircraft.position - here;
            between.x.hypot_of(between.y) > FAR * MILE
        })
    }

    /// The speed on the way in: less the nearer it is, and less still if it gets too close to the one before.
    fn slow_down(&self, shift: &Shift, craft: &Craft, orders: &mut Vec<(Id, Order)>) {
        let seconds = self.seconds_left(shift, craft);
        let place = self.sequence.iter().position(|&id| id == craft.id);
        let before = place.and_then(|i| i.checked_sub(1)).map(|i| self.sequence[i]);
        let spare = self.spare(shift, craft, seconds, before, false);
        let (ahead, right) = self::place(shift, craft);
        let usual = if ahead + right.abs() > 13.0 { 190 } else { 170 };
        let knots = if spare < -8.0 { 150 } else if spare < -2.0 { usual - 20 } else { usual };
        if knots < craft.told().knots {
            orders.push((craft.id, Order::Speed { knots }));
        }
    }

    /// Lets the next departure go, if there is time for it.
    fn release(&self, shift: &Shift, orders: &mut Vec<(Id, Order)>) {
        let is_going = |craft: &Craft| craft.gate.is_some() && craft.is_on_ground() && craft.taxi.is_none() && (craft.told().is_released || !craft.is_waiting());
        if shift.craft.iter().any(is_going) || (shift.has_tower && self.is_runway_taken(shift)) {
            return;
        }
        let Some(craft) = shift.craft.iter().find(|craft| craft.is_waiting()) else { return };
        let vacated = seconds_to_vacate(shift);
        if shift.wake_wait(craft) as f64 > vacated {
            return;
        }
        for other in shift.craft.iter().filter(|other| !other.is_on_ground()) {
            let (ahead, right) = place(shift, other);
            let far = ahead.hypot_of(right);
            if other.gate.is_some() && far < (miles_behind(other, craft) - 1.5).max(3.5) {
                return;
            }
        }
        for &id in &self.sequence {
            if let Some(next) = shift.find(id) {
                if self.seconds_left(shift, next) < vacated + needed_for_take_off(shift) - if shift.has_tower { times::ROLL_OUT_TO_EXIT } else { times::ROLL_OUT } {
                    return;
                }
            }
        }
        orders.push((craft.id, Order::Altitude { feet: TOP }));
        orders.push((craft.id, Order::TakeOff));
    }
}

impl Controller {
    /// Somebody is on the runway, or was told to use it, also if the pilot hasn't answered yet.
    fn is_runway_taken(&self, shift: &Shift) -> bool {
        !shift.runway_uses().is_empty()
            || shift.craft.iter().any(|craft| {
                let told = craft.told();
                told.may_land && !craft.is_on_ground() || (told.is_released && craft.is_on_ground())
            })
    }

    /// Taxiing, and clearances to land.
    fn play_tower(&self, shift: &Shift, orders: &mut Vec<(Id, Order)>) {
        let is_out = |craft: &Craft| craft.gate.is_some() && craft.is_on_ground();
        let mut out = shift.craft.iter().filter(|craft| is_out(craft) && craft.waits_for() != Some(Order::Taxi)).count();
        for craft in shift.craft.iter().filter(|craft| craft.waits_for() == Some(Order::Taxi)) {
            if craft.gate.is_some() {
                if out >= MOST_OUT {
                    continue;
                }
                out += 1;
            }
            orders.push((craft.id, Order::Taxi));
        }
        let is_released = orders.iter().any(|(_, order)| *order == Order::TakeOff);
        if is_released || self.is_runway_taken(shift) {
            return;
        }
        let next = shift.craft.iter().filter(|craft| craft.waits_for() == Some(Order::Land)).map(|craft| (place(shift, craft).0, craft.id));
        if let Some((ahead, id)) = next.min_by(|one, other| one.0.total_cmp(&other.0)) {
            if ahead < CLEARS_FROM {
                orders.push((id, Order::Land));
            }
        }
    }
}

/// It no longer aims for the runway, but flies past it.
fn has_gone_around(craft: &Craft) -> bool {
    craft.told().feet >= 4_000 && craft.flight.aircraft.phase == Phase::Free
}

/// Turns a departure to its gate, against the wind.
fn send_out(shift: &Shift, craft: &Craft, orders: &mut Vec<(Id, Order)>) {
    let Some(gate) = craft.gate.and_then(|gate| shift.airport.gates.get(gate)) else { return };
    let aircraft = &craft.flight.aircraft;
    let [x, y] = gate.place(&shift.airport);
    let heading = flight::heading_of(x - aircraft.position.x, y - aircraft.position.y);
    let wind = shift.wind_at(aircraft.position.z);
    let (east, north) = flight::direction(heading);
    // For small angles the sine is the angle.
    let drift = (wind.x * north - wind.y * east) / aircraft.airspeed.max(50.0);
    let degrees = (degrees_of(wrap_turn(heading - drift)) + 2) / 5 * 5;
    let degrees = if degrees == 0 { 360 } else { degrees };
    let off = degrees.abs_diff(craft.told().degrees);
    if off.min(360 - off.min(360)) >= 10 {
        orders.push((craft.id, Order::Heading { degrees, turn: Turn::Shortest }));
    }
}

/// Miles before the threshold and to the right.
fn place(shift: &Shift, craft: &Craft) -> (f64, f64) {
    let (ahead, right) = shift.airport.runway.seen(craft.flight.aircraft.position);
    (ahead / MILE, right / MILE)
}

/// What `f64` has too, but not with the same bits in every compiler.
trait Exact {
    fn hypot_of(self, other: f64) -> f64;
    /// An angle from 0 to a whole turn as one from minus to plus half a turn.
    fn min_turn(self) -> f64;
}

impl Exact for f64 {
    fn hypot_of(self, other: f64) -> f64 {
        (self * self + other * other).sqrt()
    }

    fn min_turn(self) -> f64 {
        math::wrap_half(self)
    }
}
