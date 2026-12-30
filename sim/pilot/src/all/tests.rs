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
    let field = Field { runway: RUNWAY, is_free, may_enter: is_free, may_line_up: is_free, has_tower: false, last_look: LAST_LOOK };
    for tick in from..from + ticks {
        pilot.act(tick, flight, &field, &mut words);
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

/// An aircraft in each phase, 8 miles out and on the line where it flies.
fn in_phase(phase: Phase) -> (Flight, Pilot) {
    let (mut flight, pilot) = arrival(8.0, 0.0, 2600.0);
    if phase.is_on_ground() {
        flight.aircraft = Aircraft::holding(RUNWAY);
    }
    if matches!(phase, Phase::Localiser(_) | Phase::GlidePath(_) | Phase::Flare(_) | Phase::Ground(_)) {
        flight.targets.approach = Some(RUNWAY);
    }
    flight.aircraft.phase = phase;
    (flight, pilot)
}

const PHASES: [Phase; 10] = [
    Phase::Free,
    Phase::Localiser(RUNWAY),
    Phase::GlidePath(RUNWAY),
    Phase::Flare(RUNWAY),
    Phase::Ground(RUNWAY),
    Phase::Holding(RUNWAY),
    Phase::TakeOff(RUNWAY),
    Phase::ClimbOut(RUNWAY),
    Phase::LinedUp(RUNWAY),
    Phase::Taxi(RUNWAY),
];

/// What each order does in each phase, in the order of `PHASES`. This is the table.
fn table() -> [(Order, [Option<Refusal>; 10]); 10] {
    use Refusal::{Landing, NotApproaching, NotFlying, NotTaxiing, NotWaiting, OnGlidePath, TakingOff};
    let (landing, flying, waiting) = (Some(Landing), Some(NotFlying), Some(NotWaiting));
    let (taxiing, near) = (Some(NotTaxiing), Some(NotApproaching));
    [
        (Order::Heading { degrees: 90, turn: Turn::Left }, [None, None, None, landing, landing, None, None, None, None, None]),
        (Order::Altitude { feet: 5000 }, [None, None, Some(OnGlidePath), landing, landing, None, None, None, None, None]),
        (Order::Speed { knots: 200 }, [None, None, None, landing, landing, None, None, None, None, None]),
        (Order::Approach, [None, None, None, landing, landing, flying, flying, None, flying, flying]),
        (Order::TakeOff, [waiting, waiting, waiting, landing, landing, None, waiting, waiting, None, waiting]),
        (Order::LineUp, [waiting, waiting, waiting, landing, landing, None, waiting, waiting, waiting, waiting]),
        (Order::Land, [near, None, None, landing, landing, flying, flying, near, flying, flying]),
        (Order::GoAround, [near, None, None, landing, landing, flying, flying, near, flying, flying]),
        (Order::Taxi, [taxiing, taxiing, taxiing, landing, landing, taxiing, taxiing, taxiing, taxiing, None]),
        (Order::Hold, [taxiing, taxiing, taxiing, landing, landing, None, Some(TakingOff), taxiing, None, None]),
    ]
}

/// The targets that an order leads to.
fn after(order: Order, before: Targets, phase: Phase) -> Targets {
    match order {
        Order::Heading { degrees, turn } => Targets {
            heading: wrap_turn(degrees as f64 * DEGREE),
            turn,
            approach: if phase == Phase::Free { before.approach } else { None },
            ..before
        },
        Order::Altitude { feet } => Targets { altitude: feet as f64 * FOOT, ..before },
        Order::Speed { knots } => Targets { speed: knots as f64 * KNOT, ..before },
        Order::Approach => Targets { approach: Some(RUNWAY), ..before },
        Order::GoAround => Targets {
            heading: RUNWAY.heading,
            turn: Turn::Shortest,
            altitude: AROUND_FEET * FOOT,
            speed: AROUND_KNOTS * KNOT,
            approach: None,
        },
        Order::TakeOff | Order::LineUp | Order::Land | Order::Taxi | Order::Hold => before,
    }
}

/// Only what the pilot does, without a step of the flight. The runway is free for those who fly, and nobody may enter it.
fn hear_and_act(flight: &mut Flight, pilot: &mut Pilot, orders: &[Order]) -> Vec<Word> {
    let mut words = Vec::new();
    for &order in orders {
        pilot.hear(0, order);
    }
    pilot.act(DELAY, flight, &Field { runway: RUNWAY, is_free: true, may_enter: false, may_line_up: false, has_tower: false, last_look: LAST_LOOK }, &mut words);
    words.retain(|word| matches!(word, Word::Does(_) | Word::Refuses(..) | Word::GoesAround(Reason::Told)));
    words
}

#[test]
fn each_order_does_what_its_table_says_also_twice() {
    for (order, refusals) in table() {
        for (phase, refusal) in PHASES.into_iter().zip(refusals) {
            let (mut flight, mut pilot) = in_phase(phase);
            let before = flight.targets;
            let answer = match refusal {
                Some(why) => Word::Refuses(order, why),
                None if order == Order::GoAround => Word::GoesAround(Reason::Told),
                None => Word::Does(order),
            };
            let wanted = if refusal.is_some() { before } else { after(order, before, phase) };
            assert!(hear_and_act(&mut flight, &mut pilot, &[order]) == [answer]);
            // On the free runway it goes at once.
            let is_off = (order, phase) == (Order::TakeOff, Phase::LinedUp(RUNWAY));
            assert!(flight.targets == wanted && flight.aircraft.phase == if is_off { Phase::TakeOff(RUNWAY) } else { phase });
            let told = pilot.told(&flight);
            let is_it = |what: Order| order == what && refusal.is_none();
            assert!((told.is_released, told.may_line_up, told.may_land, told.may_taxi)
                == (is_it(Order::TakeOff), is_it(Order::LineUp), is_it(Order::Land), is_it(Order::Taxi)));
            if is_off || (order == Order::GoAround && refusal.is_none()) {
                continue;
            }
            assert!(hear_and_act(&mut flight, &mut pilot, &[order, order]) == [answer]);
            assert!(flight.targets == wanted && flight.aircraft.phase == phase);
        }
    }
}

#[test]
fn of_two_orders_that_conflict_the_later_one_counts() {
    let pairs = [
        (Order::Heading { degrees: 90, turn: Turn::Left }, Order::Heading { degrees: 200, turn: Turn::Right }),
        (Order::Altitude { feet: 5000 }, Order::Altitude { feet: 3000 }),
        (Order::Speed { knots: 200 }, Order::Speed { knots: 170 }),
    ];
    for (first, second) in pairs {
        let (mut flight, mut pilot) = in_phase(Phase::Free);
        let before = flight.targets;
        // Before the pilot has done the first one, and after.
        assert!(hear_and_act(&mut flight, &mut pilot, &[first, second]) == [Word::Does(second)]);
        assert!(flight.targets == after(second, before, Phase::Free));
        hear_and_act(&mut flight, &mut pilot, &[first]);
        assert!(flight.targets == after(first, before, Phase::Free));
        hear_and_act(&mut flight, &mut pilot, &[second]);
        assert!(flight.targets == after(second, before, Phase::Free));
    }
}

#[test]
fn it_takes_off_once_the_runway_is_free() {
    let (mut flight, mut pilot) = in_phase(Phase::Holding(RUNWAY));
    pilot.hear(0, Order::TakeOff);
    assert!(run(&mut flight, &mut pilot, 0, 1000, false) == [Word::Does(Order::TakeOff)]);
    assert!(flight.aircraft.phase == Phase::Holding(RUNWAY));
    assert!(run(&mut flight, &mut pilot, 1000, 2000, true) == [Word::Airborne { feet: 2600 }]);
    assert!(flight.aircraft.phase == Phase::Free);
}

/// Somebody plays the tower.
fn play_tower(flight: &mut Flight, pilot: &mut Pilot, from: u64, ticks: u64, may_enter: bool, may_line_up: bool) -> Vec<Word> {
    let mut words = Vec::new();
    let field = Field { runway: RUNWAY, is_free: may_enter, may_enter, may_line_up, has_tower: true, last_look: LAST_LOOK };
    for tick in from..from + ticks {
        pilot.act(tick, flight, &field, &mut words);
        step(&mut flight.aircraft, &flight.performance, &flight.targets, CALM);
    }
    words
}

#[test]
fn with_a_tower_nobody_lands_without_a_clearance() {
    for is_cleared in [false, true] {
        let (mut flight, mut pilot) = arrival(12.0, 0.0, 3000.0);
        pilot.hear(0, Order::Approach);
        if is_cleared {
            pilot.hear(200, Order::Land);
        }
        let words = play_tower(&mut flight, &mut pilot, 0, 20 * 420, true, true);
        assert!(matches!(flight.aircraft.phase, Phase::Ground(_)) == is_cleared && pilot.may_land() == is_cleared);
        assert!(words.contains(&Word::GoesAround(Reason::NotCleared)) != is_cleared);
    }
}

#[test]
fn going_around_or_a_heading_takes_the_clearance_to_land_away() {
    for order in [Order::GoAround, Order::Heading { degrees: 90, turn: Turn::Shortest }] {
        let (mut flight, mut pilot) = in_phase(Phase::GlidePath(RUNWAY));
        pilot.hear(0, Order::Land);
        play_tower(&mut flight, &mut pilot, 0, 100, true, true);
        assert!(pilot.may_land());
        pilot.hear(100, order);
        assert!(!pilot.told(&flight).may_land || order != Order::GoAround);
        play_tower(&mut flight, &mut pilot, 100, 100, true, true);
        assert!(!pilot.may_land() && flight.targets.approach.is_none());
    }
}

#[test]
fn it_lines_up_waits_and_goes_when_it_is_told() {
    let (mut flight, mut pilot) = in_phase(Phase::Holding(RUNWAY));
    pilot.hear(0, Order::LineUp);
    // Somebody is about to land, and then rolls out ahead.
    assert!(play_tower(&mut flight, &mut pilot, 0, 400, false, false) == [Word::Does(Order::LineUp)]);
    assert!(flight.aircraft.phase == Phase::Holding(RUNWAY));
    assert!(play_tower(&mut flight, &mut pilot, 400, 1000, false, true).is_empty());
    assert!(flight.aircraft.phase == Phase::LinedUp(RUNWAY) && flight.aircraft.airspeed == 0.0);
    assert!(flight.aircraft.position.x.abs() < 1.0 && flight.aircraft.position.y.abs() < 1.0);
    // Cleared too early, it waits until the runway is free.
    pilot.hear(1400, Order::TakeOff);
    play_tower(&mut flight, &mut pilot, 1400, 200, false, true);
    assert!(flight.aircraft.phase == Phase::LinedUp(RUNWAY));
    pilot.hear(1600, Order::Hold);
    play_tower(&mut flight, &mut pilot, 1600, 100, false, true);
    play_tower(&mut flight, &mut pilot, 1700, 100, true, true);
    assert!(flight.aircraft.phase == Phase::LinedUp(RUNWAY) && !pilot.is_released());
    pilot.hear(1800, Order::TakeOff);
    play_tower(&mut flight, &mut pilot, 1800, 1500, true, true);
    assert!(!flight.aircraft.phase.is_on_ground());
}

#[test]
fn typed_orders_are_read() {
    let left = Order::Heading { degrees: 270, turn: Turn::Left };
    let call = |code: &str, number| Some(Called { code: String::from(code), number });
    for (text, wanted, orders) in [
        ("MWE308 L270 ILS", call("MWE", 308), vec![left, Order::Approach]),
        ("  mwe 308\tl270 ", call("MWE", 308), vec![left]),
        ("308 A40 S180", call("", 308), vec![Order::Altitude { feet: 4000 }, Order::Speed { knots: 180 }]),
        ("a4000", None, vec![Order::Altitude { feet: 4000 }]),
        ("FLK7 GO", call("FLK", 7), vec![Order::TakeOff]),
        ("FLK7 lineup", call("FLK", 7), vec![Order::LineUp]),
        ("ils land", None, vec![Order::Approach, Order::Land]),
        ("7 around", call("", 7), vec![Order::GoAround]),
        ("7 TAXI", call("", 7), vec![Order::Taxi]),
        ("HOLD", None, vec![Order::Hold]),
        ("R005 H360", None, vec![Order::Heading { degrees: 5, turn: Turn::Right }, Order::Heading { degrees: 360, turn: Turn::Shortest }]),
    ] {
        assert!(read(text) == Ok(Typed { call: wanted, orders }));
    }
    let unknown = |word: &str| Err(Mistake::Unknown(String::from(word)));
    assert!(read(" \n") == Err(Mistake::Nothing) && read("MWE308") == Err(Mistake::NoOrder) && read("MWE 308") == Err(Mistake::NoOrder));
    assert!(read("MWE308 X12") == unknown("X12") && read("L27O") == unknown("L27O") && read("hello") == unknown("HELLO"));
    assert!(read("H-5") == unknown("H-5") && read("A99999999999") == unknown("A99999999999"));
}

#[test]
fn any_text_is_fine() {
    const LETTERS: [char; 24] =
        ['M', 'w', 'E', '3', '0', '8', ' ', ' ', 'L', 'R', 'A', 'S', 'I', 'G', 'O', '9', '-', '.', 'ö', '€', '\u{0}', '\n', '\u{1F6EB}', '٣'];
    let mut word = 11u64;
    let (mut flight, mut pilot) = in_phase(Phase::Free);
    let mut understood = 0;
    for _ in 0..20_000 {
        // Every second one begins as an order does.
        let mut text = String::from(if word >> 63 == 0 { "" } else { "MWE308 A3" });
        word = word.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        for i in 0..(word >> 40) % 14 {
            word = word.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407 + i);
            text.push(LETTERS[((word >> 33) % 24) as usize]);
        }
        if let Ok(typed) = read(&text) {
            understood += 1;
            assert!(!typed.orders.is_empty());
            assert!(!hear_and_act(&mut flight, &mut pilot, &typed.orders).is_empty());
        }
    }
    assert!(understood > 100);
}
