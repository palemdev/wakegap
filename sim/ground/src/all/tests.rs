use super::*;

const STEP: f64 = 0.05;

fn step(all: &mut [Taxi], cleared: &[bool]) {
    for i in 0..all.len() {
        let others: Vec<Span> = all.iter().enumerate().filter(|(j, _)| *j != i).filter_map(|(_, taxi)| taxi.span()).collect();
        all[i].advance(STEP, cleared[i], &others);
    }
}

fn distance(one: &Taxi, other: &Taxi) -> f64 {
    let ([x0, y0], [x1, y1]) = (one.place(), other.place());
    ((x1 - x0) * (x1 - x0) + (y1 - y0) * (y1 - y0)).sqrt()
}

#[test]
fn a_departure_is_pushed_back_and_ends_where_it_waits_for_the_runway() {
    let mut all = [Taxi::parked(5)];
    step(&mut all, &[false]);
    assert!(all[0].stage == Stage::Parked { stand: 5 } && all[0].stand() == Some(5));
    assert!((all[0].angle() - 0.5 * PI).abs() < 1e-9 || (all[0].angle() - 1.5 * PI).abs() < 1e-9);
    let mut seconds = 0.0;
    let least = all[0].least_seconds();
    while all[0].stage != Stage::AtRunway {
        let (was, turned) = (all[0].place(), all[0].angle());
        step(&mut all, &[true]);
        let is = all[0].place();
        // It neither jumps nor spins.
        assert!((is[0] - was[0]).abs() + (is[1] - was[1]).abs() < 0.8);
        assert!(math::wrap_half(all[0].angle() - turned).abs() < 0.03);
        seconds += STEP;
        assert!(seconds < 600.0);
    }
    let [x, y] = all[0].place();
    assert!(x.abs() < 0.1 && (y - HOLDING).abs() < 0.1 && math::wrap_half(all[0].angle() - 0.5 * PI).abs() < 1e-6);
    assert!((seconds - least).abs() < 40.0 && all[0].stand().is_none());
}

#[test]
fn an_arrival_stops_beyond_its_exit_and_then_goes_to_its_stand() {
    let mut taken = [false; STANDS];
    taken[8] = true;
    let mut all = [Taxi::leaving(1_500.0, 14.0, &taken, &[false; 6]).unwrap()];
    assert!(all[0].goal == Some(7) && all[0].exit() == Some(2) && all[0].is_on_runway());
    let mut seconds = 0.0;
    while !matches!(all[0].stage, Stage::Vacated { .. }) {
        step(&mut all, &[false]);
        seconds += STEP;
    }
    assert!(seconds < 50.0 && !all[0].is_on_runway() && (all[0].place()[1] - STOP).abs() < 0.1);
    while !matches!(all[0].stage, Stage::Arrived { stand: 7 }) {
        step(&mut all, &[true]);
        seconds += STEP;
        assert!(seconds < 400.0);
    }
    assert!((all[0].place()[1] - STAND).abs() < 0.1 && (all[0].place()[0] - stand(7)).abs() < 0.1);
}

#[test]
fn an_exit_or_a_stand_that_is_taken_is_passed() {
    let mut exits = [false; 6];
    exits[2] = true;
    let taxi = Taxi::leaving(1_500.0, 14.0, &[false; STANDS], &exits).unwrap();
    assert!(taxi.exit() == Some(3));
    // All stands before the first exit are taken, so it takes the next one that leads to a stand.
    let mut stands = [true; STANDS];
    stands[12] = false;
    assert!(Taxi::leaving(1_000.0, 14.0, &stands, &[false; 6]).is_some_and(|taxi| taxi.exit() == Some(3) && taxi.goal == Some(12)));
    assert!(Taxi::leaving(1_000.0, 14.0, &[true; STANDS], &[false; 6]).is_some_and(|taxi| taxi.exit() == Some(1) && taxi.goal.is_none()));
    assert!(Taxi::leaving(1_000.0, 14.0, &stands, &[true; 6]).is_none());
    // Beyond the last exit it turns off as soon as it can.
    assert!(Taxi::leaving(2_990.0, 1.0, &stands, &[false; 6]).is_some_and(|taxi| taxi.exit() == Some(5)));
}

/// Everybody is told to go at once, or is stopped and sent on at random. Nobody ever comes too close to another one, and all
/// get there.
#[test]
fn a_full_apron_empties_without_a_jam() {
    for seed in 0..12u64 {
        let mut word = seed;
        let mut next = |limit: u64| {
            word = word.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (word >> 33) % limit
        };
        let mut all: Vec<Taxi> = (0..8).map(|i| Taxi::parked(i)).collect();
        let mut cleared = vec![true; all.len()];
        let mut ticks = 0;
        let mut to_come = 5;
        while to_come > 0 || !all.iter().all(|taxi| matches!(taxi.stage, Stage::AtRunway | Stage::Arrived { .. })) {
            if to_come > 0 && next(1_500) == 0 && !all.iter().any(Taxi::is_on_runway) {
                let (mut taken, mut exits) = ([false; STANDS], [false; 6]);
                for taxi in &all {
                    if let Some(stand) = taxi.stand() {
                        taken[stand] = true;
                    }
                    if let Some(exit) = taxi.exit() {
                        exits[exit] = true;
                    }
                }
                if let Some(taxi) = Taxi::leaving(1_300.0 + next(400) as f64, 14.0, &taken, &exits) {
                    // Without a goal it would wait for ever, which is for the shift to see to.
                    if taxi.goal.is_some() {
                        all.push(taxi);
                        cleared.push(true);
                        to_come -= 1;
                    }
                }
            }
            // The first one at the runway takes off after a while.
            if let Some(first) = all.iter().position(|taxi| taxi.stage == Stage::AtRunway) {
                if next(1_200) == 0 {
                    all.remove(first);
                    cleared.remove(first);
                }
            }
            if seed > 0 && next(300) == 0 && !all.is_empty() {
                let i = next(all.len() as u64) as usize;
                cleared[i] = !cleared[i] || next(3) > 0;
            }
            step(&mut all, &cleared);
            ticks += 1;
            assert!(ticks < 20 * 7_200);
            for i in 0..all.len() {
                for j in 0..i {
                    assert!(distance(&all[i], &all[j]) > 60.0);
                }
            }
        }
    }
}
