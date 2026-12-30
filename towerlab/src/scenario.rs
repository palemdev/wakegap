//! Sixty aircraft in one sky: some on vectors, and some on their way down to either of two runways.

use crate::approaches::{place, vectored, TYPES};
use crate::random::Random;
use crate::units::{DEGREE, FOOT, KNOT, MINUTE};
use flight::{true_airspeed, Aircraft, Flight, Runway, Targets, Traffic, Turn};
use math::vec3;
use shift::{Shift, SHIFTS};

pub const RUNWAYS: [Runway; 2] = [
    Runway { threshold: vec3_of(-1500.0, -800.0, 430.0), heading: 237.0 * DEGREE },
    Runway { threshold: vec3_of(1800.0, 900.0, 425.0), heading: 237.0 * DEGREE },
];

const fn vec3_of(x: f64, y: f64, z: f64) -> math::Vec3 {
    math::Vec3 { x, y, z }
}

/// A new instruction every 30 s for each aircraft that isn't on an approach.
const PERIOD: u64 = 600;

pub struct Scenario {
    pub traffic: Traffic,
    random: Random,
}

impl Scenario {
    pub fn new(count: usize) -> Scenario {
        let mut random = Random::new(20_261_229);
        let mut traffic = Traffic::new(vec3(-6.0, 4.0, 0.0));
        for i in 0..count {
            let performance = TYPES[i % 4];
            let (aircraft, targets) = if i % 3 == 0 {
                let runway = RUNWAYS[i % 2];
                let side = if i % 4 < 2 { 1.0 } else { -1.0 };
                let (mut aircraft, targets) = vectored(&performance, runway, side);
                // So that they come down one after the other.
                aircraft.position = place(&runway, 18.0 + 2.0 * i as f64 / 3.0, 3.0 * side, 3000.0);
                (aircraft, targets)
            } else {
                let position =
                    vec3(random.between(-6e4, 6e4), random.between(-6e4, 6e4), random.between(1000.0, 6000.0));
                let targets = instruction(&mut random);
                (Aircraft::new(position, targets.heading, true_airspeed(targets.speed, position.z)), targets)
            };
            traffic.flights.push(Flight { aircraft, performance, targets });
        }
        Scenario { traffic, random }
    }

    pub fn step(&mut self) {
        self.instruct();
        self.traffic.step();
    }

    /// What the controller says in this step, without the step itself.
    pub fn instruct(&mut self) {
        for i in 0..self.traffic.flights.len() {
            if (self.traffic.tick + 7 * i as u64) % PERIOD == 0 && self.traffic.flights[i].targets.approach.is_none() {
                self.traffic.flights[i].targets = instruction(&mut self.random);
            }
        }
    }
}

fn instruction(random: &mut Random) -> Targets {
    let turn = match random.below(3) {
        0 => Turn::Left,
        1 => Turn::Right,
        _ => Turn::Shortest,
    };
    Targets {
        heading: random.below(72) as f64 * 5.0 * DEGREE,
        turn,
        altitude: (3 + random.below(20)) as f64 * 1000.0 * FOOT,
        speed: (16 + random.below(10)) as f64 * 10.0 * KNOT,
        approach: None,
    }
}

/// An hour, with a hash for each minute's end.
pub fn hashes() -> Vec<u64> {
    let mut scenario = Scenario::new(60);
    let mut hashes = Vec::new();
    for _ in 0..60 {
        for _ in 0..MINUTE {
            scenario.step();
        }
        hashes.push(scenario.traffic.hash());
    }
    hashes
}

pub fn print_hashes() -> bool {
    let mut minute = 0;
    for hash in hashes() {
        minute += 1;
        println!("{minute:>2} min  {hash:016x}");
    }
    println!("shift   {:016x}", crate::shifts::trace(&crate::shifts::play(Shift::first(), false)));
    for number in 0..SHIFTS.len() {
        match Shift::load(number, 7) {
            Ok(shift) => println!("shift {number} {:016x}", crate::shifts::trace(&crate::shifts::play(shift, false))),
            Err(error) => {
                eprintln!("{error}");
                return false;
            }
        }
    }
    true
}
