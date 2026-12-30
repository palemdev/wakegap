//! The view out of the tower, in place of the radar. The panel beside it stays, so all orders can be given from here too.

use super::{panel, scale_of, Desk};
use canvas::{area, Align, Colour};
use scope::{Scope, CHOSEN, DEPARTURE, PLAIN, WARNING};
use shift::Shift;
use tb_types::{Camera, Draw, Mesh, Stroke};
use tower::Lens;

/// Behind words, which would be hard to read on a bright sky.
const PLATE: Colour = [0.004, 0.006, 0.008, 0.86];
const LAMP: Colour = [1.0, 0.97, 0.86, 1.0];
/// Nobody but the chosen one has a name further away than this, in m: 12 miles.
const FURTHEST: f64 = 22_000.0;
/// A landing light shows from here on.
const LIGHT_FROM: f64 = 700.0;

impl Desk {
    /// Between the tower and the radar.
    pub fn look_outside(&mut self, is_outside: bool) {
        self.is_outside = is_outside;
        self.drag = None;
        self.turning = None;
        self.targets.clear();
        self.learnt.looking = self.learnt.looking || is_outside;
    }

    /// After every step of the shift.
    pub fn watch(&mut self, shift: &Shift) {
        self.tower.watch(shift);
    }

    /// Which part of the next step has passed, from 0 to 1.
    pub fn set_share(&mut self, share: f64) {
        self.share = math::clamp_finite(share, 0.0, 1.0);
    }

    /// The binoculars follow the chosen aircraft, or no longer do.
    pub fn follow(&mut self, shift: &Shift) {
        let is_followed = self.tower.followed.is_some() && self.tower.followed == self.chosen;
        self.tower.followed = self.chosen.filter(|id| !is_followed && shift.find(*id).is_some());
    }

    pub(super) fn turn_view(&mut self) {
        if let Some(from) = self.turning {
            let (x, y) = (self.pointer[0] - from[0], self.pointer[1] - from[1]);
            if x != 0.0 || y != 0.0 {
                self.tower.followed = None;
                self.tower.look.drag(x, y, self.size.1 as f64);
                self.turning = Some(self.pointer);
            }
        }
    }

    fn lens(&self) -> Lens {
        Lens::new(&self.tower.look, self.size, self.panel_left().max(1.0))
    }

    /// The world behind the desk, if one looks out of the tower. `meshes` are those of `tower::shapes`.
    pub fn world(&self, meshes: &[Option<Mesh>]) -> Option<(Camera, Vec<Draw>)> {
        if self.is_outside { Some(self.tower.world(meshes, &self.lens(), self.share)) } else { None }
    }

    /// Lights and names. Gives the lights, which lie below all words.
    pub(super) fn draw_sights(&mut self, shift: &Shift, scope: &mut Scope<'_>) -> Vec<Stroke> {
        let (scale, right) = (scale_of(self.size), self.panel_left());
        let height = self.size.1 as f64;
        let mut lights = Vec::new();
        self.targets.clear();
        for sight in self.tower.sights(&self.lens(), self.share) {
            let [x, y] = sight.pixel;
            let Some(craft) = shift.find(sight.id) else { continue };
            if x < 0.0 || x > right || y < 0.0 || y > height || (sight.away > FURTHEST && self.chosen != Some(sight.id)) {
                continue;
            }
            if sight.has_light && sight.away > LIGHT_FROM {
                let at = [x as f32, y as f32];
                lights.push(Stroke::new(at, at, (scale * 3.4) as f32, LAMP));
            }
            let colour = if shift.is_too_close(sight.id) {
                WARNING
            } else if self.chosen == Some(sight.id) {
                CHOSEN
            } else if craft.gate.is_some() {
                DEPARTURE
            } else {
                PLAIN
            };
            let name = format!("{}{}", craft.call.code, craft.call.number);
            let text = if craft.is_on_ground() { name } else { format!("{name}  {:.1} NM", sight.away / pilot::MILE) };
            let (capital, pad) = (10.0 * scale, 5.0 * scale);
            let above = (sight.radius.min(0.3 * height) * 0.42 + 18.0 * scale).max(18.0 * scale);
            let canvas = scope.canvas();
            let wide = canvas.measure(&text, capital) + 2.0 * pad;
            let plate = area((x - 0.5 * wide).round(), (y - above - capital - pad).round(), wide.round(), (capital + 2.0 * pad).round());
            canvas.fill(plate, PLATE);
            canvas.text((plate.x + pad).round(), (y - above).round(), Align::Left, capital, &text, colour);
            self.targets.push((sight.id, sight.pixel, plate));
        }
        lights
    }

    /// Words at the edge of the picture, on a plate if one looks outside.
    pub(super) fn draw_words(&self, scope: &mut Scope<'_>, [x, y]: [f64; 2], capital: f64, text: &str, colour: Colour) {
        let scale = scale_of(self.size);
        let (x, y, capital) = ((x * scale).round(), y.round(), capital * scale);
        let canvas = scope.canvas();
        if self.is_outside {
            let pad = 6.0 * scale;
            let wide = canvas.measure(text, capital).min(self.size.0 as f64 - panel::WIDTH * scale);
            canvas.fill(area(x - pad, y - capital - pad, wide + 2.0 * pad, capital + 2.0 * pad), PLATE);
        }
        canvas.text(x, y, Align::Left, capital, text, colour);
    }
}
