//! How long a step of 60 aircraft takes, and a shift of two hours with as many.

use crate::random::Random;
use crate::report::Report;
use crate::scenario::Scenario;
use pilot::{degrees_of, Order, MILE};
use shift::{Airport, CallSign, Planned, Shift, Way, SECOND};
use std::hint::black_box;
use std::time::Instant;

const AIRCRAFT: usize = 60;
/// Half an hour of the game.
const STEPS: usize = 36_000;

pub fn run() -> bool {
    let mut scenario = Scenario::new(AIRCRAFT);
    let mut times = Vec::new();
    for _ in 0..STEPS {
        scenario.instruct();
        let start = Instant::now();
        black_box(&mut scenario.traffic).step();
        times.push(start.elapsed().as_nanos() as u64);
    }
    times.sort_unstable();
    let share = |percent: usize| times[(STEPS - 1) * percent / 100] as f64 / 1000.0;
    let mut report = Report::new();
    println!("{AIRCRAFT} aircraft, {STEPS} steps");
    report.at_most("time of a step, median", share(50), 70.0, "us");
    println!("      99th percentile {:.3} us, longest {:.3} us", share(99), share(100));
    println!("      final hash {:016x}", scenario.traffic.hash());
    full_shift(&mut report);
    report.finish()
}

/// Two hours with pilots and the judge. Everybody is sent back towards the airport at 25 NM, and gets another height now and
/// then, so that all of them stay.
fn full_shift(report: &mut Report) {
    let mut random = Random::new(5);
    let mut timetable = Vec::new();
    for i in 0..AIRCRAFT as u32 {
        let way = Way::In { bearing: 6 * i, miles: 8 + i % 17, feet: 3_000 + 1_000 * (i % 9), knots: 220 };
        let call = CallSign { code: "TST", spoken: "Test", number: i };
        timetable.push(Planned { second: 0, call, performance: crate::approaches::TYPES[1 + i as usize % 3], way });
    }
    let mut shift = Shift::new(Airport::bare(), &timetable, &[]);
    let start = Instant::now();
    while shift.tick < 7200 * SECOND {
        if shift.tick % (30 * SECOND) == 0 {
            let mut orders = Vec::new();
            for craft in &shift.craft {
                let at = craft.flight.aircraft.position;
                if at.x.hypot(at.y) > 25.0 * MILE {
                    let degrees = degrees_of(flight::heading_of(-at.x, -at.y));
                    orders.push((craft.id, Order::Heading { degrees, turn: flight::Turn::Shortest }));
                } else if random.below(6) == 0 {
                    orders.push((craft.id, Order::Altitude { feet: 1_000 * (3 + random.below(9) as u32) }));
                }
            }
            for (id, order) in orders {
                shift.instruct(id, order);
            }
        }
        shift.step();
    }
    report.at_most("two hours with 60 aircraft", start.elapsed().as_secs_f64(), 10.0, "s");
    report.holds("  all of them still there", shift.craft.len() == AIRCRAFT, &format!("{}", shift.craft.len()), "60");
}
