//! The sun, the sky and the shadow maps.

use day::Day;
use math::{vec3, Mat4, Quat, Vec3, UP};
use std::f64::consts::PI;
use tb_types::{Light, Weather};

/// It is always this hour, until there are days and nights.
const HOUR: f64 = 15.0;
/// Of the light, a share of 1 / e gets through so many m of air. `day` has that of a race track on a hazy day.
const CLEAR: f32 = 26_000.0;
/// `day` has the south of Trailbrake's tracks, at this angle from x. Here it is where y is negative.
const ITS_SOUTH: f64 = 3.454299890744198;
/// Half of the side of the three shadow maps in m, and the texels along it, by whose steps they move so that shadows stand still.
const HALVES: [f64; 3] = [55.0, 420.0, 2_300.0];
const TEXELS: f64 = 1024.0;

pub fn day() -> Day {
    let day = day::at(HOUR, Weather::Dry);
    Day { sun: Quat::about(UP, 1.5 * PI - ITS_SOUTH).rotate(day.sun), haze_density: 1.0 / CLEAR, ..day }
}

/// For an eye at a place of the world. Each of `middles` is that of a shadow map, on the ground.
pub fn light(day: &Day, eye: Vec3, middles: [Vec3; 3]) -> Light {
    let sun = day.sun;
    let right = UP.cross(sun).normalized_or(UP);
    let above = sun.cross(right);
    let mut maps = [[0.0; 16]; Light::MAPS];
    for i in 0..HALVES.len() {
        let half = HALVES[i];
        let step = 2.0 * half / TEXELS;
        let snapped = |axis: Vec3| (middles[i].dot(axis) / step).round() * step - eye.dot(axis);
        // Of level ground, all that is in the map, and a little of what stands on it.
        let depth = half / sun.z.max(0.1) + 60.0;
        let (x, y, z) = (right * (1.0 / half), above * (1.0 / half), sun * (0.5 / depth));
        let columns = [
            [x.x, y.x, z.x, 0.0],
            [x.y, y.y, z.y, 0.0],
            [x.z, y.z, z.z, 0.0],
            [-snapped(right) / half, -snapped(above) / half, 0.5 - 0.5 * snapped(sun) / depth, 1.0],
        ];
        maps[i] = Mat4 { columns }.to_f32();
    }
    let part = |x: f64| x.rem_euclid(Light::GRAIN_WORLD) as f32;
    Light {
        sun_direction: [sun.x as f32, sun.y as f32, sun.z as f32],
        haze_density: day.haze_density,
        sun_colour: day.sun_colour,
        tree_line: 0.02,
        horizon: day.horizon,
        middle: day.middle,
        zenith: day.zenith,
        glow: day.glow,
        from_above: day.from_above,
        from_below: day.from_below,
        trees: day.trees,
        eye: [part(eye.x), part(eye.y), part(eye.z)],
        maps,
        land: day.land,
        clouds: day.clouds,
        wetness: day.wetness,
        veil: day.veil,
        shine: day.shine,
        stars: day.stars,
        ..Light::NONE
    }
}

/// Level and above the ground's height, at most so far from a middle: where a map is of any use.
pub fn on_ground(from: Vec3, forward: Vec3, ground: f64, furthest: f64) -> Vec3 {
    let down = (from.z - ground).max(1.0);
    let level = vec3(forward.x, forward.y, 0.0);
    let far = if forward.z < -1e-3 { down * level.length() / -forward.z } else { furthest };
    let place = from + level.normalized_or(vec3(1.0, 0.0, 0.0)) * far.min(furthest);
    vec3(place.x, place.y, ground)
}
