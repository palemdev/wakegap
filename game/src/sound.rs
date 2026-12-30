//! Hands the desk's sounds to the backend, a little ahead of time. A shorter form of Trailbrake's.

use sounds::{Mixer, Sound as Kind, RATE};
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
    samples: Vec<f32>,
    longest_frame: f64,
    lost_frames: u32,
    is_there: bool,
}

impl Sound {
    pub fn new() -> Sound {
        Sound { mixer: Mixer::new(), samples: Vec::new(), longest_frame: 0.0, lost_frames: 0, is_there: true }
    }

    /// Once per frame, which took so many seconds. The game goes on without sound, so nothing here is a failure.
    pub fn feed(&mut self, backend: &mut Backend, heard: &[Kind], is_on: bool, seconds: f64) {
        if !self.is_there {
            return;
        }
        if is_on {
            heard.iter().for_each(|sound| self.mixer.play(*sound));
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
