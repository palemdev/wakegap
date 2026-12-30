use super::*;
use flight::{step, Aircraft, MEDIUM};
use math::{vec3, Vec3};

const CALM: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 0.0 };
const RUNWAY: Runway = Runway { threshold: Vec3 { x: 0.0, y: 0.0, z: 0.0 }, heading: 0.0 };
const DELAY: u64 = 50;

/// So many miles south of a runway to the north, and to the right of its line.
fn arrival(ahead: f64, right: f64, feet: f64) -> (Flight, Pilot) {
    let speed = 180.0 * KNOT;
    let targets = Targets { heading: 0.0, turn: Turn::Shortest, altitude: feet * FOOT, speed, approach: None };
    let aircraft = Aircraft::new(vec3(right * MILE, -ahead * MILE, feet * FOOT), 0.0, speed);
    (Flight { aircraft, performance: MEDIUM, targets }, Pilot::new(DELAY))
}

fn run(flight: &mut Flight, pilot: &mut Pilot, from: u64, ticks: u64, is_free: bool) -> Vec<Word> {
    let mut words = Vec::new();
    for tick in from..from + ticks {
        pilot.act(tick, flight, &RUNWAY, is_free, &mut words);
        step(&mut flight.aircraft, &flight.performance, &flight.targets, CALM);
    }
    words
}

#[test]
fn an_order_counts_after_the_pilots_delay() {
    let (mut flight, mut pilot) = arrival(20.0, 5.0, 5000.0);
    let order = Order::Heading { degrees: 90, turn: Turn::Right };
    pilot.hear(0, order);
    assert!(pilot.told(&flight).degrees == 90);
    assert!(run(&mut flight, &mut pilot, 0, DELAY, true).is_empty() && flight.targets.heading == 0.0);
    assert!(run(&mut flight, &mut pilot, DELAY, 1, true) == [Word::Does(order)]);
    assert!(degrees_of(flight.targets.heading) == 90);
}

#[test]
fn a_later_order_of_the_same_kind_replaces_the_first() {
    let (mut flight, mut pilot) = arrival(20.0, 5.0, 5000.0);
    pilot.hear(0, Order::Altitude { feet: 4000 });
    pilot.hear(1, Order::Speed { knots: 200 });
    pilot.hear(2, Order::Altitude { feet: 3000 });
    let words = run(&mut flight, &mut pilot, 0, 60, true);
    assert!(words == [Word::Does(Order::Speed { knots: 200 }), Word::Does(Order::Altitude { feet: 3000 })]);
}

#[test]
fn what_makes_no_sense_is_refused_and_changes_nothing() {
    for (order, why) in [
        (Order::Heading { degrees: 0, turn: Turn::Left }, Refusal::NoSuchHeading),
        (Order::Heading { degrees: u32::MAX, turn: Turn::Left }, Refusal::NoSuchHeading),
        (Order::Altitude { feet: 1999 }, Refusal::TooLow),
        (Order::Altitude { feet: u32::MAX }, Refusal::TooHigh),
        (Order::Speed { knots: 0 }, Refusal::TooSlow),
        (Order::Speed { knots: u32::MAX }, Refusal::TooFast),
    ] {
        let (mut flight, mut pilot) = arrival(20.0, 5.0, 5000.0);
        let before = flight.targets;
        pilot.hear(0, order);
        assert!(pilot.told(&flight).feet == 5000);
        assert!(run(&mut flight, &mut pilot, 0, 60, true) == [Word::Refuses(order, why)]);
        assert!(flight.targets == before);
    }
}

#[test]
fn it_reports_the_localiser_and_lands() {
    let (mut flight, mut pilot) = arrival(12.0, 0.0, 3000.0);
    pilot.hear(0, Order::Approach);
    let words = run(&mut flight, &mut pilot, 0, 20 * 420, true);
    assert!(words == [Word::Does(Order::Approach), Word::Established]);
    assert!(matches!(flight.aircraft.phase, Phase::Ground(_)));
}

#[test]
fn it_goes_around_if_the_runway_is_occupied_or_it_is_too_high() {
    for (feet, is_free, why) in [(3000.0, false, Reason::RunwayOccupied), (9000.0, true, Reason::TooHigh)] {
        let (mut flight, mut pilot) = arrival(12.0, 0.0, feet);
        pilot.hear(0, Order::Approach);
        let words = run(&mut flight, &mut pilot, 0, 20 * 500, is_free);
        assert!(words.last() == Some(&Word::GoesAround(why)));
        assert!(flight.targets.approach.is_none() && flight.aircraft.phase == Phase::Free);
        assert!(flight.aircraft.position.z > 1000.0 * FOOT);
    }
}

#[test]
fn a_heading_takes_it_off_the_localiser_but_not_out_of_an_intercept() {
    let (mut flight, mut pilot) = arrival(15.0, 0.0, 3000.0);
    pilot.hear(0, Order::Approach);
    run(&mut flight, &mut pilot, 0, 100, true);
    assert!(flight.aircraft.phase != Phase::Free);
    pilot.hear(100, Order::Heading { degrees: 90, turn: Turn::Shortest });
    assert!(!pilot.told(&flight).is_cleared);
    run(&mut flight, &mut pilot, 100, 100, true);
    assert!(flight.targets.approach.is_none() && flight.aircraft.phase == Phase::Free);

    let (mut flight, mut pilot) = arrival(15.0, 6.0, 3000.0);
    pilot.hear(0, Order::Approach);
    pilot.hear(0, Order::Heading { degrees: 330, turn: Turn::Shortest });
    run(&mut flight, &mut pilot, 0, 100, true);
    assert!(flight.targets.approach.is_some());
}
