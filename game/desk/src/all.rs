//! The controller's desk: the radar or the view out of the tower with the mouse on it, and beside it a panel with the
//! aircraft, the orders and the radio.
//!
//! It never changes the shift. What the player does comes out as a `Wish`, and the program passes it on. The radar shows
//! where aircraft were when its antenna last swept them, which is up to 4 s ago.

mod ground;
mod panel;
mod radar;
mod radio;
mod typing;
mod window;
#[cfg(test)]
mod tests;

use canvas::Area;
use math::{clamp, clamp_finite};
use pilot::{Order, Told, LEAST_FEET, MILE, MOST_FEET};
use scope::View;
use shift::{Airport, Id, Looming, Shift};
use tb_types::{Event, Quad, Stroke, Texture};
use tower::Tower;

pub use radio::{phrase, trouble, warning};

use radar::Radar;

/// SDL's numbers of keys.
const KEY_A: u32 = 4;
const KEY_F: u32 = 9;
const KEY_G: u32 = 10;
const KEY_H: u32 = 11;
const KEY_I: u32 = 12;
const KEY_L: u32 = 15;
const KEY_M: u32 = 16;
const KEY_N: u32 = 17;
const KEY_T: u32 = 23;
const KEY_U: u32 = 24;
const KEY_V: u32 = 25;
const KEY_1: u32 = 30;
const KEY_4: u32 = 33;
const KEY_ENTER: u32 = 40;
const KEY_ESCAPE: u32 = 41;
const KEY_BACKSPACE: u32 = 42;
const KEY_SPACE: u32 = 44;
const KEY_OTHER_ENTER: u32 = 88;
const LEFT: u32 = 1;
const RIGHT: u32 = 3;

/// How much of the world the window shows from top to bottom, in miles.
const SPAN: f64 = 62.0;
const LEAST_SPAN: f64 = 15.0;
const MOST_SPAN: f64 = 100.0;
const ZOOM: f64 = 1.12;
/// The pointer has to move this far before a press becomes a drag, in units of the design.
const DRAG: f64 = 10.0;
/// So near to an aircraft counts as on it.
const REACH: f64 = 14.0;
/// Headings are given in steps of this, in degrees.
const HEADING_STEP: u32 = 5;
const FEET_STEP: u32 = 1_000;
const KNOTS_STEP: u32 = 10;
/// What the player can ask for. Pilots may still refuse it.
const LEAST_KNOTS: u32 = 130;
const MOST_KNOTS: u32 = 250;
/// A number that was dialled is spoken once it has rested for so many seconds, so that it is one order and not five.
const REST: f64 = 0.7;

/// What the player wants.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wish {
    Say(Id, Order),
    /// The menu, with the time standing still.
    Menu,
    /// Sound on or off.
    Sound,
}

/// A number of an order that a wheel or a button turns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Dial {
    Heading,
    Height,
    Speed,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Dialled {
    id: Id,
    dial: Dial,
    value: u32,
    /// Seconds until it is spoken.
    wait: f64,
}

/// A press on an aircraft on the radar, from which a heading can be drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Drag {
    id: Id,
    from: [f64; 2],
    /// Whether the pointer has moved far enough.
    is_drawn: bool,
}

/// What a click on the panel does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Press {
    Choose(Id),
    Turn(Id, Dial, i32),
    Say(Id, Order),
    Pause,
    Pace(u32),
}

/// What the player has done once, so that the hint can go on to the next thing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Learnt {
    heading: bool,
    height: bool,
    approach: bool,
    take_off: bool,
    landing: bool,
    taxi: bool,
    looking: bool,
}

pub struct Desk {
    letters: Texture,
    /// The window's, in pixels.
    size: (u32, u32),
    span: f64,
    pointer: [f64; 2],
    chosen: Option<Id>,
    drag: Option<Drag>,
    dialled: Option<Dialled>,
    /// The orders that are being typed.
    line: Option<typing::Line>,
    pace: u32,
    is_paused: bool,
    learnt: Learnt,
    radar: Radar,
    tower: Tower,
    /// One looks out of the tower, and not at the radar.
    is_outside: bool,
    /// The pointer turns the view, and was here last.
    turning: Option<[f64; 2]>,
    /// The part of a step of the shift that has passed since its last one.
    share: f64,
    /// Where the aircraft and their labels are in the last picture, and the panel's buttons.
    targets: Vec<(Id, [f64; 2], Area)>,
    buttons: Vec<(Area, Press)>,
}

impl Desk {
    /// `letters` is the texture that was made of `canvas::letters`.
    pub fn new(letters: Texture, size: (u32, u32), airport: &Airport) -> Desk {
        Desk {
            letters,
            size,
            span: SPAN,
            pointer: [0.0, 0.0],
            chosen: None,
            drag: None,
            dialled: None,
            line: None,
            pace: 1,
            is_paused: false,
            learnt: Learnt::default(),
            radar: Radar::new(),
            tower: Tower::new(airport),
            is_outside: false,
            turning: None,
            share: 1.0,
            targets: Vec::new(),
            buttons: Vec::new(),
        }
    }

    /// For another shift. The window and what the player has learnt stay.
    pub fn clear(&mut self, airport: &Airport) {
        let mut fresh = Desk::new(self.letters, self.size, airport);
        fresh.is_outside = self.is_outside;
        fresh.span = self.span;
        fresh.learnt = self.learnt;
        *self = fresh;
    }

    /// How many times faster than the clock the shift goes. 0 is a pause.
    pub fn pace(&self) -> u32 {
        if self.is_paused { 0 } else { self.pace }
    }

    /// The window's size, also while a menu is open or no shift runs.
    pub fn resize(&mut self, size: (u32, u32)) {
        self.size = size;
        self.radar.forget_spots();
    }

    /// What will go wrong soon, as of the last sweep of the antenna.
    pub fn looming(&self) -> &[Looming] {
        &self.radar.looming
    }

    pub fn choose(&mut self, id: Id) {
        self.chosen = Some(id);
    }

    /// Where an aircraft is in the last picture.
    pub fn pixel_of(&self, id: Id) -> Option<[f64; 2]> {
        self.targets.iter().find(|target| target.0 == id).map(|target| target.1)
    }

    fn view(&self) -> View {
        let height = self.size.1.max(1) as f64;
        let metres = self.span * MILE / height;
        // The airport is in the middle of what the panel leaves free.
        let half = 0.5 * panel::WIDTH * scale_of(self.size);
        View::new([half * metres, 0.0], metres, self.size)
    }

    fn panel_left(&self) -> f64 {
        self.size.0 as f64 - (panel::WIDTH * scale_of(self.size)).round()
    }

    /// The aircraft below a pixel: the nearest one in reach, or else the one whose label is there.
    fn aircraft_at(&self, pixel: [f64; 2]) -> Option<Id> {
        if pixel[0] >= self.panel_left() {
            return None;
        }
        let mut found = None;
        let mut least = REACH * scale_of(self.size);
        for &(id, [x, y], _) in &self.targets {
            let distance = (x - pixel[0]).hypot(y - pixel[1]);
            if distance <= least {
                least = distance;
                found = Some(id);
            }
        }
        // Those that are drawn last lie on top.
        found.or_else(|| self.targets.iter().rev().find(|(_, _, label)| has(label, pixel)).map(|&(id, _, _)| id))
    }

    /// Takes in one event while no menu is open.
    pub fn handle(&mut self, event: &Event, shift: &Shift, wishes: &mut Vec<Wish>) {
        match *event {
            Event::MouseMove { at, .. } => {
                self.pointer = [at[0] as f64, at[1] as f64];
                self.turn_view();
                let far = DRAG * scale_of(self.size);
                if let Some(drag) = &mut self.drag {
                    let moved = (self.pointer[0] - drag.from[0]).hypot(self.pointer[1] - drag.from[1]);
                    drag.is_drawn = drag.is_drawn || moved >= far;
                }
            }
            Event::MouseButton { button: LEFT, down: true, at } => {
                self.pointer = [at[0] as f64, at[1] as f64];
                self.press(shift, wishes);
            }
            Event::MouseButton { button: LEFT, down: false, at } => {
                self.pointer = [at[0] as f64, at[1] as f64];
                if let Some(degrees) = self.drawn_heading() {
                    if let Some(id) = self.drag.map(|drag| drag.id) {
                        self.flush(wishes);
                        self.learnt.heading = true;
                        wishes.push(Wish::Say(id, order_of(Dial::Heading, degrees)));
                    }
                }
                self.drag = None;
                self.turning = None;
            }
            Event::MouseButton { button: RIGHT, down: true, .. } => {
                self.drag = None;
                self.dialled = None;
            }
            Event::MouseWheel { y, .. } => self.wheel(y as f64, shift, wishes),
            Event::Typed(letter) => self.type_letter(letter),
            Event::Key { scancode, down: true } if self.line.is_some() => self.typing_key(scancode, shift, wishes),
            Event::Key { scancode, down: true } => self.key(scancode, shift, wishes),
            Event::Focus(false) | Event::Minimised(true) => {
                self.drag = None;
                self.turning = None;
            }
            Event::Resized { width, height } => self.resize((width, height)),
            _ => {}
        }
    }

    fn press(&mut self, shift: &Shift, wishes: &mut Vec<Wish>) {
        if self.pointer[0] >= self.panel_left() {
            let found = self.buttons.iter().find(|(place, _)| has(place, self.pointer)).map(|&(_, press)| press);
            match found {
                Some(Press::Choose(id)) => self.chosen = Some(id),
                Some(Press::Turn(id, dial, steps)) => self.turn(id, dial, steps, shift, wishes),
                Some(Press::Say(id, order)) => self.give(id, order, shift, wishes),
                Some(Press::Pause) => self.is_paused = !self.is_paused,
                Some(Press::Pace(pace)) => {
                    self.pace = pace;
                    self.is_paused = false;
                }
                None => {}
            }
            return;
        }
        self.chosen = self.aircraft_at(self.pointer);
        if self.is_outside {
            self.turning = Some(self.pointer);
            return;
        }
        self.drag = self.chosen.map(|id| Drag { id, from: self.pointer, is_drawn: false });
    }

    fn key(&mut self, scancode: u32, shift: &Shift, wishes: &mut Vec<Wish>) {
        match scancode {
            KEY_ESCAPE if self.drag.is_some_and(|drag| drag.is_drawn) => self.drag = None,
            KEY_ESCAPE => {
                self.drag = None;
                wishes.push(Wish::Menu);
            }
            KEY_SPACE => self.is_paused = !self.is_paused,
            KEY_V => self.look_outside(!self.is_outside),
            KEY_F if self.is_outside => self.follow(shift),
            KEY_M => wishes.push(Wish::Sound),
            KEY_ENTER | KEY_OTHER_ENTER => {
                self.drag = None;
                self.line = Some(typing::Line::default());
            }
            KEY_1..=KEY_4 => {
                self.pace = 1 << (scancode - KEY_1);
                self.is_paused = false;
            }
            KEY_N => self.choose_next(shift),
            _ => {
                let order = match scancode {
                    KEY_I => Order::Approach,
                    KEY_L => Order::Land,
                    KEY_A => Order::GoAround,
                    KEY_U => Order::LineUp,
                    KEY_T => Order::TakeOff,
                    KEY_G => Order::Taxi,
                    KEY_H => Order::Hold,
                    _ => return,
                };
                if let Some(id) = self.chosen {
                    self.give(id, order, shift, wishes);
                }
            }
        }
    }

    /// Over an aircraft the wheel turns its height, and elsewhere it zooms.
    fn wheel(&mut self, y: f64, shift: &Shift, wishes: &mut Vec<Wish>) {
        let notches = clamp_finite(y, -10.0, 10.0);
        if notches == 0.0 || self.pointer[0] >= self.panel_left() {
            return;
        }
        if self.is_outside {
            self.tower.look.zoom(notches);
            return;
        }
        if let Some(id) = self.aircraft_at(self.pointer) {
            self.chosen = Some(id);
            // A touchpad sends parts of a notch.
            let steps = if notches.abs() < 1.0 { math::sign(notches) } else { notches.round() };
            self.turn(id, Dial::Height, steps as i32, shift, wishes);
            return;
        }
        let mut factor = 1.0;
        for _ in 0..notches.abs().ceil() as u32 {
            factor *= ZOOM;
        }
        self.span = clamp(if notches > 0.0 { self.span / factor } else { self.span * factor }, LEAST_SPAN, MOST_SPAN);
        self.radar.forget_spots();
    }

    /// Turns a number by some steps. Another number that still waited is spoken at once.
    fn turn(&mut self, id: Id, dial: Dial, steps: i32, shift: &Shift, wishes: &mut Vec<Wish>) {
        let Some(craft) = shift.find(id) else { return };
        let before = match self.dialled {
            Some(dialled) if dialled.id == id && dialled.dial == dial => dialled.value,
            _ => {
                self.flush(wishes);
                value_of(&craft.told(), dial)
            }
        };
        self.dialled = Some(Dialled { id, dial, value: turned(before, dial, steps), wait: REST });
    }

    /// The player has done this once, so no hint is needed for it.
    fn learn(&mut self, order: Order) {
        match order {
            Order::Heading { .. } => self.learnt.heading = true,
            Order::Altitude { .. } => self.learnt.height = true,
            Order::Approach => self.learnt.approach = true,
            Order::TakeOff => self.learnt.take_off = true,
            Order::Land => self.learnt.landing = true,
            Order::Taxi => self.learnt.taxi = true,
            Order::Speed { .. } | Order::GoAround | Order::LineUp | Order::Hold => {}
        }
    }

    /// Speaks what is dialled.
    fn flush(&mut self, wishes: &mut Vec<Wish>) {
        if let Some(Dialled { id, dial, value, .. }) = self.dialled.take() {
            self.learnt.height = self.learnt.height || dial == Dial::Height;
            wishes.push(Wish::Say(id, order_of(dial, value)));
        }
    }

    /// The heading from the dragged aircraft to the pointer, from 5 to 360.
    fn drawn_heading(&self) -> Option<u32> {
        let drag = self.drag.filter(|drag| drag.is_drawn)?;
        let [x, y] = self.radar.place_of(drag.id)?;
        let to = self.view().place(self.pointer);
        let degrees = flight::heading_of(to[0] - x, to[1] - y) / pilot::DEGREE;
        let steps = (degrees / HEADING_STEP as f64).round() as u32 * HEADING_STEP;
        Some(if steps == 0 { 360 } else { steps.min(360) })
    }

    /// Once per picture, also in a pause. `seconds` are those of the clock.
    pub fn pass(&mut self, seconds: f64, shift: &Shift, wishes: &mut Vec<Wish>) {
        self.radar.sweep(shift);
        self.tower.pass(seconds, self.share);
        self.chosen = self.chosen.filter(|&id| shift.find(id).is_some());
        self.drag = self.drag.filter(|drag| shift.find(drag.id).is_some());
        self.dialled = self.dialled.filter(|dialled| shift.find(dialled.id).is_some());
        if let Some(dialled) = &mut self.dialled {
            dialled.wait -= clamp_finite(seconds, 0.0, 1.0);
            if dialled.wait <= 0.0 {
                self.flush(wishes);
            }
        }
    }
}

/// Pixels for each unit of the design, as `View::scale` has it.
fn scale_of(size: (u32, u32)) -> f64 {
    View::new([0.0, 0.0], 1.0, size).scale()
}

fn has(place: &Area, [x, y]: [f64; 2]) -> bool {
    x >= place.x && x < place.x + place.w && y >= place.y && y < place.y + place.h
}

fn value_of(told: &Told, dial: Dial) -> u32 {
    match dial {
        Dial::Heading => told.degrees,
        Dial::Height => told.feet,
        Dial::Speed => told.knots,
    }
}

fn order_of(dial: Dial, value: u32) -> Order {
    match dial {
        Dial::Heading => Order::Heading { degrees: value, turn: flight::Turn::Shortest },
        Dial::Height => Order::Altitude { feet: value },
        Dial::Speed => Order::Speed { knots: value },
    }
}

/// To the next whole step first, if the value lies between two.
fn turned(value: u32, dial: Dial, steps: i32) -> u32 {
    let (step, least, most) = match dial {
        Dial::Heading => (HEADING_STEP, 0, 360),
        Dial::Height => (FEET_STEP, LEAST_FEET, MOST_FEET),
        Dial::Speed => (KNOTS_STEP, LEAST_KNOTS, MOST_KNOTS),
    };
    let (value, step) = (value.min(1_000_000) as i64, step as i64);
    let steps = steps.clamp(-100, 100) as i64;
    let whole = if steps < 0 { (value + step - 1) / step } else { value / step };
    let result = (whole + steps) * step;
    if dial == Dial::Heading {
        let round = result.rem_euclid(360);
        return if round == 0 { 360 } else { round as u32 };
    }
    result.clamp(least as i64, most as i64) as u32
}
