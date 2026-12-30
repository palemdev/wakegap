//! A fingerprint of all traffic.
//!
//! The patterns below name every field, so that a new one can't be forgotten.

use math::Vec3;

use super::{Aircraft, Flight, Performance, Phase, Runway, Targets, Traffic, Turn, WakeCategory};

const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

struct Fnv {
    value: u64,
}

impl Fnv {
    fn add(&mut self, word: u64) {
        for byte in 0..8 {
            self.value = (self.value ^ ((word >> (8 * byte)) & 0xff)).wrapping_mul(PRIME);
        }
    }

    fn add_float(&mut self, x: f64) {
        // Compilers may give a NaN any sign and payload.
        self.add(if x.is_nan() { 0x7ff8_0000_0000_0000 } else { x.to_bits() });
    }

    fn add_floats(&mut self, values: [f64; 4]) {
        for i in 0..4 {
            self.add_float(values[i]);
        }
    }

    fn add_vector(&mut self, v: Vec3) {
        let Vec3 { x, y, z } = v;
        self.add_float(x);
        self.add_float(y);
        self.add_float(z);
    }

    fn add_runway(&mut self, runway: Runway) {
        let Runway { threshold, heading } = runway;
        self.add_vector(threshold);
        self.add_float(heading);
    }

    fn add_phase(&mut self, phase: Phase) {
        self.add(match phase {
            Phase::Free => 0,
            Phase::Localiser(_) => 1,
            Phase::GlidePath(_) => 2,
            Phase::Flare(_) => 3,
            Phase::Ground(_) => 4,
            Phase::Holding(_) => 5,
            Phase::TakeOff(_) => 6,
            Phase::ClimbOut(_) => 7,
            Phase::LinedUp(_) => 8,
            Phase::Taxi(_) => 9,
        });
        if let Some(runway) = phase.runway() {
            self.add_runway(runway);
        }
    }

    fn add_aircraft(&mut self, aircraft: Aircraft) {
        let Aircraft { position, heading, airspeed, vertical_speed, bank, phase, reached } = aircraft;
        self.add_vector(position);
        self.add_floats([heading, airspeed, vertical_speed, bank]);
        self.add_phase(phase);
        match reached {
            None => self.add(0),
            Some(heading) => {
                self.add(1);
                self.add_float(heading);
            }
        }
    }

    fn add_performance(&mut self, performance: Performance) {
        let Performance {
            wake,
            climb,
            descent,
            acceleration,
            deceleration,
            braking,
            rolling,
            bank,
            least_speed,
            greatest_speed,
            approach_speed,
        } = performance;
        self.add(match wake {
            WakeCategory::Light => 0,
            WakeCategory::Medium => 1,
            WakeCategory::Heavy => 2,
            WakeCategory::Super => 3,
        });
        self.add_floats(climb);
        self.add_floats(descent);
        self.add_floats([acceleration, deceleration, braking, bank]);
        self.add_float(rolling);
        self.add_float(least_speed);
        self.add_float(greatest_speed);
        self.add_float(approach_speed);
    }

    fn add_targets(&mut self, targets: Targets) {
        let Targets { heading, turn, altitude, speed, approach } = targets;
        self.add_float(heading);
        self.add(match turn {
            Turn::Left => 0,
            Turn::Right => 1,
            Turn::Shortest => 2,
        });
        self.add_float(altitude);
        self.add_float(speed);
        match approach {
            None => self.add(0),
            Some(runway) => {
                self.add(1);
                self.add_runway(runway);
            }
        }
    }
}

pub fn hash(traffic: &Traffic) -> u64 {
    let Traffic { tick, wind, flights, repairs } = traffic;
    let mut fnv = Fnv { value: OFFSET };
    fnv.add(*tick);
    fnv.add_vector(*wind);
    fnv.add(*repairs);
    fnv.add(flights.len() as u64);
    for flight in flights {
        let Flight { aircraft, performance, targets } = *flight;
        fnv.add_aircraft(aircraft);
        fnv.add_performance(performance);
        fnv.add_targets(targets);
    }
    fnv.value
}
