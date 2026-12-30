//! The pilots' radio: one call after the other, each with the noise of the radio around it.

use super::mixer::RATE;
use super::voices::VOICE_RATE;
use elementary::{cos, sin};
use std::f64::consts::PI;

/// How many samples of the loudspeaker there are to one of a voice.
const FINER: usize = (RATE / VOICE_RATE) as usize;
/// How many samples of a voice are blended into one of the loudspeaker.
const TAPS: usize = 16;
/// So many calls wait for the one that is on the air. When there are more, the oldest are never heard.
const MOST_WAITING: usize = 2;
/// Whoever has waited longer than this isn't heard either, in samples of the loudspeaker: it would be old news.
const PATIENCE: usize = 7 * RATE as usize;
/// The silence between two calls.
const BETWEEN: usize = RATE as usize / 4;
const LOUDNESS: f32 = 0.62;
/// The noise under a voice, and the burst when the pilot lets go of the button.
const HISS: f32 = 0.005;
const BURST: f32 = 0.04;
/// In samples of a voice: the noise before the first word and after the last one, and the length of the burst.
const LEAD: usize = 640;
const TRAIL: usize = 720;
const BURST_LENGTH: usize = 520;
const SOFT: usize = 24;

struct Waiting {
    voice: Vec<f32>,
    /// In samples of the loudspeaker.
    since: usize,
}

pub struct Radio {
    /// For each place between two samples of a voice, how much of each of its neighbours is in it.
    blend: Vec<[f32; TAPS]>,
    waiting: Vec<Waiting>,
    /// What is on the air, with its noise.
    now: Vec<f32>,
    /// The next sample of it, for the loudspeaker.
    at: usize,
    rest: usize,
    noise: u64,
    slow: f32,
    dull: f32,
}

impl Radio {
    pub fn new() -> Radio {
        let blend = (0..FINER)
            .map(|place| {
                let mut row = [0.0; TAPS];
                let mut sum = 0.0;
                for (i, tap) in row.iter_mut().enumerate() {
                    let far = place as f64 / FINER as f64 + (TAPS / 2) as f64 - 1.0 - i as f64;
                    let wave = if far.abs() < 1e-9 { 1.0 } else { sin(PI * far) / (PI * far) };
                    let window = 0.5 + 0.5 * cos(2.0 * PI * far / (TAPS as f64 + 1.0));
                    *tap = (wave * window) as f32;
                    sum += *tap;
                }
                row.map(|tap| tap / sum)
            })
            .collect();
        Radio { blend, waiting: Vec::new(), now: Vec::new(), at: 0, rest: 0, noise: 1, slow: 0.0, dull: 0.0 }
    }

    /// Someone speaks, as soon as the others have finished.
    pub fn call(&mut self, voice: Vec<f32>) {
        if self.waiting.len() >= MOST_WAITING {
            self.waiting.remove(0);
        }
        self.waiting.push(Waiting { voice, since: 0 });
    }

    pub fn stop(&mut self) {
        self.waiting.clear();
        self.now.clear();
        self.at = 0;
        self.rest = 0;
    }

    /// Adds the next so many samples.
    pub fn fill(&mut self, samples: &mut [f32]) {
        for sample in samples.iter_mut() {
            if self.now.is_empty() {
                if self.rest > 0 {
                    self.rest -= 1;
                    continue;
                }
                if self.waiting.is_empty() {
                    break;
                }
                let next = self.waiting.remove(0);
                self.begin(&next.voice);
            }
            let (base, place) = (self.at / FINER, self.at % FINER);
            let mut sum = 0.0;
            for (i, share) in self.blend[place].iter().enumerate() {
                // The neighbours before the first sample and after the last one are silent.
                let near = (base + i + 1).checked_sub(TAPS / 2).and_then(|near| self.now.get(near));
                sum += share * near.copied().unwrap_or(0.0);
            }
            *sample = (*sample + LOUDNESS * sum).clamp(-1.0, 1.0);
            self.at += 1;
            if self.at >= self.now.len() * FINER {
                self.now.clear();
                self.at = 0;
                self.rest = BETWEEN;
            }
        }
        for waiting in self.waiting.iter_mut() {
            waiting.since = waiting.since.saturating_add(samples.len());
        }
        self.waiting.retain(|waiting| waiting.since < PATIENCE);
    }

    /// Puts a voice on the air, between two moments of mere noise.
    fn begin(&mut self, voice: &[f32]) {
        let length = LEAD + voice.len() + TRAIL;
        self.now.clear();
        for i in 0..length {
            let word = i.checked_sub(LEAD).and_then(|i| voice.get(i)).copied().unwrap_or(0.0);
            let loudness = if i + BURST_LENGTH >= length { BURST } else { HISS };
            let edge = (i.min(length - 1 - i) as f32 / SOFT as f32).min(1.0);
            let noise = self.hiss();
            self.now.push((word + loudness * noise) * edge);
        }
        self.at = 0;
    }

    /// Noise without its lowest and highest tones, about as loud as 1.
    fn hiss(&mut self) -> f32 {
        self.noise = self.noise.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let raw = (self.noise >> 40) as f32 / 8_388_608.0 - 1.0;
        self.dull += 0.75 * (raw - self.dull);
        self.slow += 0.25 * (self.dull - self.slow);
        2.6 * (self.dull - self.slow)
    }
}
