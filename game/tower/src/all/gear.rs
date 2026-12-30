//! The wheels of an aircraft and what they hang on.

use super::aircraft::Size;
use super::form::{rod, wheel, Tube};
use super::mesh::Builder;
use math::{vec3, Vec3};
use std::f64::consts::PI;
use tb_types::{Finish, Material};

const TYRE: Finish = Finish::new(Material::Rubber, [0.03, 0.03, 0.03]);
const HUB: Finish = Finish::new(Material::Steel, [0.55, 0.55, 0.56]);
const STRUT: Finish = Finish::new(Material::Steel, [0.55, 0.55, 0.56]);
const SHINY: Finish = Finish::new(Material::Steel, [0.80, 0.80, 0.81]);
const DOOR: Finish = Finish::new(Material::Paint, [0.62, 0.63, 0.65]);
const LAMP: Finish = Finish::new(Material::Glow, [0.95, 0.93, 0.85]);

/// `hull` gets what stays when the wheels are in.
pub(super) fn wheels(to: &mut Builder, hull: &mut Builder, size: &Size, nose: f64) {
    let Size { length, radius, height, .. } = *size;
    let r = 0.16 * radius + 0.22;
    let track = if size.is_propeller { 1.9 } else { 1.05 * radius + 0.6 };
    let axles = ((length / 22.0) as usize).max(1);
    let thick = 0.055 * radius + 0.03;
    for side in [1.0, -1.0] {
        let y = side * track;
        let mut ends: [f64; 2] = [0.0, 0.0];
        for i in 0..axles {
            let x = 2.25 * r * (i as f64 - 0.5 * (axles as f64 - 1.0));
            ends = [ends[0].min(x), ends[1].max(x)];
            wheel(to, vec3(x, y - 0.55 * r, r), r, 0.62 * r, TYRE, HUB);
            wheel(to, vec3(x, y + 0.55 * r, r), r, 0.62 * r, TYRE, HUB);
            rod(to, vec3(x, y - 0.5 * r, r), vec3(x, y + 0.5 * r, r), 0.35 * thick + 0.03, STRUT);
        }
        if axles > 1 {
            rod(to, vec3(ends[0], y, r), vec3(ends[1], y, r), 0.8 * thick, STRUT);
        }
        // The leg goes up into the wing, or into the hull's side.
        let top = if size.is_propeller { vec3(-0.1, side * 1.25, height - 0.6 * radius) } else { vec3(-0.12 * radius, side * (track - 0.10 * radius), height - 0.35 * radius) };
        let foot = vec3(0.0, y, r);
        let knee = foot.blend(top, 0.42);
        rod(to, foot, knee, 0.65 * thick, SHINY);
        rod(to, knee, top, thick, STRUT);
        if size.is_propeller {
            // They fold into a bulge at the hull's side.
            let stations = [(-2.6, 0.03), (-1.7, 0.42), (0.0, 0.62), (1.4, 0.45), (2.2, 0.03)].map(|(x, wide)| (x, height - 0.72 * radius, wide));
            Tube::smooth(side * 1.0, &stations, 4).build(hull, [0.0, 2.0 * PI], 16, DOOR);
        } else {
            // Braces to the hull and to the back, and the scissors at the lower half.
            rod(to, knee, vec3(0.0, side * 0.45 * radius, height - 0.75 * radius), 0.55 * thick, STRUT);
            rod(to, knee, vec3(-0.55 * radius, side * (track - 0.05 * radius), height - 0.45 * radius), 0.45 * thick, STRUT);
            scissors(to, foot, knee, 0.30 * radius, thick);
            let out = side * (track + 1.3 * thick + 0.05);
            to.block(vec3(-0.42 * radius, out - 0.025, height - 1.15 * radius), vec3(0.30 * radius, out + 0.025, height - 0.50 * radius), DOOR);
        }
    }

    // Below the nose.
    let (x, small) = (nose - 0.12 * length, 0.82 * r);
    for side in [1.0, -1.0] {
        wheel(to, vec3(x, side * 0.50 * small, small), small, 0.55 * small, TYRE, HUB);
    }
    rod(to, vec3(x, -0.4 * small, small), vec3(x, 0.4 * small, small), 0.05, STRUT);
    let (foot, top) = (vec3(x, 0.0, small), vec3(x + 0.05 * radius, 0.0, height - 0.70 * radius));
    let knee = foot.blend(top, 0.45);
    rod(to, foot, knee, 0.50 * thick, SHINY);
    rod(to, knee, top, 0.8 * thick, STRUT);
    rod(to, knee, vec3(x + 0.55 * radius, 0.0, height - 0.80 * radius), 0.45 * thick, STRUT);
    scissors(to, foot, knee, 0.22 * radius, thick);
    let below = height - radius;
    for side in [1.0, -1.0] {
        let y = side * 0.30 * radius.min(2.2);
        to.block(vec3(x - 0.25 * radius, y - 0.02, below - 0.28 * radius), vec3(x + 0.55 * radius, y + 0.02, below + 0.12 * radius), DOOR);
        // The taxi lights.
        let lamp = knee + vec3(0.8 * thick, side * 0.16, 0.10);
        to.block(lamp - vec3(0.05, 0.08, 0.08), lamp + vec3(0.05, 0.08, 0.08), LAMP);
    }
}

/// Two links that keep the lower part of a leg from turning.
fn scissors(to: &mut Builder, foot: Vec3, knee: Vec3, out: f64, thick: f64) {
    let middle = foot.blend(knee, 0.55) + vec3(out, 0.0, 0.0);
    rod(to, foot.blend(knee, 0.15), middle, 0.30 * thick, STRUT);
    rod(to, middle, knee, 0.30 * thick, STRUT);
}
