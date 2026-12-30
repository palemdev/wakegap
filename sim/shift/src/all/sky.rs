//! The time of day, how far one can see, and the rain.

use math::{blend, clamp, toward};

/// One can see so far in m when nothing is written about it.
pub const CLEAR: f64 = 78_000.0;
/// The hour at which a shift begins, if its file doesn't say.
pub const AFTERNOON: f64 = 15.0;
/// The rules for low visibility begin below the first of these, in m, and end above the second.
const LOW: [f64; 2] = [1_000.0, 1_300.0];
/// How fast the ground gets wet and dries, for each second.
const SOAKING: f64 = 1.0 / 150.0;
const DRYING: f64 = 1.0 / 1_500.0;
/// Such rain, from 0 to 1, keeps the whole runway wet.
const SOAKS: f64 = 0.4;
/// So much of their braking aircraft lose on a wet runway.
const SLIPPERY: f64 = 0.35;

/// The weather at one time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sky {
    /// Since the start of the shift, in seconds.
    pub second: f64,
    /// How far one can see, in m.
    pub visibility: f64,
    /// From 0 to 1, which is a downpour.
    pub rain: f64,
}

pub const FINE: Sky = Sky { second: 0.0, visibility: CLEAR, rain: 0.0 };

/// Between the rows of a list in the order of their times. Before the first and after the last one these two stay.
pub fn sky_at(skies: &[Sky], second: f64) -> Sky {
    let mut before: Option<Sky> = None;
    for &sky in skies {
        if sky.second > second {
            let Some(old) = before else { return Sky { second, ..sky } };
            let share = (second - old.second) / (sky.second - old.second);
            // What is in the air changes evenly, and one sees the less far the more there is of it.
            let thick = blend(1.0 / old.visibility, 1.0 / sky.visibility, share);
            return Sky { second, visibility: 1.0 / thick, rain: blend(old.rain, sky.rain, share) };
        }
        before = Some(sky);
    }
    before.map_or(Sky { second, ..FINE }, |sky| Sky { second, ..sky })
}

fn wanted(rain: f64) -> f64 {
    clamp(rain / SOAKS, 0.0, 1.0)
}

/// The weather of a shift, as it is now.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Weather {
    pub start: f64,
    pub skies: Vec<Sky>,
    pub now: Sky,
    /// How wet the runway is, from 0 to 1.
    pub wet: f64,
    /// The rules for low visibility are in force.
    pub is_low: bool,
}

impl Weather {
    pub fn new(start: f64, skies: &[Sky]) -> Weather {
        let now = sky_at(skies, 0.0);
        Weather { start, skies: skies.to_vec(), now, wet: wanted(now.rain), is_low: now.visibility < LOW[0] }
    }

    /// Once a second. While `is_near`, somebody is about to land, for whom no rule may change.
    pub fn pass(&mut self, second: u64, is_near: bool) {
        if self.skies.is_empty() {
            return;
        }
        self.now = sky_at(&self.skies, second as f64);
        let wanted = wanted(self.now.rain);
        self.wet = toward(self.wet, wanted, if wanted > self.wet { SOAKING } else { DRYING });
        if !is_near {
            self.is_low = self.now.visibility < if self.is_low { LOW[1] } else { LOW[0] };
        }
    }

    /// How much of its braking an aircraft has left.
    pub fn grip(&self) -> f64 {
        1.0 - SLIPPERY * self.wet
    }
}
