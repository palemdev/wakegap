use super::*;
use shift::{Shift, SECOND};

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
    assert!(heard == [Sound::Chime]);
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
