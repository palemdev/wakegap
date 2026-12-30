//! Whole shifts, played by the scripted controller.

use controller::Controller;
use shift::{Shift, Voice, SECOND};

/// Two hours, after which something is wrong.
const LONGEST: u64 = 7200 * SECOND;

/// The first shift up to its end. With `is_loud`, it prints what is said and which aircraft come too close.
pub fn play(is_loud: bool) -> Shift {
    let (mut shift, mut controller) = (Shift::first(), Controller::new());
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
            let (one, other) = shift.incidents[incidents].calls;
            println!("{:>5} s  TOO CLOSE: {}{} and {}{}", shift.tick / SECOND, one.code, one.number, other.code, other.number);
            incidents += 1;
        }
    }
    shift
}

/// Whether all landed and nobody came too close.
pub fn run() -> bool {
    let shift = play(true);
    println!(
        "{} s: {} of {} landed, {} too close, {} gone around, {} lost",
        shift.tick / SECOND,
        shift.landed,
        shift.planned(),
        shift.incidents.len(),
        shift.gone_around,
        shift.lost
    );
    shift.landed as usize == shift.planned() && shift.incidents.is_empty()
}
