//! Hands the desk's sounds to the backend, a little ahead of time. A shorter form of Trailbrake's.

use shift::Said;
use sounds::{calls, Mixer, Sound as Kind, Voices, RATE};
use std::io::Write;
use tb_backend::Backend;

/// The queue lasts for the longest frame of the last seconds, but at least so long, in seconds, and at most as long.
const LEAST: f64 = 0.03;
const MOST: f64 = 0.3;
/// For the device's own block of 256 samples, and for a frame that comes a little late.
const SPARE: f64 = 0.016;
/// How much of the longest frame is forgotten in each second.
const FORGETTING: f64 = 0.05;
/// So many frames in a row whose sound was gone at once mean that there is no device.
const LOST_FRAMES: u32 = 10;

pub struct Sound {
    mixer: Mixer,
    /// `None` without their file. Then a click stands for each call.
    voices: Option<Voices>,
    samples: Vec<f32>,
    longest_frame: f64,
    lost_frames: u32,
    is_there: bool,
}

impl Sound {
    pub fn new(voices: Option<Voices>) -> Sound {
        Sound { mixer: Mixer::new(), voices, samples: Vec::new(), longest_frame: 0.0, lost_frames: 0, is_there: true }
    }

    fn play(&mut self, heard: &[Kind], runway: &str) {
        let mut has_spoken = false;
        // `Hush` is for those before, so it comes first.
        if heard.contains(&Kind::Hush) {
            self.mixer.stop();
        }
        if let Some(voices) = &self.voices {
            let said: Vec<Said> = heard.iter().filter_map(|sound| if let Kind::Words(said) = sound { Some(*said) } else { None }).collect();
            for voice in calls(&said).into_iter().filter_map(|call| voices.speak(call, runway)) {
                self.mixer.say(voice);
                has_spoken = true;
            }
        }
        heard.iter().filter(|sound| **sound != Kind::Hush && (**sound != Kind::Radio || !has_spoken)).for_each(|sound| self.mixer.play(*sound));
    }

    /// Once per frame, which took so many seconds. The game goes on without sound, so nothing here is a failure. `runway`
    /// is the runway's name.
    pub fn feed(&mut self, backend: &mut Backend, heard: &[Kind], runway: &str, is_on: bool, seconds: f64) {
        if !self.is_there {
            return;
        }
        if is_on {
            self.play(heard, runway);
        } else {
            self.mixer.stop();
        }
        self.longest_frame = (self.longest_frame * (1.0 - FORGETTING * seconds).max(0.0)).max(seconds);
        let ahead = (self.longest_frame.max(LEAST) + SPARE).min(MOST);
        let Ok(queued) = backend.queued_audio() else {
            self.is_there = false;
            return;
        };
        let missing = ((ahead * RATE as f64) as usize).saturating_sub(queued);
        if missing > 0 {
            self.samples.clear();
            self.samples.resize(missing, 0.0);
            self.mixer.fill(&mut self.samples);
            let is_gone = backend.push_audio(&self.samples).is_err() || backend.queued_audio() == Ok(0);
            // Without a device, the backend takes everything and has nothing queued.
            self.lost_frames = if is_gone { self.lost_frames + 1 } else { 0 };
            self.is_there = self.lost_frames < LOST_FRAMES;
        }
    }
}

/// The voices from a file, or from the one beside the folder of the shaders if none was named. The game goes on without
/// them, so it only complains, and not even that if there was no file to be expected.
pub fn read_voices(file: Option<&str>, shaders: &str) -> Option<Voices> {
    let path = file.map_or_else(|| format!("{shaders}/../pilots.voices"), String::from);
    let voices = match std::fs::read(&path) {
        Ok(bytes) => Voices::read(&bytes),
        Err(_) if file.is_none() => return None,
        Err(error) => Err(format!("{error}")),
    };
    // Nobody may be reading, and that is no reason to panic.
    voices.map_err(|message| writeln!(std::io::stderr(), "wakegap: no voices from {path}: {message}")).ok()
}
