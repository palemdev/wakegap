//! How long a step of 60 aircraft takes.

use crate::report::Report;
use crate::scenario::Scenario;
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
    report.finish()
}
