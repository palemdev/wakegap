//! A controller that needs no player. It shows that a shift can be solved, and nothing more: it is no example of style.
//!
//! Each aircraft flies away from the runway beside the final approach, 6 NM to its side, until the gap behind the one
//! before is large enough. Then it turns in, and gets its approach. The one with the shortest way left goes first.

use flight::{Phase, Turn};
use math::wrap_turn;
use pilot::{degrees_of, Order, DEGREE, FOOT, MILE};
use shift::{Craft, Id, Shift, SECOND};

/// From the final approach to where they wait, in miles.
const BESIDE: f64 = 6.0;
/// How far ahead of itself an aircraft aims on that line.
const AIM: f64 = 4.0;
/// On final, in miles before the threshold, and how much further than the one before its way has to be.
const LEAST_FINAL: f64 = 11.0;
const GAP: f64 = 5.5;
/// Turning onto the final approach begins here.
const CLOSE_IN: f64 = 2.6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Leg {
    Waiting,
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

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Controller {
    plans: Vec<Plan>,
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
        self.plans.retain(|plan| shift.find(plan.id).is_some());
        for craft in &shift.craft {
            let (_, right) = place(shift, craft);
            let is_loose = craft.flight.targets.approach.is_none();
            match self.plans.iter_mut().find(|plan| plan.id == craft.id) {
                // It went around.
                Some(plan) if plan.leg == Leg::Final && is_loose && !craft.told().is_cleared => {
                    plan.leg = Leg::Waiting;
                    plan.side = if right < 0.0 { -1.0 } else { 1.0 };
                }
                Some(_) => {}
                None => {
                    let side = if right < 0.0 { -1.0 } else { 1.0 };
                    self.plans.push(Plan { id: craft.id, side, leg: Leg::Waiting });
                }
            }
        }
        self.turn_one_in(shift);
        for i in 0..self.plans.len() {
            let plan = self.plans[i];
            if let Some(craft) = shift.find(plan.id) {
                self.plans[i].leg = guide(shift, craft, plan, &mut orders);
            }
        }
        orders
    }

    /// The next one turns in if there is room behind all that did.
    fn turn_one_in(&mut self, shift: &Shift) {
        let mut before: f64 = 0.0;
        let mut next: Option<(usize, f64)> = None;
        for i in 0..self.plans.len() {
            let Some(craft) = shift.find(self.plans[i].id) else { continue };
            let (ahead, right) = place(shift, craft);
            let left = ahead + right.abs();
            if self.plans[i].leg != Leg::Waiting {
                before = before.max(left + GAP);
            } else if ahead > LEAST_FINAL && next.is_none_or(|(_, least)| left < least) {
                next = Some((i, left));
            }
        }
        if let Some((i, left)) = next {
            if left > before {
                self.plans[i].leg = Leg::Base;
            }
        }
    }
}

/// Miles before the threshold and to the right.
fn place(shift: &Shift, craft: &Craft) -> (f64, f64) {
    let (ahead, right) = shift.airport.runway.seen(craft.flight.aircraft.position);
    (ahead / MILE, right / MILE)
}

/// Says what this aircraft needs on its leg, unless it was told already, and gives the next leg.
fn guide(shift: &Shift, craft: &Craft, plan: Plan, orders: &mut Vec<(Id, Order)>) -> Leg {
    let landing = shift.airport.runway.heading;
    let (ahead, right) = place(shift, craft);
    let (told, id) = (craft.told(), craft.id);
    if craft.flight.aircraft.phase != Phase::Free {
        return plan.leg;
    }
    let mut leg = plan.leg;
    let (heading, feet, knots) = match plan.leg {
        Leg::Waiting => {
            // Away from the runway, and towards the line.
            let across = BESIDE * plan.side - right;
            let turned = plan.side * flight::heading_of(across * plan.side, AIM.max(0.5 * across.abs()));
            (landing + 180.0 * DEGREE - turned, if plan.side > 0.0 { 6_000 } else { 5_000 }, 220)
        }
        Leg::Base if right * plan.side > CLOSE_IN => (landing - plan.side * 90.0 * DEGREE, 4_000, 190),
        _ => {
            leg = Leg::Final;
            (landing - plan.side * 30.0 * DEGREE, 3_000, 170)
        }
    };
    let degrees = (degrees_of(wrap_turn(heading)) + 2) / 5 * 5;
    let degrees = if degrees == 0 { 360 } else { degrees };
    // The line is steered to roughly, or the radio would never be quiet.
    let off = degrees.abs_diff(told.degrees);
    if off.min(360 - off.min(360)) >= if leg == Leg::Waiting { 15 } else { 1 } {
        orders.push((id, Order::Heading { degrees, turn: Turn::Shortest }));
    }
    if told.feet != feet && (feet < told.feet || craft.flight.aircraft.position.z < 1_000.0 * FOOT) {
        orders.push((id, Order::Altitude { feet }));
    }
    if told.knots != knots {
        orders.push((id, Order::Speed { knots }));
    }
    if leg == Leg::Final && !told.is_cleared && ahead > 0.0 {
        orders.push((id, Order::Approach));
    }
    leg
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_solves_the_first_shift() {
        let (mut shift, mut controller) = (Shift::first(), Controller::new());
        while !shift.is_over() && shift.tick < 3600 * SECOND {
            for (id, order) in controller.think(&shift) {
                assert!(shift.instruct(id, order));
            }
            shift.step();
        }
        assert!(shift.is_over());
        assert!(shift.landed == 8);
        assert!(shift.incidents.is_empty());
        assert!(shift.gone_around == 0 && shift.lost == 0);
    }
}
