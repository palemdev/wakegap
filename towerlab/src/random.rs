//! Numbers from a seed, and targets that no controller would give.

use crate::units::{DEGREE, FOOT, KNOT};
use flight::{Aircraft, Performance, Phase, Runway, Targets, Turn};
use math::{vec3, Vec3};

/// SplitMix64.
pub struct Random {
    state: u64,
}

impl Random {
    pub fn new(seed: u64) -> Random {
        Random { state: seed }
    }

    pub fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut word = self.state;
        word = (word ^ (word >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        word = (word ^ (word >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        word ^ (word >> 31)
    }

    pub fn below(&mut self, limit: u64) -> u64 {
        if limit == 0 { 0 } else { self.next() % limit }
    }

    pub fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * ((self.next() >> 11) as f64 / 9_007_199_254_740_992.0)
    }

    /// One time in four a number that makes no sense here, and else one between `low` and `high`.
    pub fn mad(&mut self, low: f64, high: f64) -> f64 {
        match self.below(40) {
            0 => f64::NAN,
            1 => f64::INFINITY,
            2 => f64::NEG_INFINITY,
            3 => f64::MAX,
            4 => f64::MIN,
            5 => 1e18,
            6 => -1e9,
            7 => f64::MIN_POSITIVE,
            8 => -0.0,
            // Any bits at all.
            9 => f64::from_bits(self.next()),
            _ => self.between(low, high),
        }
    }

    pub fn mad_vector(&mut self, size: f64) -> Vec3 {
        vec3(self.mad(-size, size), self.mad(-size, size), self.mad(-size, size))
    }

    fn mad_runway(&mut self) -> Runway {
        Runway { threshold: self.mad_vector(20_000.0), heading: self.mad(-7.0, 7.0) }
    }

    pub fn mad_targets(&mut self, runway: Runway) -> Targets {
        let turn = match self.below(3) {
            0 => Turn::Left,
            1 => Turn::Right,
            _ => Turn::Shortest,
        };
        let approach = match self.below(4) {
            0 => None,
            1 => Some(self.mad_runway()),
            _ => Some(runway),
        };
        Targets {
            heading: self.mad(0.0, 360.0 * DEGREE),
            turn,
            altitude: self.mad(0.0, 40_000.0 * FOOT),
            speed: self.mad(50.0 * KNOT, 400.0 * KNOT),
            approach,
        }
    }

    /// Breaks one part of the state.
    pub fn break_aircraft(&mut self, aircraft: &mut Aircraft) {
        match self.below(10) {
            0 => aircraft.position = self.mad_vector(50_000.0),
            1 => aircraft.heading = self.mad(-10.0, 10.0),
            2 => aircraft.airspeed = self.mad(-50.0, 300.0),
            3 => aircraft.vertical_speed = self.mad(-50.0, 50.0),
            4 => aircraft.bank = self.mad(-3.0, 3.0),
            5 => aircraft.phase = Phase::Localiser(self.mad_runway()),
            6 => aircraft.phase = Phase::Ground(self.mad_runway()),
            7 => aircraft.phase = Phase::TakeOff(self.mad_runway()),
            8 => aircraft.phase = Phase::ClimbOut(self.mad_runway()),
            _ => aircraft.reached = Some(self.mad(0.0, 6.0)),
        }
    }

    pub fn break_performance(&mut self, performance: &mut Performance) {
        match self.below(6) {
            0 => performance.climb[2] = self.mad(0.0, 20.0),
            1 => performance.descent[0] = self.mad(0.0, 20.0),
            2 => performance.deceleration = self.mad(0.0, 1.0),
            3 => performance.bank = self.mad(0.0, 0.6),
            4 => performance.least_speed = self.mad(0.0, 100.0),
            _ => performance.approach_speed = self.mad(0.0, 100.0),
        }
    }
}
