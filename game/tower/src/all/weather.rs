//! The weather of a shift as one sees it: the light, the haze, and falling rain.

use super::look::Lens;
use day::Day;
use math::{blend, clamp, vec3, Quat, Vec3, UP};
use shift::Shift;
use std::f64::consts::PI;
use tb_types::Stroke;

/// `day` has the south of Trailbrake's tracks, at this angle from x. Here it is where y is negative.
const ITS_SOUTH: f64 = 3.454299890744198;
/// Fog is about so deep, in m. Through it one sees the sky and the sun, or not.
const DEEP: f64 = 260.0;
/// What the lamps of the airport make fog above it look like in the dark.
const LIT_FOG: [f64; 3] = [0.050, 0.041, 0.029];

/// Drops fall within a box around the eye that is so large, in m, and repeats.
const BOX: f64 = 26.0;
const DROPS: usize = 15_000;
/// In m/s, and how long one of them leaves its line, in s.
const FALLING: f64 = 8.5;
const SHOWN: f64 = 0.018;

/// What one sees of a shift's weather.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Weather {
    /// From 0 to 24.
    pub hour: f64,
    /// In m.
    pub visibility: f64,
    /// From 0 to 1.
    pub rain: f64,
    pub wetness: f64,
    pub wind: Vec3,
}

/// A fine afternoon.
pub const FINE: Weather = Weather { hour: shift::AFTERNOON, visibility: shift::CLEAR, rain: 0.0, wetness: 0.0, wind: math::ZERO };

impl Weather {
    pub fn of(shift: &Shift) -> Weather {
        let sky = shift.sky();
        Weather { hour: shift.hour(), visibility: sky.visibility, rain: sky.rain, wetness: shift.wetness(), wind: shift.ground_wind }
    }

    /// For each metre, as `Light::haze_density`: 5% of the light come from as far away as one can see.
    fn haze(&self) -> f64 {
        3.0 / self.visibility.max(1.0)
    }

    /// The light of the sun and the sky.
    pub fn day(&self) -> Day {
        let (dry, wet) = (day::at(self.hour, tb_types::Weather::Dry), day::at(self.hour, tb_types::Weather::Rain));
        // Clouds come before the rain does.
        let covered = clamp(3.0 * self.rain + clamp((20_000.0 - self.visibility) / 40_000.0, 0.0, 0.3), 0.0, 1.0);
        let one = |a: f32, b: f32, share: f64| blend(a as f64, b as f64, share) as f32;
        let mixed = |a: [f32; 3], b: [f32; 3], share: f64| [one(a[0], b[0], share), one(a[1], b[1], share), one(a[2], b[2], share)];
        // How much of what is above gets through the fog.
        let through = (-DEEP * (self.haze() - 3.0 / 8_000.0).max(0.0)).exp();
        let dark = dry.lamps as f64;
        // Clouds let nothing through from the stars.
        let darker = 1.0 - 0.5 * covered * dark;
        let mut horizon = mixed(dry.horizon, wet.horizon, covered).map(|part| part * darker as f32);
        for (part, lit) in horizon.iter_mut().zip(LIT_FOG) {
            *part += (lit * dark * (1.0 - through)) as f32;
        }
        let above = |a: [f32; 3], b: [f32; 3]| mixed(horizon, mixed(a, b, covered).map(|part| part * darker as f32), through);
        let dimmed = |colour: [f32; 3], by: f64| colour.map(|part| part * by as f32);
        let sky = mixed(dry.from_above, wet.from_above, covered);
        Day {
            sun: Quat::about(UP, 1.5 * PI - ITS_SOUTH).rotate(dry.sun),
            sun_colour: dimmed(dry.sun_colour, (1.0 - covered) * through * through),
            horizon,
            middle: above(dry.middle, wet.middle),
            zenith: above(dry.zenith, wet.zenith),
            glow: dimmed(dry.glow, (1.0 - covered) * through),
            from_above: mixed(horizon, sky, 0.5 + 0.5 * through),
            from_below: mixed(dry.from_below, wet.from_below, covered),
            trees: mixed(dry.trees, wet.trees, covered),
            land: mixed(dry.land, wet.land, covered),
            clouds: dimmed(mixed(dry.clouds, wet.clouds, covered), through),
            haze_density: self.haze() as f32,
            veil: covered as f32,
            wetness: self.wetness as f32,
            lamps: dry.lamps,
            stars: dry.stars * ((1.0 - covered) * through * through) as f32,
            shine: dry.shine,
        }
    }

    /// From here on nobody sees an aircraft any more, in m. Its lamps reach further in the dark.
    pub fn reach(&self) -> f64 {
        self.visibility * (1.0 + 0.4 * self.day().lamps as f64)
    }

    /// The drops before the eye, `seconds` after some moment. A thinner stroke than a pixel is fainter.
    pub fn drops(&self, lens: &Lens, seconds: f64) -> Vec<Stroke> {
        let count = (DROPS as f64 * clamp(self.rain, 0.0, 1.0)) as usize;
        if count == 0 {
            return Vec::new();
        }
        let [red, green, blue] = self.day().horizon.map(|part| 1.25 * part + 0.02);
        // Longer lines through longer lenses would be all that one sees.
        let near = clamp(1_100.0 * lens.slope(), 0.25, 1.0);
        let way = vec3(self.wind.x, self.wind.y, -FALLING);
        let mut strokes = Vec::with_capacity(count / 4);
        let mut word = 0x2545_f491_4f6c_dd1du64;
        let mut chance = || {
            word ^= word << 13;
            word ^= word >> 7;
            word ^= word << 17;
            (word >> 40) as f64 / 16_777_216.0
        };
        for _ in 0..count {
            let faster = 0.8 + 0.4 * chance();
            let from = vec3(chance(), chance(), chance()) * BOX + way * (faster * (seconds % 10_000.0));
            let round = |part: f64| part.rem_euclid(BOX) - 0.5 * BOX;
            let place = vec3(round(from.x), round(from.y), round(from.z));
            let far = place.length();
            if far < 2.0 || far > 0.5 * BOX {
                continue;
            }
            let (Some((start, scale)), Some((end, _))) = (lens.pixel(place), lens.pixel(place + way * (faster * SHOWN))) else { continue };
            let wide = (0.0035 * scale * near).min(2.5);
            let alpha = 0.30 * near * (1.0 - far / (0.5 * BOX)).sqrt();
            let point = |[x, y]: [f64; 2]| [x as f32, y as f32];
            strokes.push(Stroke::new(point(start), point(end), wide as f32, [red, green, blue, alpha as f32]));
        }
        strokes
    }
}
