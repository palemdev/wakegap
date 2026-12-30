//! The samples. Every sound is a few tones or a breath of noise, each with a soft beginning and a fading end.

use super::radio::Radio;
use super::Sound;
use elementary::sin;
use std::f64::consts::TAU;

/// Samples a second.
pub const RATE: u32 = 48_000;
/// More at once would only be loud.
const MOST: usize = 12;
const SOFT: f64 = 0.004;

/// One part of a sound.
#[derive(Clone, Copy, Debug)]
struct Tone {
    /// In samples from now on, and negative once it sounds.
    wait: i64,
    /// In Hz. 0 is noise.
    pitch: f64,
    seconds: f64,
    loudness: f64,
}

pub struct Mixer {
    tones: Vec<Tone>,
    noise: u64,
    /// The last sample of the noise, which makes it duller.
    dull: f64,
    radio: Radio,
}

impl Mixer {
    pub fn new() -> Mixer {
        Mixer { tones: Vec::new(), noise: 1, dull: 0.0, radio: Radio::new() }
    }

    pub fn play(&mut self, sound: Sound) {
        // Each part: its start, its pitch, its length and its loudness.
        let parts: &[(f64, f64, f64, f64)] = match sound {
            Sound::Click => &[(0.0, 0.0, 0.025, 0.10)],
            Sound::Radio => &[(0.0, 0.0, 0.07, 0.13), (0.07, 1_250.0, 0.03, 0.03)],
            Sound::Chime => &[(0.0, 660.0, 0.30, 0.09), (0.11, 880.0, 0.45, 0.08)],
            Sound::Soon => &[(0.0, 740.0, 0.12, 0.13), (0.17, 740.0, 0.16, 0.13)],
            Sound::Alarm => &[(0.0, 980.0, 0.17, 0.16), (0.2, 740.0, 0.17, 0.16), (0.4, 980.0, 0.17, 0.16), (0.6, 740.0, 0.2, 0.16)],
            Sound::Words(_) => &[],
            Sound::Hush => return self.stop(),
        };
        for &(start, pitch, seconds, loudness) in parts {
            if self.tones.len() < MOST {
                self.tones.push(Tone { wait: (start * RATE as f64) as i64, pitch, seconds, loudness });
            }
        }
    }

    /// A pilot speaks, with the samples of `Voices::speak`, once the others have finished.
    pub fn say(&mut self, voice: Vec<f32>) {
        self.radio.call(voice);
    }

    pub fn stop(&mut self) {
        self.tones.clear();
        self.radio.stop();
    }

    /// The next so many samples, from -1 to 1.
    pub fn fill(&mut self, samples: &mut [f32]) {
        for sample in samples.iter_mut() {
            self.noise = self.noise.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let raw = (self.noise >> 40) as f64 / 8_388_608.0 - 1.0;
            self.dull += 0.35 * (raw - self.dull);
            let mut sum = 0.0;
            for tone in self.tones.iter_mut() {
                tone.wait -= 1;
                if tone.wait >= 0 {
                    continue;
                }
                let time = -tone.wait as f64 / RATE as f64;
                let left = (tone.seconds - time).max(0.0);
                let shape = (time / SOFT).min(1.0) * left / tone.seconds;
                let wave = if tone.pitch > 0.0 { sin(TAU * tone.pitch * time) } else { self.dull };
                sum += tone.loudness * shape * wave;
            }
            *sample = sum.clamp(-1.0, 1.0) as f32;
        }
        self.radio.fill(samples);
        self.tones.retain(|tone| tone.wait > -((tone.seconds * RATE as f64) as i64));
    }
}
