//! What one hears at the desk: a click for each call on the radio, a chime for a new aircraft, a double tone when two will
//! get too close, and an alarm while they are. The pilots speak if `Voices` has read a file with their voices.
//!
//! `Ear` listens to a shift and names the sounds, and `Mixer` makes the samples. Nothing here knows a loudspeaker.

mod mixer;
mod radio;
#[cfg(test)]
mod tests;
mod voices;

pub use mixer::{Mixer, RATE};
pub use voices::{calls, parts, Part, Voices, MOST_NUMBER};

use shift::{Id, Said, Shift, Voice};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sound {
    /// The controller speaks, or a pilot.
    Click,
    Radio,
    /// The words of a pilot. Where there are no voices, `Radio` stands for them.
    Words(Said),
    /// Another shift begins, so nobody from the last one is on the air any more.
    Hush,
    /// Somebody new is there.
    Chime,
    /// Something will go wrong.
    Soon,
    /// Something is wrong.
    Alarm,
}

/// The alarm comes again after so many seconds, and the clicks aren't closer together than that when time runs fast.
const AGAIN: f64 = 1.6;
const APART: f64 = 0.18;

#[derive(Clone, Debug, Default)]
pub struct Ear {
    said: usize,
    /// The highest number of an aircraft that was heard of.
    known: Option<Id>,
    warned: Vec<(Id, Id)>,
    until_alarm: f64,
    until_click: f64,
}

impl Ear {
    /// The sounds since the last time. `seconds` are those of the clock, and `looming` the pairs that will get too close.
    pub fn hear(&mut self, shift: &Shift, looming: &[(Id, Id)], seconds: f64) -> Vec<Sound> {
        let mut sounds = Vec::new();
        self.until_click = (self.until_click - seconds).max(0.0);
        self.until_alarm = (self.until_alarm - seconds).max(0.0);

        let newest = shift.craft.iter().map(|craft| craft.id).max();
        let is_new = newest > self.known;
        self.known = self.known.max(newest);
        // Only the last call counts if there were several.
        let last = if shift.said.len() > self.said { shift.said.last() } else { None };
        let new = shift.said.iter().skip(self.said).filter(|said| matches!(said.voice, Voice::Pilot(_)));
        sounds.extend(new.map(|said| Sound::Words(*said)));
        self.said = shift.said.len();
        if is_new {
            sounds.push(Sound::Chime);
            self.until_click = APART;
        } else if let (Some(said), true) = (last, self.until_click <= 0.0) {
            sounds.push(if matches!(said.voice, Voice::Controller(_)) { Sound::Click } else { Sound::Radio });
            self.until_click = APART;
        }

        let is_wrong = shift.incidents.iter().any(|incident| incident.to.is_none());
        if is_wrong && self.until_alarm <= 0.0 {
            sounds.push(Sound::Alarm);
            self.until_alarm = AGAIN;
        }
        if !is_wrong && looming.iter().any(|pair| !self.warned.contains(pair)) {
            sounds.push(Sound::Soon);
        }
        self.warned = looming.to_vec();
        sounds
    }
}
