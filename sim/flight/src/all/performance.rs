//! What a type of aircraft can do.

use math::{blend, clamp, is_within};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WakeCategory {
    Light,
    Medium,
    Heavy,
    Super,
}

/// The altitudes for which `climb` and `descent` give a rate. Between them it is blended, and beyond them it stays.
pub const ALTITUDES: [f64; 4] = [0.0, 3000.0, 6000.0, 12_000.0];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Performance {
    pub wake: WakeCategory,
    /// Rates at `ALTITUDES`, neither of them negative.
    pub climb: [f64; 4],
    pub descent: [f64; 4],
    /// Greatest gain and loss of airspeed in the air, in m/s^2, both positive.
    pub acceleration: f64,
    pub deceleration: f64,
    /// Loss of speed on the runway, in m/s^2.
    pub braking: f64,
    /// Gain of speed on the runway, in m/s^2.
    pub rolling: f64,
    /// The bank of a normal turn.
    pub bank: f64,
    /// Indicated airspeeds.
    pub least_speed: f64,
    pub greatest_speed: f64,
    pub approach_speed: f64,
}

/// 25 degrees.
const NORMAL_BANK: f64 = 0.4363323129985824;

/// A small propeller aircraft: 60 to 160 kt, and 75 kt on approach.
pub const LIGHT: Performance = Performance {
    wake: WakeCategory::Light,
    climb: [4.0, 3.0, 1.0, 0.0],
    descent: [4.0, 5.0, 5.0, 5.0],
    acceleration: 0.7,
    deceleration: 0.5,
    braking: 1.5,
    rolling: 1.5,
    bank: NORMAL_BANK,
    least_speed: 30.87,
    greatest_speed: 82.31,
    approach_speed: 38.58,
};

/// A short-haul airliner: 120 to 340 kt, and 137 kt on approach.
pub const MEDIUM: Performance = Performance {
    wake: WakeCategory::Medium,
    climb: [13.0, 11.0, 9.0, 3.0],
    descent: [8.0, 10.0, 13.0, 13.0],
    acceleration: 0.7,
    deceleration: 0.5,
    braking: 2.0,
    rolling: 2.0,
    bank: NORMAL_BANK,
    least_speed: 61.73,
    greatest_speed: 174.91,
    approach_speed: 70.48,
};

/// A long-haul airliner: 130 to 340 kt, and 149 kt on approach.
pub const HEAVY: Performance = Performance {
    wake: WakeCategory::Heavy,
    climb: [11.0, 10.0, 8.0, 3.0],
    descent: [8.0, 10.0, 13.0, 13.0],
    acceleration: 0.6,
    deceleration: 0.45,
    braking: 2.0,
    rolling: 1.7,
    bank: NORMAL_BANK,
    least_speed: 66.88,
    greatest_speed: 174.91,
    approach_speed: 76.65,
};

/// The largest airliner: 125 to 340 kt, and 140 kt on approach.
pub const SUPER: Performance = Performance {
    wake: WakeCategory::Super,
    climb: [9.0, 8.0, 7.0, 2.0],
    descent: [7.0, 9.0, 12.0, 12.0],
    acceleration: 0.5,
    deceleration: 0.4,
    braking: 1.8,
    rolling: 1.5,
    bank: NORMAL_BANK,
    least_speed: 64.31,
    greatest_speed: 174.91,
    approach_speed: 72.02,
};

impl Performance {
    /// Whether an aircraft can fly with it. `step` uses `MEDIUM` in place of one that isn't.
    pub fn is_valid(&self) -> bool {
        for i in 0..4 {
            if !is_within(self.climb[i], 0.0, 50.0) || !is_within(self.descent[i], 0.0, 50.0) {
                return false;
            }
        }
        is_within(self.acceleration, 0.01, 10.0)
            && is_within(self.deceleration, 0.01, 10.0)
            && is_within(self.braking, 0.01, 10.0)
            && is_within(self.rolling, 0.1, 10.0)
            && is_within(self.bank, 0.01, 0.8)
            && is_within(self.least_speed, 10.0, 200.0)
            && is_within(self.greatest_speed, self.least_speed, 200.0)
            && is_within(self.approach_speed, self.least_speed, self.greatest_speed)
    }

    pub fn climb_rate(&self, altitude: f64) -> f64 {
        rate_at(&self.climb, altitude)
    }

    /// Positive.
    pub fn descent_rate(&self, altitude: f64) -> f64 {
        rate_at(&self.descent, altitude)
    }
}

fn rate_at(rates: &[f64; 4], altitude: f64) -> f64 {
    let mut i = 0;
    while i < 2 && altitude > ALTITUDES[i + 1] {
        i += 1;
    }
    let share = (altitude - ALTITUDES[i]) / (ALTITUDES[i + 1] - ALTITUDES[i]);
    blend(rates[i], rates[i + 1], clamp(share, 0.0, 1.0))
}
