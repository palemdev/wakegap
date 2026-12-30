//! Which way one looks out of the tower, and how large things are in the binoculars.

use math::{clamp, clamp_finite, toward, vec3, wrap_half, wrap_turn, Mat4, Vec3, UP};
use std::f64::consts::{FRAC_PI_2, PI};

/// The angle from the picture's bottom to its top: at first, and at least and at most.
const FIELD: f64 = 0.80;
const LEAST_FIELD: f64 = 0.020;
const MOST_FIELD: f64 = 1.15;
const ZOOM: f64 = 1.18;
/// One can't look straight up or down.
const MOST_DOWN: f64 = 1.2;
const MOST_UP: f64 = 1.3;
/// Nothing nearer is drawn, in m.
const NEAR: f64 = 1.0;
/// How fast the binoculars follow and turn to something, in 1/s and rad/s.
const FOLLOWING: f64 = 6.0;
const LEAST_TURN: f64 = 0.02;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// Clockwise from north, and up from level.
    pub heading: f64,
    pub up: f64,
    pub field: f64,
}

impl Look {
    pub fn towards(from: Vec3, to: Vec3) -> Look {
        let (heading, up) = angles(to - from);
        Look { heading, up, field: FIELD }
    }

    /// Follows the pointer: what was below it stays there. Pixels, of a picture so many of them high.
    pub fn drag(&mut self, x: f64, y: f64, height: f64) {
        let angle = 2.0 * (0.5 * self.field).tan() / height.max(1.0);
        let across = clamp_finite(x, -1e4, 1e4) * angle / self.up.cos().max(0.2);
        self.heading = wrap_turn(self.heading - across);
        self.up = clamp(self.up + clamp_finite(y, -1e4, 1e4) * angle, -MOST_DOWN, MOST_UP);
    }

    /// `notches` of a wheel, positive for nearer.
    pub fn zoom(&mut self, notches: f64) {
        let mut factor = 1.0;
        for _ in 0..clamp_finite(notches, -10.0, 10.0).abs().ceil() as u32 {
            factor *= ZOOM;
        }
        self.field = clamp(if notches > 0.0 { self.field / factor } else { self.field * factor }, LEAST_FIELD, MOST_FIELD);
    }

    /// Turns to something, faster the further off it is.
    pub fn follow(&mut self, away: Vec3, seconds: f64) {
        if !away.is_finite() {
            return;
        }
        let (heading, up) = angles(away);
        let seconds = clamp_finite(seconds, 0.0, 0.2);
        let share = (FOLLOWING * seconds).min(1.0);
        let step = |left: f64| toward(0.0, left, (left.abs() * share).max(LEAST_TURN * seconds));
        self.heading = wrap_turn(self.heading + step(wrap_half(heading - self.heading)));
        self.up = clamp(self.up + step(up - self.up), -MOST_DOWN, MOST_UP);
    }
}

fn angles(away: Vec3) -> (f64, f64) {
    (wrap_turn(away.x.atan2(away.y)), away.z.atan2(away.x.hypot(away.y)))
}

/// A look onto a picture of some size, whose middle needn't be the picture's.
#[derive(Clone, Copy, Debug)]
pub struct Lens {
    pub forward: Vec3,
    right: Vec3,
    up: Vec3,
    /// Pixels for a slope of 1.
    focal: f64,
    middle: [f64; 2],
    size: [f64; 2],
}

impl Lens {
    /// The part to the left of `width` pixels is what one looks at.
    pub fn new(look: &Look, size: (u32, u32), width: f64) -> Lens {
        let size = [size.0.max(1) as f64, size.1.max(1) as f64];
        // Turned from x to the left, as angles in a plane go.
        let angle = FRAC_PI_2 - look.heading;
        let level = vec3(angle.cos(), angle.sin(), 0.0);
        let forward = level * look.up.cos() + UP * look.up.sin();
        let right = vec3(angle.sin(), -angle.cos(), 0.0);
        let focal = 0.5 * size[1] / (0.5 * clamp(look.field, LEAST_FIELD, 0.9 * PI)).tan();
        Lens { forward, right, up: right.cross(forward), focal, middle: [0.5 * width, 0.5 * size[1]], size }
    }

    /// The angle that a pixel covers.
    pub fn slope(&self) -> f64 {
        1.0 / self.focal
    }

    /// The pixel of something so far away, and how many pixels a metre is there. `None` if it is behind.
    pub fn pixel(&self, away: Vec3) -> Option<([f64; 2], f64)> {
        let deep = away.dot(self.forward);
        if deep < NEAR || !away.is_finite() {
            return None;
        }
        let scale = self.focal / deep;
        Some(([self.middle[0] + scale * away.dot(self.right), self.middle[1] - scale * away.dot(self.up)], scale))
    }

    /// From the world's axes with the eye at the origin to Vulkan's, as `tb_types::Camera` has it.
    pub fn matrix(&self) -> [f32; 16] {
        let across = 2.0 / self.size[0];
        let x = self.right * (across * self.focal) + self.forward * (across * self.middle[0] - 1.0);
        let y = self.up * (-2.0 * self.focal / self.size[1]);
        let z = self.forward;
        let columns = [[x.x, y.x, 0.0, z.x], [x.y, y.y, 0.0, z.y], [x.z, y.z, 0.0, z.z], [0.0, 0.0, NEAR, 0.0]];
        Mat4 { columns }.to_f32()
    }
}
