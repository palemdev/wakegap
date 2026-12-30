//! The pilots' voices: the file with their pieces, and which pieces make a call.
//!
//! `tools/voices/pack.py` says what the file looks like. The game goes on without it.

use pilot::{Order, Reason, Refusal, Word};
use shift::{Said, Voice};
use std::collections::HashMap;

/// Samples a second in the file, and so in a call.
pub const VOICE_RATE: u32 = 8_000;
const FIRST_LINE: &str = "wakegap voices 1";
/// More are no voices of ours.
const MOST_VOICES: usize = 64;

#[derive(Clone, Copy, Debug)]
struct Piece {
    /// In bytes.
    begin: usize,
    /// In samples.
    length: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Voices {
    voices: Vec<HashMap<String, Piece>>,
    samples: Vec<u8>,
}

/// A part of a call.
#[derive(Clone, Debug, PartialEq)]
pub enum Part {
    Piece(String),
    /// In samples.
    Pause(usize),
}

/// Between a phrase and the call sign. The pieces of a call sign follow each other at once.
const BREATH: usize = 960;
/// The highest number that is recorded: that of a heading, a speed or a flight.
pub const MOST_NUMBER: u32 = 360;

impl Voices {
    /// What is wrong with a file is told by its line.
    pub fn read(bytes: &[u8]) -> Result<Voices, String> {
        let end = bytes.windows(2).position(|pair| pair == b"\n\n").ok_or("there is no empty line")?;
        let text = std::str::from_utf8(&bytes[..end]).map_err(|_| String::from("its beginning isn't text"))?;
        let mut lines = text.split('\n');
        if lines.next() != Some(FIRST_LINE) {
            return Err(format!("it doesn't begin with `{FIRST_LINE}`"));
        }
        let samples = bytes[end + 2..].to_vec();
        let mut voices: Vec<HashMap<String, Piece>> = Vec::new();
        for (i, line) in lines.enumerate() {
            let wrong = || format!("line {} is wrong", i + 2);
            let words: Vec<&str> = line.split(' ').collect();
            let [voice, name, begin, length] = words.as_slice() else { return Err(wrong()) };
            let voice = voice.parse::<usize>().map_err(|_| wrong())?;
            let begin = begin.parse::<usize>().map_err(|_| wrong())?;
            let length = length.parse::<usize>().map_err(|_| wrong())?;
            if voice >= MOST_VOICES || begin > samples.len() || length.div_ceil(2) > samples.len() - begin {
                return Err(wrong());
            }
            while voices.len() <= voice {
                voices.push(HashMap::new());
            }
            voices[voice].insert(String::from(*name), Piece { begin, length });
        }
        if voices.is_empty() {
            return Err(String::from("there are no voices in it"));
        }
        Ok(Voices { voices, samples })
    }

    /// The samples of one of the `calls`, from -1 to 1, by the voice of its pilot. `None` if a piece is missing.
    pub fn speak(&self, call: &[Said], runway: &str) -> Option<Vec<f32>> {
        let said = call.first()?;
        // One pilot keeps one voice for the whole shift.
        let voice = self.voices.get(said.call.number as usize % self.voices.len().max(1))?;
        let mut samples = Vec::new();
        for part in parts(call, runway)? {
            match part {
                Part::Pause(length) => samples.resize(samples.len() + length, 0.0),
                Part::Piece(name) => {
                    let piece = voice.get(&name)?;
                    let bytes = self.samples.get(piece.begin..piece.begin + piece.length.div_ceil(2))?;
                    unpack(bytes, piece.length, &mut samples);
                }
            }
        }
        Some(samples)
    }
}

const INDEX: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];
const STEPS: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66, 73, 80, 88, 97, 107, 118, 130, 143, 157,
    173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707,
    1878, 2066, 2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493, 10442, 11487, 12635,
    13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

/// IMA ADPCM: each half of a byte says how the next sample differs from the last one.
fn unpack(bytes: &[u8], length: usize, samples: &mut Vec<f32>) {
    let (mut guess, mut index) = (0i32, 0i32);
    for i in 0..length.min(2 * bytes.len()) {
        let half = if i % 2 == 0 { bytes[i / 2] & 15 } else { bytes[i / 2] >> 4 } as usize;
        let step = STEPS[index as usize];
        let mut change = step >> 3;
        for (bit, part) in [(4, step), (2, step >> 1), (1, step >> 2)] {
            if half & bit != 0 {
                change += part;
            }
        }
        guess = (if half & 8 != 0 { guess - change } else { guess + change }).clamp(-32_768, 32_767);
        index = (index + INDEX[half & 7]).clamp(0, 88);
        samples.push(guess as f32 / 32_768.0);
    }
}

fn piece(name: &str) -> Part {
    Part::Piece(String::from(name))
}

fn number(value: u32) -> Option<Part> {
    if value > 0 && value <= MOST_NUMBER { Some(Part::Piece(format!("number.{value:03}"))) } else { None }
}

/// Whole hundreds from 100 to 12,900 can be said.
fn height(feet: u32) -> Option<Vec<Part>> {
    let (thousands, hundreds) = (feet / 1000, feet % 1000 / 100);
    if feet % 100 != 0 {
        return None;
    }
    Some(match (thousands, hundreds) {
        (0, 0) => return None,
        (_, 0) => vec![Part::Piece(format!("feet.{feet}"))],
        (0, _) => vec![Part::Piece(format!("hundred.{hundreds}"))],
        _ => vec![Part::Piece(format!("thousand.{thousands}")), Part::Piece(format!("hundred.{hundreds}"))],
    })
}

/// What pilots say, call by call: one who reads back several orders at once does so in one call.
pub fn calls(said: &[Said]) -> Vec<&[Said]> {
    let reads_back = |said: &Said| matches!(said.voice, Voice::Pilot(Word::Does(_)));
    let mut calls = Vec::new();
    let mut begin = 0;
    for i in 1..=said.len() {
        let goes_on = i < said.len() && said[i].call == said[i - 1].call && reads_back(&said[i]) && reads_back(&said[i - 1]);
        if !goes_on {
            calls.push(&said[begin..i]);
            begin = i;
        }
    }
    calls
}

/// The pieces of one of the `calls`, with the call sign once. `None` if the controller speaks, or if there is a number
/// that nobody has recorded.
pub fn parts(call: &[Said], runway: &str) -> Option<Vec<Part>> {
    let (last, earlier) = call.split_last()?;
    let mut parts = Vec::new();
    for said in earlier {
        let (before, _) = words(said, runway)?;
        parts.extend(before);
        parts.push(Part::Pause(BREATH));
    }
    let (before, after) = words(last, runway)?;
    let has_words = !before.is_empty();
    parts.extend(before);
    if has_words {
        parts.push(Part::Pause(BREATH));
    }
    parts.push(Part::Piece(format!("airline.{}", last.call.code)));
    parts.push(number(last.call.number)?);
    if !after.is_empty() {
        parts.push(Part::Pause(BREATH));
        parts.extend(after);
    }
    Some(parts)
}

/// What comes before the call sign, and what after it.
fn words(said: &Said, runway: &str) -> Option<(Vec<Part>, Vec<Part>)> {
    let Voice::Pilot(word) = said.voice else { return None };
    // The pieces name the runway, and there is only this one so far.
    if runway != "24" {
        return None;
    }
    Some(match word {
        Word::CheckIn { feet } => (vec![piece("hello")], height(feet)?),
        Word::Does(Order::Heading { degrees, .. }) => (vec![piece("heading"), number(degrees)?], vec![]),
        Word::Does(Order::Speed { knots }) => (vec![piece("speed"), number(knots)?], vec![]),
        Word::Does(Order::Altitude { feet }) => (height(feet)?, vec![]),
        Word::Does(Order::Approach) => (vec![piece("approach")], vec![]),
        Word::Does(Order::TakeOff) => (vec![piece("take-off")], vec![]),
        Word::Does(Order::Land) => (vec![piece("land")], vec![]),
        Word::Does(Order::LineUp) => (vec![piece("line-up")], vec![]),
        Word::Does(Order::Taxi) => (vec![piece("taxi")], vec![]),
        Word::Does(Order::Hold) => (vec![piece("hold")], vec![]),
        Word::Does(Order::GoAround) | Word::GoesAround(Reason::Told) => (vec![piece("around")], vec![]),
        Word::Refuses(_, refusal) => (vec![piece(refused(refusal))], vec![]),
        Word::ReadyAtStand { stand } => (vec![], vec![Part::Piece(format!("stand.{stand}"))]),
        Word::Vacated => (vec![], vec![piece("vacated")]),
        Word::Ready => (vec![], vec![piece("ready")]),
        Word::Airborne { feet } => (vec![], [vec![piece("airborne")], height(feet)?].concat()),
        Word::Established => (vec![], vec![piece("established")]),
        Word::GoesAround(Reason::TooHigh) => (vec![], vec![piece("around.high")]),
        Word::GoesAround(Reason::RunwayOccupied) => (vec![], vec![piece("around.occupied")]),
        Word::GoesAround(Reason::NotCleared) => (vec![], vec![piece("around.uncleared")]),
    })
}

fn refused(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::NoSuchHeading => "unable.heading",
        Refusal::TooLow => "unable.low",
        Refusal::TooHigh => "unable.high",
        Refusal::TooSlow => "unable.slow",
        Refusal::TooFast => "unable.fast",
        Refusal::OnGlidePath => "unable.glide",
        Refusal::Landing => "unable.landing",
        Refusal::NotFlying => "unable.ground",
        Refusal::NotWaiting => "unable.waiting",
        Refusal::NotApproaching => "unable.approach",
        Refusal::NotTaxiing => "unable.taxi",
        Refusal::TakingOff => "unable.taking-off",
    }
}
