//! Whole shifts, played by the scripted controller.

use crate::report::Report;
use controller::Controller;
use shift::{Id, Kind, Shift, Voice, SECOND, SHIFTS};
use std::collections::BTreeMap;
use std::time::Instant;

/// Two hours, after which something is wrong.
const LONGEST: u64 = 7200 * SECOND;
const DAY: u64 = 24 * 3600 * SECOND;
/// The shift in which somebody plays the tower on a fine day.
const WITH_TOWER: usize = 3;
/// Each shift that comes with the game is played with so many seeds.
pub const SEEDS: u64 = 20;

/// A shift up to its end. With `is_loud`, it prints what is said and what goes wrong.
pub fn play(mut shift: Shift, is_loud: bool) -> Shift {
    let mut controller = Controller::new();
    let (mut said, mut incidents) = (0, 0);
    while !shift.is_over() && shift.tick < LONGEST {
        for (id, order) in controller.think(&shift) {
            shift.instruct(id, order);
        }
        shift.step();
        if !is_loud {
            continue;
        }
        while said < shift.said.len() {
            let one = shift.said[said];
            let (who, what) = match one.voice {
                Voice::Controller(order) => ("to  ", format!("{order:?}")),
                Voice::Pilot(word) => ("from", format!("{word:?}")),
            };
            println!("{:>5} s  {who} {}{:<4} {:>6} ft  {what}", one.tick / SECOND, one.call.code, one.call.number, one.feet);
            said += 1;
        }
        while incidents < shift.incidents.len() {
            println!("{:>5} s  {}", shift.tick / SECOND, incident(&shift, incidents));
            for craft in &shift.craft {
                let (ahead, right) = shift.airport.runway.seen(craft.flight.aircraft.position);
                println!(
                    "           {}{:<4} {:>6.1} NM ahead {:>6.1} NM right, {:?}, {:?}",
                    craft.call.code,
                    craft.call.number,
                    ahead / 1852.0,
                    right / 1852.0,
                    craft.flight.performance.wake,
                    craft.told()
                );
            }
            incidents += 1;
        }
    }
    shift
}

fn incident(shift: &Shift, i: usize) -> String {
    let incident = &shift.incidents[i];
    let (one, other) = incident.calls;
    let what = match incident.kind {
        Kind::Near => "TOO CLOSE",
        Kind::Wake => "IN THE WAKE",
        Kind::Ground => "TOO LOW",
        Kind::Runway => "ON THE RUNWAY TOGETHER",
    };
    format!("{what} at {} s: {}{} and {}{}", incident.from / SECOND, one.code, one.number, other.code, other.number)
}

/// The scripted controller's orders again, given at the same ticks while the time runs at another speed, as in the game's
/// loop: pictures 60 times a second, and as many steps for each as fit.
fn at_pace(played: &Shift, pace: u32) -> Shift {
    let (mut shift, mut rest, mut next) = (played.again(), 0.0, 0);
    while shift.tick < played.tick {
        rest += pace as f64 / 60.0;
        while rest >= flight::STEP && shift.tick < played.tick {
            rest -= flight::STEP;
            while next < played.orders.len() && played.orders[next].0 <= shift.tick {
                let (_, id, order) = played.orders[next];
                shift.instruct(id, order);
                next += 1;
            }
            shift.step();
        }
    }
    shift
}

/// All that a shift went through: the hashes of each minute, made into one.
pub fn trace(played: &Shift) -> u64 {
    let mut value = 0u64;
    for minute in 1..=played.tick / (60 * SECOND) {
        value = value.rotate_left(7) ^ played.before(minute * 60 * SECOND).hash();
    }
    value
}

/// The share of the time in percent in which there is a warning, though nothing goes wrong in the end.
fn warned(played: &Shift) -> f64 {
    let (mut shift, mut next, mut count) = (played.again(), 0, 0);
    while shift.tick < played.tick {
        while next < played.orders.len() && played.orders[next].0 <= shift.tick {
            let (_, id, order) = played.orders[next];
            shift.instruct(id, order);
            next += 1;
        }
        shift.step();
        if shift.tick % (4 * SECOND) == 0 && !shift.looming().is_empty() {
            count += 1;
        }
    }
    100.0 * count as f64 / (played.tick / (4 * SECOND)).max(1) as f64
}

fn is_solved(shift: &Shift) -> bool {
    shift.is_over() && shift.incidents.is_empty() && shift.lost == 0
}

fn sum_up(shift: &Shift) {
    println!(
        "{} s: {} landed and {} departed of {}, {} incidents, {} gone around, {} lost, {} s of delay",
        shift.tick / SECOND,
        shift.landed,
        shift.departed,
        shift.planned(),
        shift.incidents.len(),
        shift.gone_around,
        shift.lost,
        shift.mean_delay()
    );
}

/// A whole day of traffic with taxiing, and the longest time in seconds that anybody who may taxi stood still.
fn day() -> Result<(Shift, u64), String> {
    let mut plan = shift::plan(SHIFTS[WITH_TOWER]).map_err(|error| error.to_string())?;
    plan.minutes = DAY as f64 / (60 * SECOND) as f64;
    let airport = shift::moorfeld().map_err(|error| error.to_string())?;
    let fleet = shift::fleet().map_err(|error| error.to_string())?;
    let timetable = shift::timetable(&plan, &airport, &fleet, 1);
    let mut shift = Shift::new(airport, &timetable, &plan.winds).with_tower();
    let mut controller = Controller::new();
    let mut still: BTreeMap<Id, u64> = BTreeMap::new();
    let mut longest = 0;
    while !shift.is_over() && shift.tick < DAY + LONGEST {
        for (id, order) in controller.think(&shift) {
            shift.instruct(id, order);
        }
        shift.step();
        for craft in &shift.craft {
            let is_still = craft.taxi.as_ref().is_some_and(|taxi| taxi.speed == 0.0) && craft.pilot.may_taxi();
            let ticks = still.entry(craft.id).or_insert(0);
            *ticks = if is_still { *ticks + 1 } else { 0 };
            longest = longest.max(*ticks);
        }
    }
    Ok((shift, longest / SECOND))
}

/// The first shift, with all that is said, or one of the others with a seed.
pub fn run(which: Option<(usize, u64)>) -> Result<bool, String> {
    let shift = match which {
        Some((number, seed)) => Shift::load(number, seed)?,
        None => Shift::first(),
    };
    let shift = play(shift, true);
    sum_up(&shift);
    Ok(is_solved(&shift))
}

/// Every shift that comes with the game, with every seed.
pub fn run_all() -> Result<bool, String> {
    let mut report = Report::new();
    let start = Instant::now();
    for number in 0..SHIFTS.len() {
        for seed in 1..=SEEDS {
            let shift = play(Shift::load(number, seed)?, false);
            let wrong = shift.incidents.len() as u32 + shift.lost;
            let value = format!("{wrong} wrong, {} around, {} s delay", shift.gone_around, shift.mean_delay());
            report.holds(&format!("shift {number}, seed {seed}, {} aircraft", shift.planned()), is_solved(&shift), &value, "0 wrong");
            for i in 0..shift.incidents.len() {
                println!("      {}", incident(&shift, i));
            }
        }
    }
    for number in 0..SHIFTS.len() {
        let mut most: f64 = 0.0;
        for seed in 1..=3 {
            most = most.max(warned(&play(Shift::load(number, seed)?, false)));
        }
        report.at_most(&format!("shift {number}, time with a warning for nothing"), most, 15.0, "%");
    }
    let (shift, longest) = day()?;
    let value = format!("{} landed, {} departed, {} wrong", shift.landed, shift.departed, shift.incidents.len() as u32 + shift.lost);
    report.holds(&format!("a day with taxiing, {} aircraft", shift.planned()), is_solved(&shift), &value, "0 wrong");
    report.at_most("the longest that one who may taxi stands still", longest as f64, 600.0, "s");
    for pace in [1, 2, 4, 8] {
        let played = play(Shift::load(WITH_TOWER, 1)?, false);
        // Not only the end, when nobody is left, but all that was said and done with its ticks, and the sky on the way.
        let again = at_pace(&played, pace);
        let half = played.before(played.tick / 2);
        let is_same = again == played && at_pace(&half, pace) == half && !half.craft.is_empty();
        report.holds(&format!("the same shift at {pace}x"), is_same, &format!("{:016x}", at_pace(&half, pace).hash()), &format!("{:016x}", half.hash()));
    }
    println!("{:.1} s", start.elapsed().as_secs_f64());
    Ok(report.finish())
}
