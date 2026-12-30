//! The panel at the right: the time, the score, the aircraft, the orders for the chosen one, and the radio.

use super::radio::{phrase, thousands};
use super::{scale_of, value_of, Desk, Dial, Dialled, Press};
use canvas::{faded, wrapped, Align, Area, Canvas, Colour, Grid, Sheet, INK, QUIET};
use flight::{Phase, WakeCategory};
use pilot::MILE;
use scope::{Scope, CHOSEN, PLAIN, WARNING};
use shift::{Craft, Shift, Voice, SECOND};
use tb_types::{Quad, Stroke};

/// In units of the design, as all lengths here.
pub const WIDTH: f64 = 420.0;
const EDGE: f64 = 20.0;
const INNER: f64 = WIDTH - 2.0 * EDGE;
const STRIPS: f64 = 158.0;
const STRIP: f64 = 46.0;
/// As many as fit above the orders.
const MOST_STRIPS: usize = 8;
const ORDERS: f64 = STRIPS + STRIP * MOST_STRIPS as f64 + 16.0;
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
        self.draw_radar(shift, &mut scope);
        self.draw_notes(shift, &mut scope);
        self.draw_panel(shift, scope.canvas());
        scope.into_parts()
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
        panel.text(EDGE, 82.0, Align::Left, 12.0, &format!("Landed {} of {}", shift.landed, shift.planned()), INK);
        let close = shift.incidents.len();
        panel.text(EDGE + 170.0, 82.0, Align::Left, 12.0, &format!("Too close {close}"), if close > 0 { WARNING } else { INK });
        let mut more = String::new();
        if shift.gone_around > 0 {
            more = format!("Gone around {}", shift.gone_around);
        }
        if shift.lost > 0 {
            more = format!("{more}{}Left the airspace {}", if more.is_empty() { "" } else { "   " }, shift.lost);
        }
        panel.text(EDGE, 108.0, Align::Left, 12.0, &more, WARNING);
        panel.text(EDGE, STRIPS - 10.0, Align::Left, 10.0, &format!("Arrivals, runway {}", shift.airport.runway_name), QUIET);
    }

    fn draw_strips(&self, shift: &Shift, panel: &mut Panel<'_, '_>) {
        for (i, craft) in shift.craft.iter().take(MOST_STRIPS).enumerate() {
            let y = STRIPS + STRIP * i as f64;
            let (is_chosen, is_close) = (self.chosen == Some(craft.id), shift.is_too_close(craft.id));
            let place = panel.grid.area(EDGE, y, INNER, STRIP - 4.0);
            let is_near = super::has(&place, self.pointer);
            panel.canvas.fill(place, if is_chosen || is_near { RAISED_MORE } else { RAISED });
            let colour = if is_close { WARNING } else if is_chosen { CHOSEN } else { PLAIN };
            let mark = panel.grid.area(EDGE, y, 3.0, STRIP - 4.0);
            panel.canvas.fill(mark, colour);
            let name = format!("{}{}", craft.call.code, craft.call.number);
            panel.text(EDGE + 12.0, y + 18.0, Align::Left, 11.5, &name, colour);
            panel.text(EDGE + 104.0, y + 18.0, Align::Left, 10.0, wake_letter(craft), QUIET);
            let aircraft = &craft.flight.aircraft;
            let from = aircraft.position - shift.airport.runway.threshold;
            let miles = format!("{:.0} NM", from.x.hypot(from.y) / MILE);
            panel.text(EDGE + INNER - 10.0, y + 18.0, Align::Right, 10.0, &miles, QUIET);
            panel.text(EDGE + 12.0, y + 35.0, Align::Left, 10.0, &state_of(craft), INK);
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
        let place = [EDGE, ORDERS + 148.0, INNER, 38.0];
        if told.is_cleared {
            let text = format!("Cleared for the ILS {}", shift.airport.runway_name);
            panel.text(EDGE, ORDERS + 172.0, Align::Left, 12.0, &text, PLAIN);
        } else {
            let text = format!("Clear for the ILS {}  (I)", shift.airport.runway_name);
            panel.button(place, &text, Press::Clear(craft.id), false);
        }
    }
}

/// The last calls, with the newest at the bottom.
fn draw_radio(shift: &Shift, panel: &mut Panel<'_, '_>) {
    panel.text(EDGE, RADIO + 12.0, Align::Left, 10.0, "Radio", QUIET);
    // In a window with less room there may be no line at all.
    let bottom = (panel.canvas.window().h / panel.grid.scale - 16.0).min(BOTTOM);
    let mut y = bottom;
    for (i, said) in shift.said.iter().rev().enumerate() {
        let colour = if matches!(said.voice, Voice::Controller(_)) { CHOSEN } else { PLAIN };
        let text = phrase(said, shift.airport.runway_name);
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

fn state_of(craft: &Craft) -> String {
    let told = craft.told();
    match craft.flight.aircraft.phase {
        Phase::Ground(_) => String::from("On the runway"),
        Phase::Flare(_) => String::from("Landing"),
        Phase::GlidePath(_) => format!("On the ILS, {} kt", told.knots),
        Phase::Localiser(_) => format!("On the localiser, {} ft, {} kt", thousands(told.feet), told.knots),
        Phase::Free => {
            let ils = if told.is_cleared { ", ILS" } else { "" };
            format!("Heading {:03}, {} ft, {} kt{ils}", told.degrees, thousands(told.feet), told.knots)
        }
    }
}
