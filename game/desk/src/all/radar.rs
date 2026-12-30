//! What the radar knows, and its picture.

use super::radio::{thousands, trouble, warning};
use super::{Desk, Dial};
use canvas::{Align, Colour, AMBER, INK, QUIET};
use flight::{Phase, WakeCategory};
use pilot::{feet_of, knots_of, MILE};
use scope::{Look, Pen, Rings, Runway, Scope, Spot, Target, CHOSEN, DEPARTURE, NOTE, PLAIN, WARNING};
use shift::{Craft, Id, Looming, Shift, LEAST_OUT, SECOND};

/// The antenna turns once in 4 s.
const TURN: u64 = 4 * SECOND;
/// Each so many turns leave a dot, and there are so many of them.
const DOT_EACH: u64 = 3;
const DOTS: usize = 5;
/// Slower than this in m/s it neither climbs nor descends. That is 200 ft in a minute.
const LEVEL: f64 = 1.0;

/// An aircraft as the antenna last saw it.
struct Seen {
    id: Id,
    place: [f64; 2],
    velocity: [f64; 2],
    trail: Vec<[f64; 2]>,
    name: String,
    info: String,
    spot: Option<Spot>,
}

pub struct Radar {
    /// The turn that was seen last.
    turn: Option<u64>,
    seen: Vec<Seen>,
    needs_spots: bool,
    /// What will go wrong soon, as of this turn.
    pub(super) looming: Vec<Looming>,
}

impl Radar {
    pub fn new() -> Radar {
        Radar { turn: None, seen: Vec::new(), needs_spots: true, looming: Vec::new() }
    }

    pub fn place_of(&self, id: Id) -> Option<[f64; 2]> {
        self.seen.iter().find(|seen| seen.id == id).map(|seen| seen.place)
    }

    pub fn forget_spots(&mut self) {
        self.needs_spots = true;
    }

    /// Looks at the sky if the antenna has come round since the last time. Whoever is new shows at once, or they would call
    /// before they can be seen.
    pub fn sweep(&mut self, shift: &Shift) {
        let turn = shift.tick / TURN;
        let is_new_turn = self.turn != Some(turn);
        // Whoever is beside the runway or stands on it doesn't show.
        let is_hidden = |craft: &Craft| matches!(craft.flight.aircraft.phase, Phase::Holding(_) | Phase::Taxi(_) | Phase::LinedUp(_));
        let shown: Vec<&Craft> = shift.craft.iter().filter(|craft| !is_hidden(craft)).collect();
        if !is_new_turn && shown.iter().all(|craft| self.place_of(craft.id).is_some()) {
            return;
        }
        self.turn = Some(turn);
        if is_new_turn {
            self.looming = shift.looming();
        }
        self.needs_spots = true;
        let mut seen = Vec::with_capacity(shown.len());
        for craft in shown {
            let old = self.seen.iter().position(|old| old.id == craft.id);
            if let (Some(i), false) = (old, is_new_turn) {
                seen.push(self.seen.remove(i));
                continue;
            }
            let aircraft = &craft.flight.aircraft;
            let place = [aircraft.position.x, aircraft.position.y];
            let velocity = aircraft.ground_velocity(shift.wind_at(aircraft.position.z));
            let (mut trail, spot) = match old {
                Some(i) => (std::mem::take(&mut self.seen[i].trail), self.seen[i].spot),
                None => (Vec::new(), None),
            };
            if turn % DOT_EACH == 0 {
                if let Some(i) = old {
                    trail.insert(0, self.seen[i].place);
                    trail.truncate(DOTS);
                }
            }
            let arrow = if velocity.z > LEVEL { '↑' } else if velocity.z < -LEVEL { '↓' } else { ' ' };
            let speed = knots_of(velocity.x.hypot(velocity.y));
            seen.push(Seen {
                id: craft.id,
                place,
                velocity: [velocity.x, velocity.y],
                trail,
                name: format!("{}{}", craft.call.code, craft.call.number),
                info: format!("{:03}{arrow}{speed:03}{}", (feet_of(aircraft.position.z) + 50) / 100, wake_mark(craft)),
                spot,
            });
        }
        self.seen = seen;
    }
}

/// Most are medium, so only the others say what they are.
fn wake_mark(craft: &Craft) -> &'static str {
    match craft.flight.performance.wake {
        WakeCategory::Light => " L",
        WakeCategory::Medium => "",
        WakeCategory::Heavy => " H",
        WakeCategory::Super => " S",
    }
}

impl Desk {
    pub(super) fn draw_radar(&mut self, shift: &Shift, scope: &mut Scope<'_>) {
        let runway = shift.airport.runway;
        let threshold = [runway.threshold.x, runway.threshold.y];
        let (east, north) = flight::direction(runway.heading);
        let end = [threshold[0] + east * shift.airport.length, threshold[1] + north * shift.airport.length];
        scope.rings(&Rings { middle: threshold, step: 5.0 * MILE, count: 8 });
        for ground in &shift.airport.high_ground {
            scope.high_ground(&ground.corners, &thousands(ground.lowest));
        }
        scope.runway(&Runway { threshold, end }, 20);
        let wanted = self.chosen.and_then(|id| shift.find(id)).and_then(|craft| craft.gate);
        let has_departures = shift.planned_departures() > 0;
        for (i, gate) in shift.airport.gates.iter().enumerate().filter(|(_, gate)| gate.is_exit && has_departures) {
            let (place, is_wanted) = (gate.place(&shift.airport), wanted == Some(i));
            let colour = if is_wanted { CHOSEN } else { DEPARTURE };
            scope.note(place, [0.0, 0.0], Align::Centre, if is_wanted { 13.0 } else { 10.0 }, &gate.name, colour);
        }
        for incident in shift.incidents.iter().filter(|incident| incident.to.is_none()) {
            if let (Some(one), Some(other)) = (self.radar.place_of(incident.between.0), self.radar.place_of(incident.between.1)) {
                scope.line(one, other, Pen::new(2.0, WARNING));
            }
        }
        for looming in &self.radar.looming {
            if let (Some(one), Some(other)) = (self.radar.place_of(looming.between.0), self.radar.place_of(looming.between.1)) {
                scope.line(one, other, Pen::new(1.6, AMBER).dashed(6.0, 5.0));
            }
        }
        // Beside the line, between the two.
        for gap in shift.gaps() {
            if let (Some(one), Some(other)) = (self.radar.place_of(gap.ahead), self.radar.place_of(gap.behind)) {
                let middle = [0.5 * (one[0] + other[0]), 0.5 * (one[1] + other[1])];
                // Rounded down, or a gap that is too small could look right.
                let text = format!("{:.1} / {:.0}", (gap.miles * 10.0).floor() / 10.0, gap.needed);
                let colour = if gap.miles < gap.needed { WARNING } else { QUIET };
                scope.note(middle, [30.0 * north, 30.0 * east + 5.5], Align::Centre, 11.0, &text, colour);
            }
        }

        // The chosen one comes last, so that it lies on top. It is the last one for the search of spots too, or a choice
        // would move all labels.
        let mut order: Vec<usize> = (0..self.radar.seen.len()).collect();
        let looks: Vec<(Id, Look)> = self.radar.seen.iter().map(|seen| (seen.id, self.look(shift, seen.id))).collect();
        let target = |i: usize| {
            let Seen { place, velocity, trail, name, info, .. } = &self.radar.seen[i];
            Target { place: *place, velocity: *velocity, trail, look: looks[i].1, name, info }
        };
        let mut targets: Vec<Target<'_>> = order.iter().map(|&i| target(i)).collect();
        let mut spots: Vec<Spot> = self.radar.seen.iter().map(|seen| seen.spot.unwrap_or_default()).collect();
        if self.radar.needs_spots {
            spots = scope.spots(&targets, &spots);
        }
        if let Some(last) = order.iter().position(|&i| Some(looks[i].0) == self.chosen) {
            let i = order.remove(last);
            order.push(i);
        }
        targets = order.iter().map(|&i| target(i)).collect();
        let ordered: Vec<Spot> = order.iter().map(|&i| spots[i]).collect();
        scope.targets(&targets, &ordered);

        let mut places = Vec::with_capacity(order.len());
        for (place, &i) in order.iter().enumerate() {
            let pixel = scope.view().pixel(targets[place].place);
            places.push((looks[i].0, pixel, scope.label_area(&targets[place], ordered[place])));
        }
        self.targets = places;
        for (seen, spot) in self.radar.seen.iter_mut().zip(spots) {
            seen.spot = Some(spot);
        }
        self.radar.needs_spots = false;
        self.draw_orders(shift, scope);
    }

    fn look(&self, shift: &Shift, id: Id) -> Look {
        if shift.is_too_close(id) {
            Look::Warning
        } else if self.chosen == Some(id) {
            Look::Chosen
        } else if shift.find(id).is_some_and(|craft| craft.gate.is_some()) {
            Look::Departure
        } else {
            Look::Plain
        }
    }

    /// The heading that is being drawn, and the height that is being dialled.
    fn draw_orders(&self, shift: &Shift, scope: &mut Scope<'_>) {
        if let (Some(degrees), Some(drag)) = (self.drawn_heading(), self.drag) {
            if let Some([x, y]) = self.radar.place_of(drag.id) {
                let to = scope.view().place(self.pointer);
                let length = (to[0] - x).hypot(to[1] - y);
                // Along the heading that will be spoken, which isn't quite where the pointer is.
                let (east, north) = flight::direction(degrees as f64 * pilot::DEGREE);
                let end = [x + east * length, y + north * length];
                scope.line([x, y], end, Pen::new(1.6, CHOSEN).dashed(7.0, 5.0));
                scope.line(end, end, Pen::new(9.0, CHOSEN));
                // Beyond the end, where the line isn't.
                scope.note(end, [26.0 * east, 6.5 - 20.0 * north], Align::Centre, 13.0, &format!("{degrees:03}"), CHOSEN);
            }
        }
        if let Some(dialled) = self.dialled.filter(|dialled| dialled.dial == Dial::Height) {
            if let (Some(place), Some(craft)) = (self.radar.place_of(dialled.id), shift.find(dialled.id)) {
                let is_lower = dialled.value < feet_of(craft.flight.aircraft.position.z);
                let text = format!("{} to {} ft", if is_lower { "Down" } else { "Up" }, thousands(dialled.value));
                scope.note(place, [0.0, 26.0], Align::Centre, 13.0, &text, CHOSEN);
            }
        }
    }

    /// The name of the place at the top, and at the bottom what to do next or what is wrong.
    pub(super) fn draw_notes(&self, shift: &Shift, scope: &mut Scope<'_>) {
        let line = self.draw_line(scope, shift.has_tower);
        let view = *scope.view();
        let (scale, height) = (view.scale(), view.size()[1]);
        let mut write = |x: f64, y: f64, capital: f64, text: &str, colour: Colour| self.draw_words(scope, [x, y], capital, text, colour);
        let place = if self.is_outside { "Tower" } else { "Approach" };
        write(18.0, 32.0 * scale, 13.0, &format!("{} {place}", shift.airport.name), if self.is_outside { INK } else { NOTE });
        let close: Vec<String> = shift
            .incidents
            .iter()
            .filter(|incident| incident.to.is_none())
            .map(trouble)
            .collect();
        let mut y = height - (22.0 + line) * scale;
        if let Some(hint) = self.hint(shift) {
            write(18.0, y, 13.0, &hint, PLAIN);
            y -= 26.0 * scale;
        }
        let soon: Vec<String> = self.radar.looming.iter().filter_map(|looming| warning(looming, shift)).collect();
        for text in soon.iter().take(3) {
            write(18.0, y, 13.0, text, AMBER);
            y -= 26.0 * scale;
        }
        for text in close.iter().take(3) {
            write(18.0, y, 15.0, text, WARNING);
            y -= 26.0 * scale;
        }
    }

    /// What to do next. It goes away once it was done.
    fn hint(&self, shift: &Shift) -> Option<String> {
        if let Some(hint) = self.tower_hint(shift) {
            return Some(hint);
        }
        let has_waiting = shift.craft.iter().any(|craft| craft.is_waiting() && !craft.told().is_released);
        if self.is_outside {
            let is_followed = self.tower.followed.is_some();
            return Some(String::from(match (self.chosen, is_followed) {
                (_, true) => "F or a drag lets go of it. V goes back to the radar.",
                (Some(_), false) => "F follows the chosen aircraft. V goes back to the radar.",
                _ => "Drag to look around, and turn the wheel for the binoculars. V goes back to the radar.",
            }));
        }
        if shift.craft.is_empty() {
            None
        } else if has_waiting && !self.learnt.take_off {
            Some(String::from("An aircraft is ready to take off. Click it in the list, and press T when there is a gap."))
        } else if self.chosen.and_then(|id| shift.find(id)).is_some_and(|craft| craft.gate.is_some()) && shift.departed == 0 {
            Some(format!("Take a departure out by its gate at {} ft or more.", thousands(LEAST_OUT)))
        } else if !self.learnt.heading {
            Some(String::from("Drag from an aircraft to give it a heading. Or press Enter and type its orders."))
        } else if !self.learnt.height {
            Some(String::from("Turn the wheel over an aircraft to change its height. 3,000 ft suits the final approach."))
        } else if !self.learnt.approach {
            Some(String::from(
                "Point it at the line to the runway, at most 45 degrees off, from 9 miles out or more. Then press I for the ILS.",
            ))
        } else if !self.learnt.looking && shift.craft.iter().any(|craft| matches!(craft.flight.aircraft.phase, Phase::GlidePath(_))) {
            Some(String::from("Press V to look out of the tower and see it land."))
        } else {
            None
        }
    }
}
