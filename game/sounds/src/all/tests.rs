use super::*;
use shift::{Shift, SECOND};

use pilot::{Order, Reason, Refusal, Word};
use shift::CallSign;

const ALL: [Sound; 5] = [Sound::Click, Sound::Radio, Sound::Chime, Sound::Soon, Sound::Alarm];

#[test]
fn every_sound_is_heard_ends_and_never_jumps() {
    for sound in ALL {
        let mut mixer = Mixer::new();
        mixer.play(sound);
        let mut samples = vec![0.0; RATE as usize];
        mixer.fill(&mut samples);
        let loudest = samples.iter().fold(0.0, |most: f32, sample| most.max(sample.abs()));
        assert!(loudest > 0.02 && loudest < 0.3);
        assert!(samples[0].abs() < 0.01 && samples.windows(2).all(|pair| (pair[1] - pair[0]).abs() < 0.1));
        mixer.fill(&mut samples);
        assert!(samples.iter().all(|sample| *sample == 0.0));
    }
}

#[test]
fn many_at_once_stay_in_range() {
    let mut mixer = Mixer::new();
    for _ in 0..100 {
        ALL.into_iter().for_each(|sound| mixer.play(sound));
    }
    let mut samples = vec![0.0; 4800];
    mixer.fill(&mut samples);
    assert!(samples.iter().all(|sample| sample.abs() <= 1.0));
    mixer.stop();
    mixer.fill(&mut samples);
    assert!(samples.iter().all(|sample| *sample == 0.0));
}

#[test]
fn the_ear_names_what_happens_once() {
    let (mut shift, mut ear) = (Shift::first(), Ear::default());
    let mut heard = Vec::new();
    for _ in 0..5 * SECOND {
        shift.step();
        heard.extend(ear.hear(&shift, &[], 0.05));
    }
    let words: Vec<bool> = heard.iter().map(|sound| matches!(sound, Sound::Words(_))).collect();
    assert!(words == [true, false] && heard[1] == Sound::Chime);
    shift.instruct(0, pilot::Order::Approach);
    assert!(ear.hear(&shift, &[], 1.0) == [Sound::Click] && ear.hear(&shift, &[], 1.0).is_empty());
    assert!(ear.hear(&shift, &[(0, 1)], 1.0) == [Sound::Soon] && ear.hear(&shift, &[(0, 1)], 1.0).is_empty());
}


#[test]
fn the_alarm_goes_on_while_two_are_too_close() {
    let (mut shift, mut ear) = (Shift::first(), Ear::default());
    // Nobody is guided, so they meet over the airport.
    while shift.incidents.is_empty() {
        shift.step();
        ear.hear(&shift, &[], 1.0);
    }
    let alarms: usize = (0..32).map(|_| ear.hear(&shift, &[], 0.1).iter().filter(|sound| **sound == Sound::Alarm).count()).sum();
    assert!(alarms == 2);
}

/// The names of the pieces that every voice has.
const PIECES: &str = include_str!("pieces.txt");

fn said(word: Word) -> Said {
    Said { tick: 0, call: CallSign { code: "MWE", spoken: "Möwe", number: 308 }, voice: Voice::Pilot(word), feet: 4000 }
}

fn names(parts: Vec<Part>) -> Vec<String> {
    parts.into_iter().filter_map(|part| if let Part::Piece(name) = part { Some(name) } else { None }).collect()
}

fn all_words() -> Vec<Word> {
    let mut words = vec![Word::Vacated, Word::Ready, Word::Established];
    words.extend([Reason::Told, Reason::TooHigh, Reason::RunwayOccupied, Reason::NotCleared].map(Word::GoesAround));
    let refusals = [
        Refusal::NoSuchHeading,
        Refusal::TooLow,
        Refusal::TooHigh,
        Refusal::TooSlow,
        Refusal::TooFast,
        Refusal::OnGlidePath,
        Refusal::Landing,
        Refusal::NotFlying,
        Refusal::NotWaiting,
        Refusal::NotApproaching,
        Refusal::NotTaxiing,
        Refusal::TakingOff,
    ];
    words.extend(refusals.map(|refusal| Word::Refuses(Order::Land, refusal)));
    let orders = [Order::Approach, Order::Land, Order::GoAround, Order::TakeOff, Order::LineUp, Order::Taxi, Order::Hold];
    words.extend(orders.map(Word::Does));
    words.extend((1..=360).map(|degrees| Word::Does(Order::Heading { degrees, turn: flight::Turn::Left })));
    words.extend((90..=340).map(|knots| Word::Does(Order::Speed { knots })));
    for feet in (pilot::LEAST_FEET..=pilot::MOST_FEET).step_by(100) {
        words.extend([Word::Does(Order::Altitude { feet }), Word::CheckIn { feet }, Word::Airborne { feet }]);
    }
    words.extend((1..=ground::STANDS as u32).map(|stand| Word::ReadyAtStand { stand }));
    words
}

#[test]
fn all_that_a_pilot_says_is_recorded() {
    let recorded: Vec<&str> = PIECES.lines().collect();
    for word in all_words() {
        let parts = parts(&[said(word)], "24");
        assert!(parts.is_some_and(|parts| names(parts).iter().all(|name| recorded.contains(&name.as_str()))));
    }
}

#[test]
fn every_airline_and_number_is_recorded() {
    let recorded: Vec<&str> = PIECES.lines().collect();
    for (code, spoken) in shift::AIRLINES {
        for number in shift::LEAST_NUMBER..=MOST_NUMBER {
            let said = Said { call: CallSign { code, spoken, number }, ..said(Word::Vacated) };
            assert!(names(parts(&[said], "24").unwrap()).iter().all(|name| recorded.contains(&name.as_str())));
        }
    }
}

#[test]
fn a_call_has_its_pieces_in_order() {
    let words = |word| names(parts(&[said(word)], "24").unwrap()).join(" ");
    assert!(words(Word::CheckIn { feet: 9000 }) == "hello airline.MWE number.308 feet.9000");
    assert!(words(Word::Does(Order::Altitude { feet: 4500 })) == "thousand.4 hundred.5 airline.MWE number.308");
    assert!(words(Word::Does(Order::Heading { degrees: 70, turn: flight::Turn::Left })) == "heading number.070 airline.MWE number.308");
    assert!(words(Word::Airborne { feet: 5000 }) == "airline.MWE number.308 airborne feet.5000");
}

#[test]
fn several_orders_are_read_back_in_one_call() {
    let heading = said(Word::Does(Order::Heading { degrees: 135, turn: flight::Turn::Left }));
    let (height, speed) = (said(Word::Does(Order::Altitude { feet: 5000 })), said(Word::Does(Order::Speed { knots: 220 })));
    let other = Said { call: CallSign { code: "FLK", spoken: "Falke", number: 214 }, ..speed };
    let unable = said(Word::Refuses(Order::Land, Refusal::NotApproaching));
    let all = [heading, height, speed, other, unable, unable];
    let calls = calls(&all);
    assert!(calls.iter().map(|call| call.len()).collect::<Vec<usize>>() == [3, 1, 1, 1]);
    let words = names(parts(calls[0], "24").unwrap()).join(" ");
    assert!(words == "heading number.135 feet.5000 speed number.220 airline.MWE number.308");
    assert!(super::calls(&[]).is_empty() && parts(&[], "24").is_none());
}

#[test]
fn nothing_wrong_is_said() {
    // Rather a click than another number.
    for word in [Word::Does(Order::Altitude { feet: 4550 }), Word::Does(Order::Speed { knots: 361 }), Word::CheckIn { feet: 0 }] {
        assert!(parts(&[said(word)], "24").is_none());
    }
    assert!(parts(&[said(Word::Vacated)], "06").is_none());
    let controller = Said { voice: Voice::Controller(Order::Land), ..said(Word::Vacated) };
    assert!(parts(&[controller], "24").is_none());
}

fn file(lines: &str, samples: &[u8]) -> Vec<u8> {
    [format!("wakegap voices 1\n{lines}\n\n").as_bytes(), samples].concat()
}

#[test]
fn a_file_of_voices_is_read_and_spoken() {
    let lines = "0 airline.MWE 0 3\n0 number.308 2 4\n0 vacated 4 2";
    // The first half of a byte is the one below.
    let voices = Voices::read(&file(lines, &[0x07, 0x00, 0xff, 0xff, 0x70])).unwrap();
    let samples = voices.speak(&[said(Word::Vacated)], "24").unwrap();
    assert!(samples.len() == 3 + 4 + 960 + 2);
    let steps = |i: usize| (samples[i] * 32_768.0).round() as i32;
    assert!([steps(0), steps(1), steps(2)] == [11, 13, 14] && steps(3) == -11 && steps(6) < steps(5));
    assert!(voices.speak(&[said(Word::Ready)], "24").is_none());
}

#[test]
fn a_broken_file_is_refused() {
    let good = "0 vacated 0 4";
    assert!(Voices::read(&file(good, &[0, 0])).is_ok());
    for lines in ["", "0 vacated 0", "0 vacated 0 5", "0 vacated 3 0", "x vacated 0 1", "64 vacated 0 1", "0 vacated -1 1", "0 vacated 18446744073709551615 9"] {
        assert!(Voices::read(&file(lines, &[0, 0])).is_err());
    }
    assert!(Voices::read(b"").is_err() && Voices::read(b"wakegap voices 2\n\n").is_err() && Voices::read(b"\xff\xfe\n\n").is_err());
    let whole = file(good, &[0, 0]);
    for end in 0..whole.len() - 1 {
        assert!(Voices::read(&whole[..end]).is_err());
    }
}

fn loudest(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |most, sample| most.max(sample.abs()))
}

#[test]
fn a_voice_is_heard_as_it_is_with_noise_around_it() {
    let mut mixer = Mixer::new();
    let voice: Vec<f32> = (0..8000).map(|i| 0.5 * elementary::sin(i as f64 * std::f64::consts::TAU * 1000.0 / 8000.0) as f32).collect();
    mixer.say(voice);
    let mut samples = vec![0.0; 2 * RATE as usize];
    mixer.fill(&mut samples);
    assert!(samples.iter().all(|sample| sample.abs() < 0.4));
    // The noise before the first word is faint, and the tone as loud as it should be.
    let (before, tone) = (loudest(&samples[..3000]), loudest(&samples[10_000..40_000]));
    assert!(before > 0.0005 && before < 0.02 && tone > 0.28 && tone < 0.34);
    // A tone of 1 kHz stays one, and nothing of the steps between the samples is left.
    assert!(samples[10_000..40_000].windows(2).all(|pair| (pair[1] - pair[0]).abs() < 0.05));
    assert!(loudest(&samples[70_000..]) == 0.0);
}

#[test]
fn calls_follow_each_other_and_old_ones_are_dropped() {
    let mut mixer = Mixer::new();
    for _ in 0..50 {
        mixer.say(vec![0.3; 8000]);
    }
    let mut seconds = 0;
    let mut samples = vec![0.0; RATE as usize];
    while seconds < 60 {
        mixer.fill(&mut samples);
        if loudest(&samples) == 0.0 {
            break;
        }
        seconds += 1;
    }
    // Two of them, of a good second each.
    assert!(seconds == 3);
    mixer.say(vec![0.3; 8000]);
    mixer.fill(&mut samples[..1000]);
    mixer.stop();
    mixer.fill(&mut samples);
    assert!(loudest(&samples) == 0.0);
}
