use super::*;

fn play(mut shift: Shift) -> Shift {
    let mut controller = Controller::new();
    while !shift.is_over() && shift.tick < 7200 * SECOND {
        for (id, order) in controller.think(&shift) {
            assert!(shift.instruct(id, order));
        }
        shift.step();
    }
    assert!(shift.is_over());
    shift
}

#[test]
fn it_solves_the_first_shift() {
    let shift = play(Shift::first());
    assert!(shift.landed == 8 && shift.incidents.is_empty() && shift.gone_around == 0 && shift.lost == 0);
}

#[test]
fn it_solves_the_others_with_one_seed() {
    // `towerlab shifts` plays them with twenty.
    for number in 0..shift::SHIFTS.len() {
        let shift = play(Shift::load(number, 1).unwrap());
        assert!(shift.incidents.is_empty() && shift.lost == 0);
        assert!((shift.landed + shift.departed) as usize == shift.planned());
    }
}
