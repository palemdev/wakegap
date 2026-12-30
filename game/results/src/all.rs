//! How well a shift went, and the best results so far, which the game keeps in a file.
//!
//! The file is the player's own, so any text may be in it.

#[cfg(test)]
mod tests;

use shift::Shift;
use tb_text::{read_leniently, Unknown, Writer};

/// The best rating.
pub const MOST: u32 = 3;
const LONGEST: f64 = 1e6;

/// What a shift came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Result {
    /// 1 if everybody got where they should, 2 if nothing went wrong on the way either, and 3 if the mean delay is no
    /// longer than the scripted controller's too. Or else 0.
    pub rating: u32,
    /// The mean one, in seconds.
    pub delay: u64,
}

impl Result {
    pub fn of(shift: &Shift, scripted: &Shift) -> Result {
        let delay = shift.mean_delay();
        let rating = if shift.lost > 0 || !shift.is_over() {
            0
        } else if !shift.incidents.is_empty() || shift.gone_around > 0 {
            1
        } else if delay > scripted.mean_delay() {
            2
        } else {
            MOST
        };
        Result { rating, delay }
    }

    fn is_better_than(&self, other: &Result) -> bool {
        self.rating > other.rating || (self.rating == other.rating && self.delay < other.delay)
    }
}

/// The best result of each shift, by its name, and whether the player wants sound.
#[derive(Clone, Debug, PartialEq)]
pub struct Results {
    best: Vec<(String, Result)>,
    pub has_sound: bool,
    unknown: Vec<Unknown>,
}

impl Results {
    /// `names` are those of all shifts. What the file says about others is kept.
    pub fn read(text: &str, names: &[String]) -> Results {
        let read = read_leniently(text, |reader| {
            let has_sound = reader.choice_or("settings", "sound", &["off", "on"], 1) == 1;
            let mut best = Vec::new();
            for name in names {
                if reader.has_section(name) {
                    let rating = reader.number_or(name, "rating", 0.0, 0.0, MOST as f64) as u32;
                    let delay = reader.number_or(name, "delay", LONGEST, 0.0, LONGEST) as u64;
                    if rating > 0 {
                        best.push((name.clone(), Result { rating, delay }));
                    }
                }
            }
            (best, has_sound)
        });
        Results { best: read.value.0, has_sound: read.value.1, unknown: read.unknown }
    }

    pub fn best(&self, name: &str) -> Option<Result> {
        self.best.iter().find(|(other, _)| other == name).map(|(_, result)| *result)
    }

    /// Whether it is the best one so far, which it then becomes. A rating of 0 never is.
    pub fn add(&mut self, name: &str, result: Result) -> bool {
        if result.rating == 0 || self.best(name).is_some_and(|best| !result.is_better_than(&best)) {
            return false;
        }
        self.best.retain(|(other, _)| other != name);
        self.best.push((String::from(name), result));
        true
    }

    pub fn write(&self) -> String {
        let mut writer = Writer::new();
        writer.words("settings", "sound", if self.has_sound { "on" } else { "off" });
        for (name, result) in &self.best {
            writer.number(name, "rating", result.rating as f64);
            writer.number(name, "delay", result.delay as f64);
        }
        writer.keep(&self.unknown);
        writer.finish("Wakegap's settings and best results. The delay is the mean one in seconds.")
    }
}
