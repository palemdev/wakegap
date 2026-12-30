//! Writes the radio of a shift, as the scripted controller plays it, to a WAV file.
//!
//!   lab VOICES FILE SHIFT SEED FROM SECONDS [--calls]
//!
//! SHIFT and SEED are those of the game, and FROM is the second at which it begins. With `--calls` it leaves out the time
//! between the calls. It prints what is said, with the second in the file.

use controller::Controller;
use shift::{Said, Shift, SECOND};
use sounds::{calls, parts, Ear, Mixer, Part, Sound, Voices, RATE};
use std::io::Write;

const USAGE: &str = "usage: lab VOICES FILE SHIFT SEED FROM SECONDS [--calls]";

fn number(word: &str) -> Result<u64, String> {
    word.parse::<u64>().map_err(|_| format!("{word} isn't a number"))
}

fn run(words: &[&str]) -> Result<(), String> {
    let ([voices, file, which, seed, from, seconds], rest) = words.split_first_chunk::<6>().ok_or(USAGE)?;
    let only_calls = rest == ["--calls"];
    let bytes = std::fs::read(voices).map_err(|error| format!("{voices}: {error}"))?;
    let voices = Voices::read(&bytes)?;
    let mut shift = match number(which)? {
        0 => Shift::first(),
        which => Shift::load(which as usize - 1, number(seed)?)?,
    };
    let (from, until) = (number(from)? * SECOND, (number(from)? + number(seconds)?) * SECOND);
    let (mut controller, mut ear, mut mixer) = (Controller::new(), Ear::default(), Mixer::new());
    let mut samples: Vec<f32> = Vec::new();
    let mut block = vec![0.0; RATE as usize / SECOND as usize];
    let mut out = std::io::stdout();
    while shift.tick < until && !shift.is_over() {
        for (id, order) in controller.think(&shift) {
            shift.instruct(id, order);
        }
        shift.step();
        let heard = ear.hear(&shift, &[], 1.0 / SECOND as f64);
        if shift.tick < from {
            continue;
        }
        let said: Vec<Said> = heard.iter().filter_map(|sound| if let Sound::Words(said) = sound { Some(*said) } else { None }).collect();
        let runway = &shift.airport.runway_name;
        for call in calls(&said) {
            let names: Vec<String> = parts(call, runway).unwrap_or_default().iter().filter_map(|part| if let Part::Piece(name) = part { Some(name.clone()) } else { None }).collect();
            let voice = call[0].call.number as usize % 3;
            let _ = writeln!(out, "{:7.2} s  voice {voice}: {}", samples.len() as f64 / RATE as f64, names.join(", "));
            let Some(spoken) = voices.speak(call, runway) else { continue };
            let length = spoken.len() * 6 + RATE as usize;
            mixer.say(spoken);
            if only_calls {
                let mut alone = vec![0.0; length];
                mixer.fill(&mut alone);
                samples.extend_from_slice(&alone);
            }
        }
        if !only_calls {
            heard.iter().filter(|sound| **sound != Sound::Radio).for_each(|sound| mixer.play(*sound));
        }
        if !only_calls {
            mixer.fill(&mut block);
            samples.extend_from_slice(&block);
        }
    }
    let size = 2 * samples.len() as u32;
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + size).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    for word in [16u32, 0x0001_0001, RATE, 2 * RATE, 0x0010_0002] {
        wav.extend_from_slice(&word.to_le_bytes());
    }
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&size.to_le_bytes());
    for sample in samples {
        wav.extend_from_slice(&((sample * 32_767.0) as i16).to_le_bytes());
    }
    std::fs::write(file, &wav).map_err(|error| format!("{file}: {error}"))
}

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(|word| word.as_str()).collect();
    match run(&words) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(message) => {
            let _ = writeln!(std::io::stderr(), "lab: {message}");
            std::process::ExitCode::FAILURE
        }
    }
}
