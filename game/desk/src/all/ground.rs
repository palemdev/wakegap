//! What only a shift needs in which the player is the tower too: its orders, and what the runway is used for.

use super::radio::name_of;
use super::{Desk, Press, Wish};
use flight::Phase;
use ground::Stage;
use occupancy::Kind;
use pilot::Order;
use shift::{Craft, Id, Shift};

/// Whether an order makes sense for an aircraft now, so that there is a button for it.
pub fn can_be_told(shift: &Shift, craft: &Craft, order: Order) -> bool {
    let (told, phase) = (craft.told(), craft.flight.aircraft.phase);
    let is_lined_up = matches!(phase, Phase::LinedUp(_));
    match order {
        Order::Approach => !told.is_cleared && !craft.is_on_ground(),
        Order::TakeOff => (craft.is_waiting() || is_lined_up) && !told.is_released,
        Order::LineUp => shift.has_tower && craft.is_waiting() && !told.is_released && !told.may_line_up,
        Order::Land => shift.has_tower && told.is_cleared && !told.may_land && !craft.is_on_ground(),
        Order::GoAround => shift.has_tower && matches!(phase, Phase::Localiser(_) | Phase::GlidePath(_)),
        Order::Taxi => craft.taxi.is_some() && !told.may_taxi,
        Order::Hold => {
            (craft.taxi.is_some() && told.may_taxi)
                || (craft.is_waiting() && (told.is_released || told.may_line_up))
                || (is_lined_up && told.is_released)
        }
        Order::Heading { .. } | Order::Altitude { .. } | Order::Speed { .. } => true,
    }
}

/// The buttons for an aircraft, at most three.
pub fn buttons(shift: &Shift, craft: &Craft) -> Vec<(String, Press)> {
    let runway = &shift.airport.runway_name;
    let stage = craft.taxi.as_ref().map(|taxi| taxi.stage);
    let is_alone = !shift.has_tower;
    let mut buttons = Vec::new();
    for order in [Order::Approach, Order::Land, Order::GoAround, Order::LineUp, Order::TakeOff, Order::Taxi, Order::Hold] {
        if !can_be_told(shift, craft, order) {
            continue;
        }
        let text = match order {
            Order::Approach => format!("Clear for the ILS {runway}  (I)"),
            Order::Land => String::from("Clear to land  (L)"),
            Order::GoAround => String::from("Go around  (A)"),
            Order::LineUp => String::from("Line up  (U)"),
            Order::TakeOff if is_alone => String::from("Clear for take-off  (T)"),
            Order::TakeOff => String::from("Take off  (T)"),
            Order::Taxi => match stage {
                Some(Stage::Parked { .. }) => String::from("Push back and taxi  (G)"),
                Some(Stage::Vacated { .. } | Stage::Leaving { .. }) => String::from("Taxi to the stand  (G)"),
                _ => String::from("Taxi on  (G)"),
            },
            _ => String::from("Hold  (H)"),
        };
        buttons.push((text, Press::Say(craft.id, order)));
    }
    buttons.truncate(3);
    buttons
}

/// What an aircraft on a stand or a taxiway does.
pub fn taxi_state(craft: &Craft, is_short: bool) -> String {
    let Some(taxi) = &craft.taxi else { return String::new() };
    let may_taxi = craft.told().may_taxi;
    let text = match taxi.stage {
        Stage::Parked { stand } if may_taxi => format!("Stand {}, waits for room", stand + 1),
        Stage::Parked { stand } => format!("Stand {}, wants to push back", stand + 1),
        Stage::Leaving { .. } => String::from("Leaves the runway"),
        Stage::Vacated { .. } if !may_taxi && is_short => String::from("Wants to taxi"),
        Stage::Vacated { .. } if !may_taxi => String::from("Off the runway, wants to taxi"),
        Stage::Vacated { .. } if taxi.goal.is_none() => String::from("Waits for a stand"),
        Stage::Vacated { .. } => String::from("Waits for room"),
        _ if !may_taxi => String::from("Holds position"),
        Stage::PushedBack { .. } => String::from("Is pushed back"),
        Stage::Out | Stage::AtRunway => String::from("Taxies to the runway"),
        Stage::In { stand, .. } | Stage::Arrived { stand } => format!("Taxies to stand {}", stand + 1),
    };
    text
}

fn use_of(shift: &Shift, id: Id) -> Option<String> {
    let craft = shift.find(id)?;
    let used = shift.runway_uses().iter().find(|used| used.id == id)?;
    let what = match used.kind {
        Kind::Landing => "cleared to land",
        Kind::RollingOut => "rolls out",
        Kind::LinedUp => "lines up",
        Kind::TakingOff => "takes off",
    };
    Some(format!("{} {what}", name_of(&craft.call)))
}

/// Who has the runway.
pub fn runway(shift: &Shift) -> String {
    let uses: Vec<String> = shift.runway_uses().iter().filter_map(|used| use_of(shift, used.id)).collect();
    match uses.as_slice() {
        [] => String::from("free"),
        [one] => one.clone(),
        [one, rest @ ..] => format!("{one}, and {} more", rest.len()),
    }
}

/// Why the runway shouldn't be given to this one yet.
pub fn why_not_yet(shift: &Shift, craft: &Craft) -> Option<String> {
    let kind = if can_be_told(shift, craft, Order::Land) {
        Kind::Landing
    } else if shift.has_tower && can_be_told(shift, craft, Order::TakeOff) {
        Kind::TakingOff
    } else {
        return None;
    };
    use_of(shift, shift.clashes_with(craft.id, kind)?)
}

impl Desk {
    /// Speaks an order to an aircraft, if it makes sense now.
    pub(super) fn give(&mut self, id: Id, order: Order, shift: &Shift, wishes: &mut Vec<Wish>) {
        if shift.find(id).is_some_and(|craft| can_be_told(shift, craft, order)) {
            self.flush(wishes);
            self.learn(order);
            wishes.push(Wish::Say(id, order));
        }
    }

    /// Chooses the next one that waits for an order: first who comes in to land, with the nearest one first, then who has left
    /// the runway, who is ready to take off, and who wants to leave a stand.
    pub(super) fn choose_next(&mut self, shift: &Shift) {
        let mut waiting: Vec<(u32, f64, Id)> = Vec::new();
        for craft in shift.craft.iter().filter(|_| shift.has_tower) {
            let ahead = shift.airport.runway.seen(craft.flight.aircraft.position).0;
            match craft.waits_for() {
                Some(Order::Land) => waiting.push((0, ahead, craft.id)),
                Some(Order::Taxi) if craft.gate.is_none() => waiting.push((1, craft.id as f64, craft.id)),
                Some(Order::TakeOff) => waiting.push((2, craft.id as f64, craft.id)),
                Some(_) => waiting.push((3, craft.id as f64, craft.id)),
                None => {}
            }
        }
        waiting.sort_by(|one, other| one.0.cmp(&other.0).then(one.1.total_cmp(&other.1)));
        let after = waiting.iter().position(|(_, _, id)| Some(*id) == self.chosen).map_or(0, |i| i + 1);
        if let Some((_, _, id)) = waiting.get(after).or(waiting.first()) {
            self.chosen = Some(*id);
        }
    }

    /// What the tower has to do next, until the player has done it once.
    pub(super) fn tower_hint(&self, shift: &Shift) -> Option<String> {
        let waiting = |order: Order| shift.craft.iter().find(|craft| craft.waits_for() == Some(order)).map(|craft| name_of(&craft.call));
        if !shift.has_tower {
            return None;
        }
        if let (Some(name), false) = (waiting(Order::Land), self.learnt.landing) {
            return Some(format!("{name} needs a clearance to land, or it goes around. N chooses it, and L clears it once the runway is free."));
        }
        if let (Some(name), false) = (waiting(Order::TakeOff), self.learnt.take_off) {
            return Some(format!("{name} is at the runway. Choose it with N, and press T when the runway is free and nobody is near."));
        }
        if let (Some(name), false) = (waiting(Order::Taxi), self.learnt.taxi) {
            return Some(format!("{name} wants to taxi. N chooses the next one that waits for you, and G sends it off."));
        }
        None
    }
}
