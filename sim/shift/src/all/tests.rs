use super::*;
use flight::MEDIUM;

fn arrival(number: u32, bearing: u32, feet: u32) -> Arrival {
    Arrival { second: 0, call: CallSign { code: "TST", spoken: "Test", number }, performance: MEDIUM, bearing, miles: 20, feet, knots: 200 }
}

fn shift(timetable: &[Arrival]) -> Shift {
    Shift::new(MOORFELD, timetable, vec3(0.0, 0.0, 0.0))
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
    let mut shift = shift(&[arrival(1, 60, 3000)]);
    run(&mut shift, 1);
    assert!(shift.instruct(0, Order::Approach) && !shift.instruct(1, Order::Approach));
    run(&mut shift, 900);
    assert!(shift.is_over() && shift.landed == 1 && shift.lost == 0 && shift.incidents.is_empty());
}

#[test]
fn one_meeting_is_one_incident_with_an_end() {
    // Head on, and one above the other in the second pair.
    let mut near = shift(&[arrival(1, 90, 5000), arrival(2, 270, 5900)]);
    let mut above = shift(&[arrival(1, 90, 5000), arrival(2, 270, 6000)]);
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
    let mut shift = shift(&[arrival(1, 60, 3000), Arrival { miles: 21, ..arrival(2, 60, 3000) }]);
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
