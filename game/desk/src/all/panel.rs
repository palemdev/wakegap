//! The panel at the right: the time, the score, the aircraft, the orders for the chosen one, and the radio.

use super::ground::{buttons, runway, taxi_state, why_not_yet};
use super::radio::{phrase, thousands};
use super::{scale_of, value_of, Desk, Dial, Dialled, Press};
use canvas::{faded, wrapped, Align, Area, Canvas, Colour, Grid, Sheet, AMBER, INK, QUIET};
use flight::{Phase, WakeCategory};
use pilot::MILE;
use scope::{Scope, CHOSEN, DEPARTURE, PLAIN, WARNING};
use shift::{spoken, Craft, Shift, Voice, SECOND};
use tb_types::{Quad, Stroke};

/// In units of the design, as all lengths here.
pub const WIDTH: f64 = 420.0;
const EDGE: f64 = 20.0;
const INNER: f64 = WIDTH - 2.0 * EDGE;
const STRIPS: f64 = 158.0;
const STRIP: f64 = 46.0;
/// As many as fit above the orders.
const MOST_STRIPS: usize = 8;
const STRIPS_HEIGHT: f64 = STRIP * MOST_STRIPS as f64;
/// If there are more, all take one line instead of two.
const LOW_STRIP: f64 = 28.0;
const MOST_LOW_STRIPS: usize = 13;
const ORDERS: f64 = STRIPS + STRIPS_HEIGHT + 16.0;
const RADIO: f64 = ORDERS + 216.0;
const LINE: f64 = 20.0;
const BOTTOM: f64 = 1064.0;

const BACK: Colour = [0.0056, 0.0080, 0.0103, 1.0];
const RAISED: Colour = [0.0137, 0.0194, 0.0232, 1.0];
const RAISED_MORE: Colour = [0.030, 0.042, 0.050, 1.0];

struct Panel<'a, 'b> {
    canvas: &'a mut Canvas<'b>,
    grid: Grid,
    pointer: [f64; 2],
    buttons: Vec<(Area, Press)>,
}

impl Panel<'_, '_> {
    fn text(&mut self, x: f64, y: f64, align: Align, capital: f64, text: &str, colour: Colour) {
        self.canvas.text(self.grid.across(x), self.grid.down(y), align, self.grid.scale * capital, text, colour);
    }

    fn button(&mut self, [x, y, w, h]: [f64; 4], text: &str, press: Press, is_on: bool) {
        let place = self.grid.area(x, y, w, h);
        let is_near = super::has(&place, self.pointer);
        self.canvas.fill(place, if is_near { RAISED_MORE } else { RAISED });
        self.text(x + 0.5 * w, y + 0.5 * h + 5.5, Align::Centre, 11.0, text, if is_on { CHOSEN } else { INK });
        self.buttons.push((place, press));
    }
}

impl Desk {
    /// The whole picture. What the mouse hits goes by the last one.
    pub fn draw(&mut self, shift: &Shift, sheet: &Sheet) -> (Vec<Stroke>, Vec<Quad>) {
        let mut scope = Scope::new(self.view(), sheet, self.letters);
        let rain = if self.is_outside { self.draw_sights(shift, &mut scope) } else { Vec::new() };
        if !self.is_outside {
            self.draw_radar(shift, &mut scope);
        }
        self.draw_notes(shift, &mut scope);
        self.draw_panel(shift, scope.canvas());
        let (mut strokes, quads) = scope.into_parts();
        strokes.extend(rain);
        (strokes, quads)
    }

    fn draw_panel(&mut self, shift: &Shift, canvas: &mut Canvas<'_>) {
        let grid = Grid { x: self.panel_left(), y: 0.0, scale: scale_of(self.size) };
        let mut panel = Panel { canvas, grid, pointer: self.pointer, buttons: Vec::new() };
        let window = panel.canvas.window();
        panel.canvas.fill(Area { x: grid.x, y: 0.0, w: window.w - grid.x, h: window.h }, BACK);
        self.draw_head(shift, &mut panel);
        self.draw_strips(shift, &mut panel);
        self.draw_dials(shift, &mut panel);
        draw_radio(shift, &mut panel);
        self.buttons = panel.buttons;
    }

    fn draw_head(&self, shift: &Shift, panel: &mut Panel<'_, '_>) {
        let seconds = shift.tick / SECOND;
        panel.text(EDGE, 38.0, Align::Left, 18.0, &format!("{:02}:{:02}", seconds / 60, seconds % 60), INK);
        let x = 128.0;
        panel.button([x, 16.0, 76.0, 30.0], if self.is_paused { "Paused" } else { "Pause" }, Press::Pause, self.is_paused);
        for i in 0..4 {
            let pace = 1 << i;
            let place = [x + 84.0 + 48.0 * i as f64, 16.0, 44.0, 30.0];
            panel.button(place, &format!("{pace}x"), Press::Pace(pace), !self.is_paused && self.pace == pace);
        }
        let departures = shift.planned_departures();
        let mut done = format!("Landed {} of {}", shift.landed, shift.planned() - departures);
        if departures > 0 {
            done = format!("{done}   Out {} of {departures}", shift.departed);
        }
        panel.text(EDGE, 82.0, Align::Left, 12.0, &done, INK);
        let wrong = shift.incidents.len();
        let colour = if wrong > 0 { WARNING } else { INK };
        panel.text(EDGE + INNER, 82.0, Align::Right, 12.0, &format!("Mistakes {wrong}"), colour);
        let mut more = String::new();
        if shift.gone_around > 0 {
            more = format!("Gone around {}", shift.gone_around);
        }
        if shift.lost > 0 {
            more = format!("{more}{}Left the airspace {}", if more.is_empty() { "" } else { "   " }, shift.lost);
        }
        panel.text(EDGE, 108.0, Align::Left, 12.0, &more, WARNING);
        let colour = if shift.is_low_visibility() { AMBER } else { QUIET };
        panel.text(EDGE + INNER, 108.0, Align::Right, 10.0, &weather(shift, more.is_empty()), colour);
        let is_used = shift.has_tower && !shift.runway_uses().is_empty();
        let mut runway_line = format!("Runway {}", shift.airport.runway_name);
        if shift.has_tower {
            runway_line = format!("{runway_line}: {}", runway(shift));
        }
        panel.text(EDGE, STRIPS - 10.0, Align::Left, 10.0, &runway_line, if is_used { INK } else { QUIET });
        let (degrees, knots) = spoken(shift.ground_wind);
        let wind = if knots == 0 { String::from("No wind") } else { format!("Wind from {:03}, {knots} kt", ((degrees + 5) / 10 * 10).max(10)) };
        panel.text(EDGE + INNER, STRIPS - 10.0, Align::Right, 10.0, &wind, QUIET);
    }

    fn draw_strips(&self, shift: &Shift, panel: &mut Panel<'_, '_>) {
        let is_low = shift.craft.len() > MOST_STRIPS;
        let (step, most) = if is_low { (LOW_STRIP, MOST_LOW_STRIPS) } else { (STRIP, MOST_STRIPS) };
        for (i, craft) in shift.craft.iter().take(most).enumerate() {
            let y = STRIPS + step * i as f64;
            let (is_chosen, is_close) = (self.chosen == Some(craft.id), shift.is_too_close(craft.id));
            let place = panel.grid.area(EDGE, y, INNER, step - 4.0);
            let is_near = super::has(&place, self.pointer);
            panel.canvas.fill(place, if is_chosen || is_near { RAISED_MORE } else { RAISED });
            let colour = if is_close { WARNING } else if is_chosen { CHOSEN } else if craft.gate.is_some() { DEPARTURE } else { PLAIN };
            let mark = panel.grid.area(EDGE, y, 3.0, step - 4.0);
            panel.canvas.fill(mark, colour);
            let name = format!("{}{}", craft.call.code, craft.call.number);
            panel.text(EDGE + 12.0, y + 18.0, Align::Left, 11.5, &name, colour);
            panel.text(EDGE + 104.0, y + 18.0, Align::Left, 10.0, wake_letter(craft), QUIET);
            let aircraft = &craft.flight.aircraft;
            let from = aircraft.position - shift.airport.runway.threshold;
            let miles = if craft.is_on_ground() { String::new() } else { format!("{:.0} NM", from.x.hypot(from.y) / MILE) };
            // Amber if it waits for the player.
            let state_colour = if shift.has_tower && craft.waits_for().is_some() { AMBER } else { INK };
            if is_low {
                panel.text(EDGE + 160.0, y + 17.0, Align::Left, 9.0, &state_of(shift, craft, true), state_colour);
            } else {
                let gate = craft.gate.and_then(|gate| shift.airport.gates.get(gate));
                if let Some(gate) = gate {
                    panel.text(EDGE + 170.0, y + 18.0, Align::Left, 10.0, &format!("Out by {}", gate.name), DEPARTURE);
                }
                panel.text(EDGE + INNER - 10.0, y + 18.0, Align::Right, 10.0, &miles, QUIET);
                panel.text(EDGE + 12.0, y + 35.0, Align::Left, 10.0, &state_of(shift, craft, false), state_colour);
            }
            panel.buttons.push((place, Press::Choose(craft.id)));
        }
    }

    fn draw_dials(&self, shift: &Shift, panel: &mut Panel<'_, '_>) {
        let Some(craft) = self.chosen.and_then(|id| shift.find(id)) else {
            panel.text(EDGE, ORDERS + 12.0, Align::Left, 10.0, "Click an aircraft to give it orders.", QUIET);
            return;
        };
        panel.text(EDGE, ORDERS + 12.0, Align::Left, 10.0, &format!("Orders for {}{}", craft.call.code, craft.call.number), QUIET);
        let told = craft.told();
        for (i, (dial, name)) in [(Dial::Heading, "Heading"), (Dial::Height, "Height"), (Dial::Speed, "Speed")].iter().enumerate() {
            // An arrival that has landed flies no more.
            if craft.is_on_ground() && craft.gate.is_none() {
                break;
            }
            let y = ORDERS + 24.0 + 40.0 * i as f64;
            let waiting = match self.dialled {
                Some(Dialled { id, dial: turned, value, .. }) if id == craft.id && turned == *dial => Some(value),
                _ => None,
            };
            let value = waiting.unwrap_or(value_of(&told, *dial));
            let text = match dial {
                Dial::Heading => format!("{value:03}"),
                Dial::Height => format!("{} ft", thousands(value)),
                Dial::Speed => format!("{value} kt"),
            };
            panel.text(EDGE, y + 23.0, Align::Left, 12.0, name, INK);
            panel.text(EDGE + 200.0, y + 23.0, Align::Right, 13.0, &text, if waiting.is_some() { CHOSEN } else { INK });
            let (less, more) = if *dial == Dial::Heading { ("Left", "Right") } else { ("-", "+") };
            panel.button([EDGE + 224.0, y, 74.0, 34.0], less, Press::Turn(craft.id, *dial, -1), false);
            panel.button([EDGE + 304.0, y, 74.0, 34.0], more, Press::Turn(craft.id, *dial, 1), false);
        }
        let buttons = buttons(shift, craft);
        let wide = (INNER + 6.0) / buttons.len().max(1) as f64;
        for (i, (text, press)) in buttons.iter().enumerate() {
            panel.button([EDGE + wide * i as f64, ORDERS + 148.0, wide - 6.0, 38.0], text, *press, false);
        }
        if buttons.is_empty() {
            let text = if told.is_released && craft.is_waiting() {
                String::from("Cleared for take-off")
            } else if told.is_cleared && !craft.is_on_ground() {
                format!("Cleared for the ILS {}", shift.airport.runway_name)
            } else {
                String::new()
            };
            panel.text(EDGE, ORDERS + 172.0, Align::Left, 12.0, &text, PLAIN);
        }
        if let Some(why) = why_not_yet(shift, craft) {
            panel.text(EDGE, ORDERS + 204.0, Align::Left, 10.0, &format!("Not yet: {why}"), AMBER);
        }
    }
}

/// The time of day, and what there is to see. With enough room also what fog changes.
fn weather(shift: &Shift, has_room: bool) -> String {
    let (minutes, sky) = ((shift.hour() * 60.0) as u32, shift.sky());
    let far = match sky.visibility {
        far if far >= 10_000.0 => String::from("clear"),
        far if far >= 2_000.0 => format!("{:.0} km", far / 1_000.0),
        far => format!("{:.0} m", (far / 50.0).round() * 50.0),
    };
    let what = if shift.is_low_visibility() {
        format!("fog, {far}{}", if has_room { ", runway free by 2 NM" } else { "" })
    } else if sky.rain >= 0.1 {
        format!("rain, {far}")
    } else if shift.wetness() > 0.3 {
        format!("wet runway, {far}")
    } else {
        far
    };
    format!("{:02}:{:02}, {what}", minutes / 60, minutes % 60)
}

/// The last calls, with the newest at the bottom.
fn draw_radio(shift: &Shift, panel: &mut Panel<'_, '_>) {
    panel.text(EDGE, RADIO + 12.0, Align::Left, 10.0, "Radio", QUIET);
    // In a window with less room there may be no line at all.
    let bottom = (panel.canvas.window().h / panel.grid.scale - 16.0).min(BOTTOM);
    let mut y = bottom;
    for (i, said) in shift.said.iter().rev().enumerate() {
        let colour = if matches!(said.voice, Voice::Controller(_)) { CHOSEN } else { PLAIN };
        let text = phrase(said, &shift.airport.runway_name);
        let lines = wrapped(panel.canvas, &text, panel.grid.scale * 11.0, panel.grid.scale * INNER, 3);
        let top = y - LINE * (lines.len() as f64 - 1.0);
        if top < RADIO + 34.0 {
            break;
        }
        for (j, line) in lines.iter().enumerate() {
            panel.text(EDGE, top + LINE * j as f64, Align::Left, 11.0, line, faded(colour, if i < 2 { 1.0 } else { 0.65 }));
        }
        y = top - LINE - 4.0;
    }
}

fn wake_letter(craft: &Craft) -> &'static str {
    match craft.flight.performance.wake {
        WakeCategory::Light => "Light",
        WakeCategory::Medium => "Medium",
        WakeCategory::Heavy => "Heavy",
        WakeCategory::Super => "Super",
    }
}

/// What it does now. A short one goes on the same line as its name.
fn state_of(shift: &Shift, craft: &Craft, is_short: bool) -> String {
    let told = craft.told();
    match craft.flight.aircraft.phase {
        Phase::Ground(_) => String::from("On the runway"),
        Phase::Flare(_) => String::from("Landing"),
        Phase::Holding(_) => {
            let wait = shift.wake_wait(craft);
            let what = match (told.is_released, is_short) {
                _ if !told.is_released && told.may_line_up => "Lining up",
                (true, true) => "Cleared",
                (true, false) => "Cleared for take-off",
                (false, true) => "Ready",
                (false, false) => "Ready to take off",
            };
            let wake = if wait > 0 { format!(", wake {}:{:02}", wait / 60, wait % 60) } else { String::new() };
            // How far the next one on final is, since it needs the runway too.
            let next = shift.next_on_final().map_or(String::new(), |miles| format!(", next in {miles:.0} NM"));
            format!("{what}{wake}{next}")
        }
        Phase::TakeOff(_) => String::from("Taking off"),
        Phase::LinedUp(_) => String::from("On the runway, ready to take off"),
        Phase::Taxi(_) => taxi_state(craft, is_short),
        Phase::GlidePath(_) if shift.has_tower => {
            let what = if told.may_land { "cleared to land" } else { "not cleared to land" };
            if is_short { format!("ILS, {what}") } else { format!("On the ILS, {} kt, {what}", told.knots) }
        }
        Phase::GlidePath(_) => format!("On the ILS, {} kt", told.knots),
        Phase::Localiser(_) if is_short => format!("Localiser, {} ft, {} kt", thousands(told.feet), told.knots),
        Phase::Localiser(_) => format!("On the localiser, {} ft, {} kt", thousands(told.feet), told.knots),
        Phase::Free | Phase::ClimbOut(_) => {
            let ils = if told.is_cleared { ", ILS" } else { "" };
            let heading = if is_short { "" } else { "Heading " };
            format!("{heading}{:03}, {} ft, {} kt{ils}", told.degrees, thousands(told.feet), told.knots)
        }
    }
}
