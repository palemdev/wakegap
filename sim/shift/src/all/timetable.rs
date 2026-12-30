//! Who comes and goes when, made from a seed. The same seed gives the same timetable.

use super::airport::{Airport, CallSign, Planned, Way, AIRLINES};
use super::files::Plan;
use flight::Performance;
use pilot::{knots_of, DEGREE};

/// Arrivals come in at one of these heights, in feet, and at 250 kt or as fast as they can.
const HEIGHTS: [u32; 3] = [9_000, 10_000, 11_000];
const KNOTS: u32 = 250;
/// Through the same gate they come at least this many seconds after each other.
const AFTER: u64 = 150;
const MILES: u32 = 30;
/// The first departure is ready after so many seconds.
const FIRST_OUT: f64 = 60.0;

/// The aircraft of a shift: light, medium, heavy and super.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fleet {
    pub kinds: [Performance; 4],
}

/// SplitMix64.
struct Random {
    state: u64,
}

impl Random {
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut word = self.state;
        word = (word ^ (word >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        word = (word ^ (word >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        word ^ (word >> 31)
    }

    /// Below `limit`, or 0 if that is 0.
    fn below(&mut self, limit: usize) -> usize {
        if limit == 0 { 0 } else { (self.next() % limit as u64) as usize }
    }

    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * ((self.next() >> 11) as f64 / 9_007_199_254_740_992.0)
    }

    fn kind(&mut self, fleet: &Fleet, shares: &[f64; 4]) -> Performance {
        let mut left = self.between(0.0, shares[0] + shares[1] + shares[2] + shares[3]);
        for i in 0..4 {
            if left < shares[i] {
                return fleet.kinds[i];
            }
            left -= shares[i];
        }
        fleet.kinds[1]
    }

    /// One that isn't in the timetable yet.
    fn call(&mut self, timetable: &[Planned]) -> CallSign {
        loop {
            let (code, spoken) = AIRLINES[self.below(AIRLINES.len())];
            let call = CallSign { code, spoken, number: 10 + self.below(980) as u32 };
            // Numbers alone are enough to call somebody, so they differ too.
            if !timetable.iter().any(|planned| planned.call.number == call.number) || timetable.len() > 500 {
                return call;
            }
        }
    }
}

/// In the order of the seconds.
pub fn timetable(plan: &Plan, airport: &Airport, fleet: &Fleet, seed: u64) -> Vec<Planned> {
    let mut random = Random { state: seed };
    let mut timetable = Vec::new();
    let end = 60.0 * plan.minutes;
    let (mut entries, mut exits) = (Vec::new(), Vec::new());
    for (i, gate) in airport.gates.iter().enumerate() {
        if gate.is_exit { exits.push(i) } else { entries.push((i, None::<u64>)) }
    }
    if plan.arrivals > 0.0 && !entries.is_empty() {
        let mean = 3600.0 / plan.arrivals;
        let mut time = 2.0;
        while time < end {
            let second = time as u64;
            let mut place = random.below(entries.len());
            for _ in 0..entries.len() {
                if entries[place].1.is_none_or(|last| last + AFTER <= second) {
                    break;
                }
                place = (place + 1) % entries.len();
            }
            entries[place].1 = Some(second);
            let performance = random.kind(fleet, &plan.shares);
            let way = Way::In {
                bearing: (airport.gates[entries[place].0].bearing / DEGREE).round() as u32,
                miles: MILES,
                feet: HEIGHTS[random.below(HEIGHTS.len())],
                knots: KNOTS.min(knots_of(performance.greatest_speed)),
            };
            let call = random.call(&timetable);
            timetable.push(Planned { second, call, performance, way });
            time += mean * random.between(0.7, 1.3);
        }
    }
    if plan.departures > 0.0 && !exits.is_empty() {
        let mean = 3600.0 / plan.departures;
        let mut time = FIRST_OUT;
        while time < end {
            let performance = random.kind(fleet, &plan.shares);
            let way = Way::Out { gate: exits[random.below(exits.len())] };
            let call = random.call(&timetable);
            timetable.push(Planned { second: time as u64, call, performance, way });
            time += mean * random.between(0.7, 1.3);
        }
    }
    timetable.sort_by_key(|planned| planned.second);
    timetable
}
