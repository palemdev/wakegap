use super::*;
use flight::{HEAVY, LIGHT, MEDIUM};
use math::ZERO;

fn call(number: u32) -> CallSign {
    CallSign { code: "TST", spoken: "Test", number }
}

fn arrival(number: u32, bearing: u32, miles: u32, feet: u32) -> Planned {
    Planned { second: 0, call: call(number), performance: MEDIUM, way: Way::In { bearing, miles, feet, knots: 200 } }
}

fn departure(number: u32, performance: flight::Performance, gate: usize) -> Planned {
    Planned { second: 0, call: call(number), performance, way: Way::Out { gate } }
}

fn shift(timetable: &[Planned]) -> Shift {
    Shift::new(moorfeld().unwrap(), timetable, &[])
}

fn run(shift: &mut Shift, seconds: u64) {
    for _ in 0..seconds * SECOND {
        shift.step();
    }
}

#[test]
fn whoever_is_never_told_anything_leaves() {
    let mut shift = Shift::first();
    run(&mut shift, 3600);
    assert!(shift.is_over() && shift.lost == 8 && shift.landed == 0);
}

#[test]
fn whoever_is_cleared_lands_and_frees_the_runway() {
    let mut shift = shift(&[arrival(1, 60, 20, 3000)]);
    run(&mut shift, 1);
    assert!(shift.instruct(0, Order::Approach) && !shift.instruct(1, Order::Approach));
    run(&mut shift, 900);
    assert!(shift.is_over() && shift.landed == 1 && shift.lost == 0 && shift.incidents.is_empty());
}

#[test]
fn one_meeting_is_one_incident_with_an_end() {
    // Head on, and one above the other in the second pair.
    let mut near = shift(&[arrival(1, 90, 20, 5000), arrival(2, 270, 20, 5900)]);
    let mut above = shift(&[arrival(1, 90, 20, 5000), arrival(2, 270, 20, 6000)]);
    run(&mut near, 1200);
    run(&mut above, 1200);
    assert!(above.incidents.is_empty());
    assert!(near.incidents.len() == 1);
    let incident = near.incidents[0];
    assert!(incident.between == (0, 1));
    // They close at some 430 kt, so 6 miles take 50 s.
    let ticks = incident.to.unwrap() - incident.from;
    assert!(ticks > 40 * SECOND && ticks < 60 * SECOND);
    assert!(!near.is_too_close(0));
}

#[test]
fn too_little_room_on_final_sends_the_second_one_around() {
    let mut shift = shift(&[arrival(1, 60, 20, 3000), arrival(2, 60, 21, 3000)]);
    run(&mut shift, 1);
    shift.instruct(0, Order::Approach);
    shift.instruct(1, Order::Approach);
    run(&mut shift, 700);
    assert!(shift.landed == 1 && shift.gone_around == 1 && shift.incidents.len() == 1);
}

#[test]
fn the_same_orders_give_the_same_shift() {
    let mut hashes = Vec::new();
    for _ in 0..2 {
        let mut shift = Shift::first();
        run(&mut shift, 30);
        shift.instruct(0, Order::Heading { degrees: 200, turn: Turn::Left });
        shift.instruct(0, Order::Altitude { feet: 4000 });
        run(&mut shift, 500);
        hashes.push(shift.hash());
    }
    assert!(hashes[0] == hashes[1]);
}

#[test]
fn our_own_files_are_right() {
    let airport = moorfeld().unwrap();
    assert!(airport.runway == Airport::bare().runway && airport.gates.len() == 7 && airport.high_ground.len() == 2);
    let fleet = fleet().unwrap();
    assert!(fleet.kinds[1] == MEDIUM || (fleet.kinds[1].approach_speed - MEDIUM.approach_speed).abs() < 0.01);
    for text in SHIFTS {
        let plan = plan(text).unwrap();
        for seed in 0..50 {
            let timetable = timetable(&plan, &airport, &fleet, seed);
            assert!(timetable.windows(2).all(|pair| pair[0].second <= pair[1].second));
            let hours = plan.minutes / 60.0;
            let wanted = hours * (plan.arrivals + plan.departures);
            assert!((timetable.len() as f64 - wanted).abs() <= 0.25 * wanted + 1.0);
            for (i, one) in timetable.iter().enumerate() {
                // The pilots' voices know no others.
                assert!((LEAST_NUMBER..LEAST_NUMBER + NUMBERS as u32).contains(&one.call.number));
                assert!(timetable[..i].iter().all(|other| other.call.number != one.call.number));
            }
        }
        assert!(timetable(&plan, &airport, &fleet, 1) == timetable(&plan, &airport, &fleet, 1));
        assert!(timetable(&plan, &airport, &fleet, 1) != timetable(&plan, &airport, &fleet, 2));
    }
    assert!(Shift::load(SHIFTS.len(), 1).is_err());
}

#[test]
fn broken_files_are_refused_with_the_line() {
    let good = SHIFTS[0];
    let line = |text: &str| plan(text).map_err(|error| error.line).err();
    assert!(line(&good.replace("minutes = 30", "minutes = -1")) == Some(4));
    assert!(line(&good.replace("arrivals = 18", "arrivals = 1e9")).is_some());
    assert!(line(&good.replace("20, 280, 14", "0, 280, 14")).is_some());
    assert!(line(&good.replace("light = 2", "light = 0").replace("medium = 5", "medium = 0").replace("heavy = 3", "heavy = 0")) == Some(0));
    assert!(airport("").is_err() && aircraft("[aircraft]\nwake = light\nclimb = 1").is_err());
    // Any part of a file, and any of its lines twice.
    for cut in 0..good.len() {
        if let Some(text) = good.get(..cut) {
            let _ = plan(text);
            let _ = plan(&format!("{text}\n{good}"));
        }
    }
}

#[test]
fn high_ground_is_where_its_corners_say() {
    let ground = HighGround { corners: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [5.0, 4.0], [0.0, 10.0]], lowest: 5000 };
    for (place, is_below) in [([1.0, 1.0], true), ([5.0, 3.0], true), ([5.0, 6.0], false), ([9.0, 7.0], true), ([-1.0, 5.0], false), ([11.0, 0.0], false)] {
        assert!(ground.is_below(place) == is_below);
    }
    assert!(!HighGround { corners: Vec::new(), lowest: 5000 }.is_below([0.0, 0.0]));
}

#[test]
fn whoever_flies_low_over_high_ground_is_reported_once() {
    // From the north-west, right over it.
    for (feet, count) in [(5900, 1), (6000, 0)] {
        let mut shift = shift(&[arrival(1, 320, 28, feet)]);
        run(&mut shift, 600);
        assert!(shift.incidents.len() == count);
        assert!(shift.incidents.iter().all(|incident| incident.kind == Kind::Ground && incident.between == (0, 0) && incident.to.is_some()));
    }
}

#[test]
fn a_departure_waits_takes_off_and_leaves_by_its_gate() {
    for (degrees, feet, is_right) in [(245, 12_000, true), (285, 12_000, false), (245, 6_000, false)] {
        let mut shift = shift(&[departure(1, MEDIUM, 5)]);
        run(&mut shift, 100);
        assert!(shift.craft[0].is_waiting() && shift.done.is_empty());
        for order in [Order::Heading { degrees, turn: Turn::Shortest }, Order::Altitude { feet }, Order::TakeOff] {
            shift.instruct(0, order);
        }
        run(&mut shift, 900);
        assert!(shift.is_over() && shift.departed == is_right as u32 && shift.lost == !is_right as u32);
        assert!(shift.done.len() == 1 && shift.done[0].delay >= 100 && shift.done[0].delay < 106);
        assert!(shift.incidents.is_empty());
    }
}

#[test]
fn a_take_off_into_a_wake_is_reported() {
    for (ahead, wait, count) in [(HEAVY, 60, 1), (HEAVY, 121, 0), (MEDIUM, 90, 0)] {
        let mut shift = shift(&[departure(1, ahead, 5), departure(2, MEDIUM, 5)]);
        shift.step();
        shift.instruct(0, Order::TakeOff);
        run(&mut shift, 10);
        // They climb out differently, so that only the runway counts here.
        shift.instruct(0, Order::Altitude { feet: 12_000 });
        run(&mut shift, wait - 10);
        assert!((shift.wake_wait(&shift.craft[1]) > 5) == (count > 0));
        shift.instruct(1, Order::TakeOff);
        shift.instruct(1, Order::Heading { degrees: 180, turn: Turn::Left });
        run(&mut shift, 60);
        let wakes = shift.incidents.iter().filter(|incident| incident.kind == Kind::Wake).count();
        assert!(wakes == count);
    }
}

#[test]
fn the_runway_never_has_two_aircraft() {
    // Arrivals close behind each other, and departures that are all cleared at once.
    let mut timetable = Vec::new();
    for i in 0..6 {
        timetable.push(arrival(i, 60, 16 + 3 * i, 3000));
        timetable.push(departure(20 + i, MEDIUM, 5));
    }
    let mut shift = shift(&timetable);
    shift.step();
    for id in 0..12 {
        shift.instruct(id, if id % 2 == 0 { Order::Approach } else { Order::TakeOff });
    }
    for _ in 0..1500 * SECOND {
        shift.step();
        assert!(shift.craft.iter().filter(|craft| craft.is_on_runway()).count() <= 1);
    }
    assert!(shift.landed + shift.gone_around >= 6 && shift.done.iter().any(|done| !done.is_arrival));
}

/// Two on the same localiser, the second so many metres behind the first.
fn pair_on_final(ahead: flight::Performance, behind: flight::Performance, metres: f64) -> Vec<Kind> {
    let runway = Runway { threshold: ZERO, heading: 0.0 };
    let craft = |id: Id, performance, y: f64| {
        let mut aircraft = Aircraft::new(vec3(0.0, y, 1000.0 - 0.05 * y), 0.0, 80.0);
        aircraft.phase = Phase::GlidePath(runway);
        let targets = Targets { heading: 0.0, turn: Turn::Shortest, altitude: 1000.0, speed: 80.0, approach: Some(runway) };
        Craft { id, call: call(id), flight: Flight { aircraft, performance, targets }, pilot: Pilot::new(0), taxi: None, gate: None, came: 0, least: 0.0 }
    };
    // The one ahead has the higher number, since that mustn't matter.
    let (one, other) = (craft(8, ahead, -10_000.0), craft(3, behind, -10_000.0 - metres));
    judging::judge(&[&other, &one], |_| 0).into_values().collect()
}

#[test]
fn the_wake_on_final_goes_by_the_table() {
    let miles = [[0, 0, 0, 0], [5, 0, 0, 0], [6, 5, 4, 0], [8, 7, 5, 0]];
    let kinds = [LIGHT, MEDIUM, HEAVY, flight::SUPER];
    for i in 0..4 {
        for j in 0..4 {
            let limit = miles[i][j] as f64 * MILE;
            for (metres, is_wrong) in [(limit - 1.0, true), (limit, false), (limit + 1.0, false)] {
                if limit > 0.0 {
                    let wanted = if is_wrong { vec![Kind::Wake] } else { Vec::new() };
                    assert!(pair_on_final(kinds[i], kinds[j], metres) == wanted);
                }
            }
            assert!(pair_on_final(kinds[i], kinds[j], 3.0 * MILE - 1.0) == [Kind::Near]);
        }
    }
}

#[test]
fn a_wake_is_met_directly_behind_and_not_beside_or_above() {
    let heavy = Planned { performance: HEAVY, ..arrival(1, 60, 20, 5000) };
    for (bearing, miles, feet, count) in [(60, 24, 5000, 1), (60, 24, 4100, 1), (60, 24, 4000, 0), (60, 24, 5900, 0), (60, 26, 5000, 0), (69, 24, 5000, 0)] {
        let mut shift = shift(&[heavy, arrival(2, bearing, miles, feet)]);
        run(&mut shift, 10);
        assert!(shift.incidents.len() == count && shift.incidents.iter().all(|incident| incident.kind == Kind::Wake));
    }
}

#[test]
fn the_wind_turns_and_is_stronger_higher_up() {
    let winds = [Wind::from(1.0, 360.0, 10.0), Wind::from(3.0, 90.0, 10.0)];
    let mut shift = Shift::new(Airport::bare(), &[arrival(1, 60, 20, 5000)], &winds);
    shift.step();
    assert!(spoken(shift.ground_wind) == (360, 10));
    let (low, high) = (shift.wind_at(0.0), shift.wind_at(9000.0));
    assert!(low == shift.ground_wind && (high.y - 2.0 * low.y).abs() < 1e-9);
    run(&mut shift, 120);
    assert!(spoken(shift.ground_wind) == (45, 7));
    run(&mut shift, 120);
    assert!(spoken(shift.ground_wind) == (90, 10));
}

#[test]
fn a_shift_can_be_replayed_and_any_orders_are_fine() {
    let mut word = 5u64;
    let mut next = |limit: u64| {
        word = word.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (word >> 33) % limit
    };
    for number in 0..SHIFTS.len() {
        let mut shift = Shift::load(number, 3).unwrap();
        for _ in 0..1200 {
            for _ in 0..next(3) {
                let order = match next(13) {
                    0 => Order::Heading { degrees: next(1 << 32) as u32, turn: Turn::Left },
                    1 => Order::Heading { degrees: next(400) as u32, turn: Turn::Right },
                    2 => Order::Altitude { feet: next(1 << 32) as u32 },
                    3 => Order::Altitude { feet: next(13_000) as u32 },
                    4 => Order::Speed { knots: next(400) as u32 },
                    5 => Order::Speed { knots: u32::MAX },
                    6 => Order::Approach,
                    7 => Order::TakeOff,
                    8 => Order::LineUp,
                    9 => Order::Land,
                    10 => Order::GoAround,
                    11 => Order::Hold,
                    _ => Order::Taxi,
                };
                shift.instruct(next(12) as Id, order);
            }
            for _ in 0..next(60) {
                shift.step();
                check_ground(&shift);
            }
        }
        let again = shift.replay();
        assert!(again.hash() == shift.hash() && again == shift);
    }
}

#[test]
fn a_number_alone_calls_whoever_has_it() {
    let mut shift = shift(&[arrival(7, 60, 20, 5000), arrival(8, 90, 20, 5000)]);
    shift.step();
    let called = |code: &str, number| Called { code: String::from(code), number };
    assert!(shift.called(&called("", 8)) == Some(1) && shift.called(&called("TST", 7)) == Some(0));
    assert!(shift.called(&called("MWE", 7)).is_none() && shift.called(&called("", 9)).is_none());
}

#[test]
fn a_landing_behind_a_take_off_is_not_compared_but_going_around_is() {
    let runway = Runway { threshold: ZERO, heading: 0.0 };
    let craft = |id: Id, y: f64, z: f64, phase| {
        let mut aircraft = Aircraft::new(vec3(0.0, y, z), 0.0, 80.0);
        aircraft.phase = phase;
        let targets = Targets { heading: 0.0, turn: Turn::Shortest, altitude: 1000.0, speed: 80.0, approach: None };
        Craft { id, call: call(id), flight: Flight { aircraft, performance: HEAVY, targets }, pilot: Pilot::new(0), taxi: None, gate: None, came: 0, least: 0.0 }
    };
    let away = craft(0, 2_500.0, 250.0, Phase::ClimbOut(runway));
    for (y, phase, wrong) in [(-3_000.0, Phase::GlidePath(runway), None), (-3_000.0, Phase::Free, Some(Kind::Near)), (-4_500.0, Phase::Free, Some(Kind::Wake))] {
        let found = judging::judge(&[&away, &craft(1, y, 200.0, phase)], |_| 0);
        assert!(found.into_values().next() == wrong);
    }
}

#[test]
fn a_meeting_is_foreseen_and_an_order_averts_it() {
    // Head on at the same height.
    let mut shift = shift(&[arrival(1, 90, 12, 5000), arrival(2, 270, 12, 5000)]);
    let mut warned = 0;
    for _ in 0..300 {
        run(&mut shift, 1);
        if !shift.incidents.is_empty() {
            break;
        }
        let looming = shift.looming();
        assert!(looming.len() <= 1 && (warned == 0 || looming.len() == 1));
        warned += looming.len();
    }
    // Every second of the last minute, and nothing once it is so.
    assert!(shift.incidents.len() == 1 && warned >= 54 && warned <= 60 && shift.looming().is_empty());

    let mut shift = self::shift(&[arrival(1, 90, 8, 5000), arrival(2, 270, 8, 5000)]);
    // 13 miles to go at some 430 kt, so 109 s.
    run(&mut shift, 60);
    assert!(shift.looming().len() == 1 && shift.looming()[0].kind == Kind::Near);
    shift.instruct(0, Order::Altitude { feet: 7000 });
    run(&mut shift, 10);
    assert!(shift.looming().is_empty());
}

#[test]
fn gaps_on_final_go_from_the_runway_outwards() {
    let mut shift = shift(&[arrival(1, 60, 18, 3000), Planned { performance: HEAVY, ..arrival(2, 60, 12, 3000) }]);
    run(&mut shift, 1);
    assert!(shift.gaps().is_empty() && shift.next_on_final().is_none());
    shift.instruct(0, Order::Approach);
    shift.instruct(1, Order::Approach);
    run(&mut shift, 10);
    let gaps = shift.gaps();
    assert!(gaps.len() == 1 && (gaps[0].ahead, gaps[0].behind, gaps[0].needed) == (1, 0, 5.0) && (gaps[0].miles - 6.0).abs() < 0.2);
    assert!(shift.next_on_final().is_some_and(|miles| miles > 11.0 && miles < 12.0));
}

/// Whatever is ordered: nobody touches anybody on the ground, and two who may use the runway at once are reported.
fn check_ground(shift: &Shift) {
    let on_ground: Vec<Vec3> = shift.craft.iter().filter(|craft| craft.is_on_ground()).map(|craft| craft.flight.aircraft.position).collect();
    let runway = shift.airport.runway;
    let still = shift.parked.iter().map(|parked| on_stand(&runway, parked.stand).0);
    let all: Vec<Vec3> = on_ground.into_iter().chain(still).collect();
    for i in 0..all.len() * shift.has_tower as usize {
        for j in 0..i {
            assert!((all[i] - all[j]).length() > 55.0);
        }
    }
    let uses = shift.runway_uses();
    for (i, one) in uses.iter().enumerate() {
        for other in &uses[..i] {
            let between = (one.id.min(other.id), one.id.max(other.id));
            let is_reported = shift.incidents.iter().any(|incident| {
                incident.kind == Kind::Runway && incident.between == between && incident.to.is_none()
            });
            assert!(is_reported == occupancy::clashes(one.kind, other.kind));
        }
    }
    // Nobody is on the runway without being in the list.
    let is_listed = |craft: &Craft| uses.iter().any(|used| used.id == craft.id);
    assert!(!shift.has_tower || shift.craft.iter().all(|craft| !craft.is_on_runway() || is_listed(craft)));
}

fn with_tower(timetable: &[Planned]) -> Shift {
    shift(timetable).with_tower()
}

#[test]
fn with_a_tower_an_arrival_lands_vacates_and_taxies_to_a_stand() {
    let mut shift = with_tower(&[arrival(1, 60, 20, 3000)]);
    run(&mut shift, 1);
    shift.instruct(0, Order::Approach);
    run(&mut shift, 200);
    assert!(shift.craft[0].waits_for() == Some(Order::Land) || shift.craft[0].flight.aircraft.phase != Phase::Free);
    shift.instruct(0, Order::Land);
    while shift.landed == 0 {
        shift.step();
        assert!(shift.tick < 1_000 * SECOND);
    }
    run(&mut shift, 60);
    assert!(shift.craft[0].waits_for() == Some(Order::Taxi) && shift.runway_uses().is_empty() && shift.done.is_empty());
    shift.instruct(0, Order::Taxi);
    run(&mut shift, 300);
    assert!(shift.is_over() && shift.parked.len() == 1 && shift.done.len() == 1 && shift.done[0].is_arrival);
    assert!(shift.incidents.is_empty() && shift.gone_around == 0);
}

#[test]
fn with_a_tower_nobody_lands_without_being_cleared() {
    let mut shift = with_tower(&[arrival(1, 60, 20, 3000)]);
    run(&mut shift, 1);
    shift.instruct(0, Order::Approach);
    run(&mut shift, 700);
    assert!(shift.gone_around == 1 && shift.landed == 0);
}

#[test]
fn a_departure_goes_from_its_stand_into_the_air() {
    let mut shift = with_tower(&[departure(1, MEDIUM, 5), departure(2, HEAVY, 5)]);
    assert!(shift.parked.len() == 2);
    shift.step();
    assert!(shift.parked.is_empty() && shift.craft.iter().all(|craft| craft.waits_for() == Some(Order::Taxi)));
    run(&mut shift, 300);
    shift.instruct(0, Order::Taxi);
    shift.instruct(1, Order::Taxi);
    run(&mut shift, 400);
    assert!(shift.craft[0].is_waiting() && !shift.craft[1].is_waiting());
    shift.instruct(0, Order::LineUp);
    run(&mut shift, 60);
    // The second one has moved up.
    assert!(shift.craft[0].waits_for() == Some(Order::TakeOff) && shift.craft[1].is_waiting());
    shift.instruct(0, Order::TakeOff);
    run(&mut shift, 60);
    assert!(!shift.craft[0].is_on_ground() && shift.incidents.is_empty());
    // It waited for some 300 s at its stand and 60 on the runway, and what taxiing takes doesn't count.
    assert!(shift.done.len() == 1 && shift.done[0].delay > 320 && shift.done[0].delay < 520);
}

#[test]
fn two_on_the_runway_at_once_are_one_incident_and_behind_somebody_is_none() {
    for (second, count) in [(Order::TakeOff, 1), (Order::LineUp, 0)] {
        let mut shift = with_tower(&[departure(1, MEDIUM, 5), departure(2, MEDIUM, 5)]);
        shift.step();
        shift.instruct(0, Order::Taxi);
        shift.instruct(1, Order::Taxi);
        run(&mut shift, 600);
        shift.instruct(0, Order::LineUp);
        run(&mut shift, 40);
        shift.instruct(0, Order::TakeOff);
        run(&mut shift, 10);
        shift.instruct(1, second);
        run(&mut shift, 8);
        assert!(shift.incidents.len() == count && shift.incidents.iter().all(|incident| incident.kind == Kind::Runway));
        assert!(shift.is_too_close(0) == (count > 0));
        run(&mut shift, 60);
        // It ends once the first one is in the air.
        assert!(shift.incidents.iter().all(|incident| incident.to.is_some()));
    }
}

#[test]
fn a_departure_takes_an_aircraft_that_has_landed() {
    let mut timetable = vec![arrival(9, 60, 12, 3000)];
    for i in 0..6 {
        timetable.push(departure(20 + i, MEDIUM, 5));
    }
    timetable.push(Planned { second: 900, performance: HEAVY, ..departure(30, MEDIUM, 5) });
    let mut shift = with_tower(&timetable);
    run(&mut shift, 1);
    shift.instruct(0, Order::Approach);
    run(&mut shift, 100);
    shift.instruct(0, Order::Land);
    run(&mut shift, 330);
    shift.instruct(0, Order::Taxi);
    run(&mut shift, 300);
    assert!(shift.parked.len() == 1 && shift.find(7).is_none());
    run(&mut shift, 300);
    // The one that landed was medium, and the timetable's heavy one goes with it.
    assert!(shift.parked.is_empty() && shift.find(7).is_some_and(|craft| craft.flight.performance == MEDIUM && craft.call.number == 30));
}

#[test]
fn the_sky_changes_evenly_between_its_rows() {
    let skies = [Sky { second: 60.0, visibility: 10_000.0, rain: 0.0 }, Sky { second: 120.0, visibility: 1_000.0, rain: 1.0 }];
    let at = |second| sky::sky_at(&skies, second);
    assert!(at(0.0).visibility == 10_000.0 && at(500.0).visibility == 1_000.0 && at(500.0).rain == 1.0);
    assert!((at(90.0).rain - 0.5).abs() < 1e-9 && at(90.0).visibility < 2_000.0);
    assert!((60..120).all(|second| at(second as f64 + 1.0).visibility <= at(second as f64).visibility));
    assert!(sky::sky_at(&[], 7.0) == Sky { second: 7.0, visibility: CLEAR, rain: 0.0 });
}

#[test]
fn broken_skies_are_refused_with_the_line() {
    let good = SHIFTS[5];
    let line = |text: &str| plan(text).map_err(|error| error.line).err();
    assert!(line(good).is_none());
    for (row, broken) in [("16, 600, 0", "16, 0, 0"), ("16, 600, 0", "16, nan, 0"), ("16, 600, 0", "16, 600, 1.1"), ("16, 600, 0", "10, 600, 0"), ("start = 4.5", "start = 25")] {
        let number = good.lines().position(|one| one.starts_with(row)).map(|i| i + 1);
        assert!(number.is_some() && line(&good.replace(row, broken)) == number);
    }
}

fn in_weather(timetable: &[Planned], visibility: f64, rain: f64) -> Shift {
    with_tower(timetable).with_sky(12.0, &[Sky { second: 0.0, visibility, rain }])
}

/// Cleared, and how far the only aircraft rolls until it is as slow as somebody who taxies.
fn roll(rain: f64) -> f64 {
    let mut shift = in_weather(&[arrival(1, 60, 20, 3000)], CLEAR, rain);
    run(&mut shift, 1);
    shift.instruct(0, Order::Approach);
    run(&mut shift, 200);
    shift.instruct(0, Order::Land);
    let mut from = None;
    for _ in 0..1_000 * SECOND {
        shift.step();
        let aircraft = &shift.craft[0].flight.aircraft;
        if matches!(aircraft.phase, Phase::Ground(_)) {
            let from = *from.get_or_insert(aircraft.position);
            if aircraft.airspeed < 35.0 {
                return (aircraft.position - from).length();
            }
        }
    }
    f64::NAN
}

#[test]
fn a_wet_runway_takes_longer() {
    let (dry, wet) = (roll(0.0), roll(0.8));
    assert!(wet > 1.3 * dry && wet < 1.8 * dry);
}

/// How far from the threshold it goes around without a clearance.
fn turns_away(visibility: f64) -> f64 {
    let mut shift = in_weather(&[arrival(1, 60, 20, 3000)], visibility, 0.0);
    run(&mut shift, 1);
    shift.instruct(0, Order::Approach);
    while shift.gone_around == 0 && shift.tick < 1_000 * SECOND {
        shift.step();
    }
    (shift.craft[0].flight.aircraft.position - shift.airport.runway.threshold).length()
}

#[test]
fn in_fog_one_has_to_be_cleared_two_miles_before() {
    let (fine, fog) = (turns_away(CLEAR), turns_away(400.0));
    assert!((fine - LAST_LOOK).abs() < 50.0 && (fog - LOW_LAST_LOOK).abs() < 50.0);
}

#[test]
fn rules_do_not_change_for_whoever_is_near() {
    let mut weather = Weather::new(6.0, &[Sky { second: 0.0, visibility: 5_000.0, rain: 0.0 }, Sky { second: 10.0, visibility: 500.0, rain: 0.0 }]);
    weather.pass(20, true);
    assert!(!weather.is_low && weather.now.visibility == 500.0);
    weather.pass(21, false);
    assert!(weather.is_low);
}

#[test]
fn the_same_shift_again_has_the_same_weather() {
    let mut shift = Shift::load(4, 3).unwrap();
    assert!(shift.hour() == 19.6);
    let first = shift.again();
    run(&mut shift, 1_500);
    assert!(shift.wetness() > 0.9);
    assert!(shift.sky().rain > 0.4 && shift.hour() > 20.0);
    assert!(first.sky().rain == 0.0);
    assert!(shift.again() == first);
}
