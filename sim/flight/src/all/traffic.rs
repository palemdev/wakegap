//! All aircraft of one sky.

use math::Vec3;

use super::{hash, step, Aircraft, Performance, Targets};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    pub aircraft: Aircraft,
    pub performance: Performance,
    pub targets: Targets,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Traffic {
    /// Steps since the start.
    pub tick: u64,
    /// The velocity of the air, the same everywhere.
    pub wind: Vec3,
    pub flights: Vec<Flight>,
    /// How often a broken state had to be repaired. Anything but 0 is a mistake of whoever set the state.
    pub repairs: u64,
}

impl Traffic {
    pub fn new(wind: Vec3) -> Traffic {
        Traffic { tick: 0, wind, flights: Vec::new(), repairs: 0 }
    }

    /// Moves everything on by `STEP`.
    pub fn step(&mut self) {
        for flight in self.flights.iter_mut() {
            if !flight.aircraft.is_sound() {
                self.repairs = self.repairs.wrapping_add(1);
            }
            step(&mut flight.aircraft, &flight.performance, &flight.targets, self.wind);
        }
        self.tick = self.tick.wrapping_add(1);
    }

    /// FNV-1a over the bits of every field, so that two runs can be compared.
    pub fn hash(&self) -> u64 {
        hash::hash(self)
    }
}
