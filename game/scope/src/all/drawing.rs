//! Lines, circles and words on the radar.

use super::view::View;
use canvas::{area, Align, Canvas, Colour, Sheet};
use std::f64::consts::TAU;
use tb_types::{Quad, Stroke, Texture};

/// How far the middle of a chord may be from its circle, in pixels.
const FLATNESS: f64 = 0.1;
/// Of a circle. With so many, one 100,000 pixels in radius is still round.
const MOST_CHORDS: f64 = 4096.0;

/// How a line looks. Lengths are in units of the design, as `View::scale` has them.
///
/// The pieces of a bent line lie over each other where they meet, which shows if the colour is see-through.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pen {
    pub width: f64,
    pub colour: Colour,
    /// The length of a dash and of the gap after it. `None` is a whole line.
    pub dash: Option<(f64, f64)>,
}

impl Pen {
    pub const fn new(width: f64, colour: Colour) -> Pen {
        Pen { width, colour, dash: None }
    }

    pub const fn dashed(self, dash: f64, gap: f64) -> Pen {
        Pen { dash: Some((dash, gap)), ..self }
    }
}

/// One picture of the radar, which grows.
pub struct Scope<'a> {
    pub(super) view: View,
    strokes: Vec<Stroke>,
    pub(super) canvas: Canvas<'a>,
    /// The middles of the notes in pixels, which labels leave free if they can.
    pub(super) notes: Vec<[f64; 2]>,
}

impl<'a> Scope<'a> {
    /// `letters` is the texture that was made of `canvas::letters`.
    pub fn new(view: View, sheet: &'a Sheet, letters: Texture) -> Scope<'a> {
        let [width, height] = view.size();
        Scope { view, strokes: Vec::with_capacity(2048), canvas: Canvas::new(sheet, letters, width, height), notes: Vec::new() }
    }

    /// What there is to draw: the strokes, and the quads that lie over them.
    pub fn into_parts(self) -> (Vec<Stroke>, Vec<Quad>) {
        (self.strokes, self.canvas.into_quads())
    }

    /// For what lies over the radar, such as a panel beside it. It comes over all strokes.
    pub fn canvas(&mut self) -> &mut Canvas<'a> {
        &mut self.canvas
    }

    pub fn stroke_count(&self) -> usize {
        self.strokes.len()
    }

    pub fn view(&self) -> &View {
        &self.view
    }

    /// A line between two places.
    pub fn line(&mut self, from: [f64; 2], to: [f64; 2], pen: Pen) {
        self.path(&[self.view.pixel(from), self.view.pixel(to)], pen);
    }

    /// A line through all of these places. To close it, end with the first one.
    pub fn polyline(&mut self, places: &[[f64; 2]], pen: Pen) {
        let mut pixels = Vec::with_capacity(places.len());
        for &place in places {
            pixels.push(self.view.pixel(place));
        }
        self.path(&pixels, pen);
    }

    /// `radius` is in m.
    pub fn circle(&mut self, middle: [f64; 2], radius: f64, pen: Pen) {
        self.arc(middle, radius, 0.0, TAU, pen);
    }

    /// Part of a circle: `turn` rad of it to the left, or to the right if it is negative, from the direction `from`. As
    /// everywhere, that is an angle from the x axis to the left, and no heading.
    pub fn arc(&mut self, middle: [f64; 2], radius: f64, from: f64, turn: f64, pen: Pen) {
        self.arc_of(self.view.pixel(middle), radius / self.view.metres_per_pixel(), from, turn, pen);
    }

    /// The same in pixels.
    pub(super) fn arc_of(&mut self, middle: [f64; 2], radius: f64, from: f64, turn: f64, pen: Pen) {
        if !(radius > 0.0 && radius.is_finite() && from.is_finite() && turn.is_finite()) {
            return;
        }
        let turn = turn.clamp(-TAU, TAU);
        let chord = (8.0 * FLATNESS / radius).sqrt().min(0.5);
        let count = (turn.abs() / chord).ceil().clamp(1.0, MOST_CHORDS) as usize;
        let mut pixels = Vec::with_capacity(count + 1);
        for i in 0..count + 1 {
            let angle = from + turn * (i as f64 / count as f64);
            pixels.push([middle[0] + radius * angle.cos(), middle[1] - radius * angle.sin()]);
        }
        self.path(&pixels, pen);
    }

    /// Words at a place, moved to the right and down by `offset` in units of the design.
    pub fn note(&mut self, place: [f64; 2], offset: [f64; 2], align: Align, capital: f64, text: &str, colour: Colour) {
        let ([x, y], scale) = (self.view.pixel(place), self.view.scale());
        let (x, y, capital) = (x + scale * offset[0], y + scale * offset[1], scale * capital);
        self.words([x, y], align, capital, text, colour);
        let half = 0.5 * self.canvas.measure(text, capital);
        let middle = match align {
            Align::Left => x + half,
            Align::Centre => x,
            Align::Right => x - half,
        };
        self.notes.push([middle, y - 0.5 * capital]);
    }

    /// Words with the left, middle or right end of their baseline at a pixel. They move by whole pixels, so that they stay
    /// sharp.
    pub(super) fn words(&mut self, at: [f64; 2], align: Align, capital: f64, text: &str, colour: Colour) {
        if self.view.sees(at, 4000.0) && capital >= 1.0 && capital < 1000.0 {
            self.canvas.text(at[0].round(), at[1].round(), align, capital, text, colour);
        }
    }

    /// Clears a rectangle for words, so that no line runs through them.
    pub(super) fn plate(&mut self, x: f64, y: f64, w: f64, h: f64, colour: Colour) {
        if self.view.sees([x, y], 4000.0) {
            self.canvas.fill(area(x.round(), y.round(), w.round(), h.round()), colour);
        }
    }

    /// A line through pixels.
    pub(super) fn path(&mut self, pixels: &[[f64; 2]], pen: Pen) {
        // How long the line is up to here, so that dashes go on round a corner.
        let mut along = 0.0;
        for i in 1..pixels.len() {
            let (from, to) = (pixels[i - 1], pixels[i]);
            match pen.dash {
                None => self.stroke(from, to, pen.width * self.view.scale(), pen.colour),
                Some(dash) => {
                    self.dashes(from, to, along, dash, pen);
                    let length = (to[0] - from[0]).hypot(to[1] - from[1]);
                    along += if length.is_finite() { length } else { 0.0 };
                }
            }
        }
    }

    /// One straight piece of a dashed line that begins `along` pixels after the line's own beginning.
    fn dashes(&mut self, from: [f64; 2], to: [f64; 2], along: f64, dash: (f64, f64), pen: Pen) {
        let (scale, length) = (self.view.scale(), (to[0] - from[0]).hypot(to[1] - from[1]));
        let width = pen.width * scale;
        let (on, off) = ((scale * dash.0).max(1.0), (scale * dash.1).max(1.0));
        let Some((begin, end)) = self.view.seen_part(from, to, on + width) else {
            return;
        };
        if !(length > 0.0 && length.is_finite() && on.is_finite() && off.is_finite()) {
            return;
        }
        let at = |along: f64| [from[0] + (to[0] - from[0]) * (along / length), from[1] + (to[1] - from[1]) * (along / length)];
        // The round ends are part of the dash.
        let short = (0.5 * width).min(0.5 * on);
        let first = ((along + begin * length) / (on + off)).floor();
        // Only what is near the window, so that is no more than a few thousand.
        let count = ((end - begin) * length / (on + off)).ceil().clamp(0.0, 40_000.0) as usize + 1;
        for i in 0..count {
            let dash = (first + i as f64) * (on + off) - along;
            let (low, high) = (dash + short, dash + on - short);
            // A piece of a dash that ends right here begins the next straight piece too.
            if high >= 0.0 && low < length {
                self.stroke(at(low.max(0.0)), at(high.min(length)), width, pen.colour);
            }
        }
    }

    /// Every stroke comes through here, in pixels. The backend refuses a whole picture for one number that isn't finite.
    pub(super) fn stroke(&mut self, from: [f64; 2], to: [f64; 2], width: f64, colour: Colour) {
        if !(width > 1e-3 && width < 1e4 && colour.iter().all(|part| part.is_finite())) {
            return;
        }
        let margin = 0.5 * width + 2.0;
        if let Some((begin, end)) = self.view.seen_part(from, to, margin) {
            let size = self.view.size();
            // The bounds are for lines so long that a share of them isn't exact.
            let part = |axis: usize, share: f64| {
                (from[axis] + (to[axis] - from[axis]) * share).max(-margin).min(size[axis] + margin) as f32
            };
            let at = |share: f64| [part(0, share), part(1, share)];
            self.strokes.push(Stroke::new(at(begin), at(end), width as f32, colour));
        }
    }
}
