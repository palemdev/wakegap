//! An aircraft on the radar: a square with its trail, where it will be in a minute, and its label.

use super::colours::{CHOSEN, DEPARTURE, GROUND, PLAIN, WARNING};
use super::drawing::Scope;
use super::labels::Spot;
use canvas::{area, faded, Align, Area, Colour};

/// Heights of a capital in the first line and in the second, and from one baseline to the next.
const NAME: f64 = 11.0;
const INFO: f64 = 10.0;
const LINE: f64 = 16.0;
/// Around the words, to the edge of the label.
const PAD: f64 = 3.0;
/// Half the side of the square, to the middle of its lines.
const HALF: f64 = 4.0;
const THIN: f64 = 1.2;
const EDGE: f64 = 1.6;
const DOT: f64 = 3.4;
const SECONDS_AHEAD: f64 = 60.0;
/// A trail has no more dots than this.
const MOST_DOTS: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Look {
    Plain,
    Departure,
    /// The one that the player deals with.
    Chosen,
    /// Too close to another one.
    Warning,
}

impl Look {
    pub fn colour(self) -> Colour {
        match self {
            Look::Plain => PLAIN,
            Look::Departure => DEPARTURE,
            Look::Chosen => CHOSEN,
            Look::Warning => WARNING,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Target<'a> {
    pub place: [f64; 2],
    /// Over the ground, in m/s.
    pub velocity: [f64; 2],
    /// Where it was, from the newest place to the oldest.
    pub trail: &'a [[f64; 2]],
    pub look: Look,
    /// The two lines of its label. In the second one, '↑' and '↓' become arrows.
    pub name: &'a str,
    pub info: &'a str,
}

impl Target<'_> {
    pub(super) fn ahead(&self) -> [f64; 2] {
        [self.place[0] + SECONDS_AHEAD * self.velocity[0], self.place[1] + SECONDS_AHEAD * self.velocity[1]]
    }

    pub(super) fn dots(&self) -> &[[f64; 2]] {
        &self.trail[..self.trail.len().min(MOST_DOTS)]
    }
}

/// A label's place, in pixels.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Plate {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

impl Plate {
    /// Its point that is nearest to this one.
    pub fn nearest(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        [x.max(self.x).min(self.x + self.w), y.max(self.y).min(self.y + self.h)]
    }

    /// The area that both cover if this one is larger by `margin` on each side.
    pub fn shared(&self, other: &Plate, margin: f64) -> f64 {
        let w = (self.x + self.w + margin).min(other.x + other.w) - (self.x - margin).max(other.x);
        let h = (self.y + self.h + margin).min(other.y + other.h) - (self.y - margin).max(other.y);
        if w > 0.0 && h > 0.0 { w * h } else { 0.0 }
    }

    pub fn has(&self, [x, y]: [f64; 2], margin: f64) -> bool {
        x > self.x - margin && x < self.x + self.w + margin && y > self.y - margin && y < self.y + self.h + margin
    }
}

impl Scope<'_> {
    /// All of these, each with its label at the spot of the same number, or at the first one if there is none. Lines and
    /// squares lie below all labels, and later targets over earlier ones, so the chosen one comes last.
    pub fn targets(&mut self, targets: &[Target<'_>], spots: &[Spot]) {
        let mut plates = Vec::with_capacity(targets.len());
        for (i, target) in targets.iter().enumerate() {
            let size = self.label_size(target);
            plates.push(self.label_plate(target, size, spots.get(i).copied().unwrap_or_default()));
        }
        for (target, plate) in targets.iter().zip(&plates) {
            self.symbol(target, plate);
        }
        for (target, plate) in targets.iter().zip(&plates) {
            self.label(target, plate);
        }
    }

    /// Where the label of a target is at this spot, in pixels, as for the mouse.
    pub fn label_area(&self, target: &Target<'_>, spot: Spot) -> Area {
        let Plate { x, y, w, h } = self.label_plate(target, self.label_size(target), spot);
        area(x, y, w, h)
    }

    /// Of the label with its edge, in pixels.
    pub(super) fn label_size(&self, target: &Target<'_>) -> [f64; 2] {
        let scale = self.view.scale();
        let width = self.canvas.measure(target.name, scale * NAME).max(self.info_width(target.info));
        [(width + 2.0 * scale * PAD).ceil(), (scale * (NAME + LINE + 2.0 * PAD)).ceil()]
    }

    pub(super) fn label_plate(&self, target: &Target<'_>, size: [f64; 2], spot: Spot) -> Plate {
        let [x, y] = self.view.pixel(target.place);
        let ([right, down], [w, h]) = (spot.way(), size);
        let away = self.view.scale() * spot.distance();
        let side = |part: f64| if part > 0.1 { 0.0 } else if part < -0.1 { -1.0 } else { -0.5 };
        Plate { x: (x + away * right + side(right) * w).round(), y: (y + away * down + side(down) * h).round(), w, h }
    }

    fn symbol(&mut self, target: &Target<'_>, plate: &Plate) {
        let (colour, scale) = (target.look.colour(), self.view.scale());
        for (i, &dot) in target.dots().iter().enumerate() {
            let at = self.view.pixel(dot);
            self.stroke(at, at, scale * DOT, faded(colour, 0.62 - 0.07 * i as f32));
        }
        // On the middle of a pixel, so that all squares look the same.
        let [x, y] = self.view.pixel(target.place);
        let (x, y) = (x.floor() + 0.5, y.floor() + 0.5);
        let half = (scale * HALF).round();
        let ahead = self.view.pixel(target.ahead());
        self.from_square([x, y], half, ahead, scale * THIN, faded(colour, 0.75));
        self.from_square([x, y], half, plate.nearest([x, y]), scale * THIN, faded(colour, 0.45));
        self.stroke([x, y], [x, y], 2.0 * half, GROUND);
        let corners = [[x - half, y - half], [x + half, y - half], [x + half, y + half], [x - half, y + half]];
        for i in 0..4 {
            self.stroke(corners[i], corners[(i + 1) % 4], scale * EDGE, colour);
        }
    }

    /// A line from the edge of the square around a pixel, and none if it ends inside.
    fn from_square(&mut self, middle: [f64; 2], half: f64, to: [f64; 2], width: f64, colour: Colour) {
        let (x, y) = (to[0] - middle[0], to[1] - middle[1]);
        let far = x.abs().max(y.abs());
        let begin = half + 0.5 * width;
        if far > begin {
            self.stroke([middle[0] + x * (begin / far), middle[1] + y * (begin / far)], to, width, colour);
        }
    }

    fn label(&mut self, target: &Target<'_>, plate: &Plate) {
        let (colour, scale) = (target.look.colour(), self.view.scale());
        if !self.view.sees(self.view.pixel(target.place), scale * HALF) {
            return;
        }
        self.plate(plate.x, plate.y, plate.w, plate.h, faded(GROUND, 0.85));
        let (x, y) = ((plate.x + scale * PAD).round(), plate.y + scale * (PAD + NAME));
        self.words([x, y], Align::Left, scale * NAME, target.name, colour);
        self.info(target.info, [x, (y + scale * LINE).round()], faded(colour, 0.85));
    }

    fn info_capital(&self) -> f64 {
        (self.view.scale() * INFO).round().max(1.0)
    }

    fn info_width(&self, text: &str) -> f64 {
        let capital = self.info_capital();
        let mut width = 0.0;
        for letter in text.chars() {
            width += if is_arrow(letter) { arrow_width(capital) } else { self.canvas.width_of_letter(letter, capital) };
        }
        width
    }

    /// Writes the second line.
    fn info(&mut self, text: &str, at: [f64; 2], colour: Colour) {
        let capital = self.info_capital();
        let mut x = at[0];
        let mut words = String::new();
        for letter in text.chars() {
            if !is_arrow(letter) {
                words.push(letter);
                continue;
            }
            self.words([x, at[1]], Align::Left, capital, &words, colour);
            x += self.canvas.measure(&words, capital);
            words.clear();
            self.arrow([x, at[1]], capital, letter == '↑', colour);
            x += arrow_width(capital);
        }
        self.words([x, at[1]], Align::Left, capital, &words, colour);
    }

    /// The typeface has no arrows, so this one is made of rows of whole pixels.
    fn arrow(&mut self, at: [f64; 2], capital: f64, is_up: bool, colour: Colour) {
        if !self.view.sees(at, 4000.0) {
            return;
        }
        let (stem, head) = arrow_parts(capital);
        let middle = at[0].round() + bearing(capital) + head - 1.0;
        let rows = capital as u32;
        for row in 0..rows {
            let wide = if (row as f64) < head { row as f64 } else { 0.0 };
            let y = at[1].round() - if is_up { capital - row as f64 } else { row as f64 + 1.0 };
            self.canvas.fill(area(middle - wide, y, stem + 2.0 * wide, 1.0), colour);
        }
    }
}

fn is_arrow(letter: char) -> bool {
    letter == '↑' || letter == '↓'
}

/// The width of an arrow's stem, and how many rows of pixels its head has. Each is a pixel wider on both sides than the one
/// before.
fn arrow_parts(capital: f64) -> (f64, f64) {
    ((0.145 * capital).round().max(1.0), (0.4 * capital).round().max(1.0))
}

fn bearing(capital: f64) -> f64 {
    (0.12 * capital).round().max(1.0)
}

fn arrow_width(capital: f64) -> f64 {
    let (stem, head) = arrow_parts(capital);
    stem + 2.0 * (head - 1.0) + 2.0 * bearing(capital)
}
