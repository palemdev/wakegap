//! From the localiser to a standstill on the runway.
//!
//! The localiser is the line through the runway's middle. The glide path rises from it at 3 degrees, and is 50 ft above
//! the threshold, so it meets the ground 291 m behind it. A flare then stretches the last metres.

use elementary::{atan2, sin_cos};
use math::{clamp, toward, wrap_half, wrap_turn, Vec3};

use super::guide::closing;
use super::{indicated, Aircraft, Performance, Phase, Runway, Targets, HEIGHT_GAIN, PLANNED_LIFT, ROLL_RATE, STEP};

/// The tangent of 3 degrees.
const SLOPE: f64 = 0.052407779283041196;
/// The glide path's height above the threshold: 50 ft.
const CROSSING: f64 = 15.24;

/// Where the localiser can be caught: 1 to 25 NM before the threshold, and within 10 degrees of the line as seen from
/// the far end of a runway of 3 km, where its transmitter stands.
const NEAREST: f64 = 1852.0;
const FARTHEST: f64 = 46_300.0;
const TRANSMITTER: f64 = 3000.0;
const BEAM: f64 = 0.17632698070846498;
/// The greatest angle between the nose and the runway: 45 degrees, and 5 since a controller aims by eye.
const GREATEST_ANGLE: f64 = 0.8726646259971648;
/// Within this of the line it is caught even without closing in, unless it leaves by more than this share of its speed.
const NEARLY_ON: f64 = 150.0;
const LEAVING: f64 = 0.17;
/// How the distance to the line fades, in 1/s, and the greatest sideways acceleration to plan with, in m/s^2. That is
/// half of what a bank of 25 degrees gives.
const LINE_GAIN: f64 = 0.1;
const LINE_LIMIT: f64 = 2.3;
/// Rolling into the turn takes this many seconds until it counts.
const ROLL_LEAD: f64 = 3.0;
/// The sine of the greatest angle between the nose and the runway.
const GREATEST_SINE: f64 = 0.7;

/// It descends only when it is this near to the localiser, and catches the glide path up to so far above it.
const ESTABLISHED: f64 = 100.0;
const ABOVE: f64 = 10.0;
/// Nearer than this to the threshold it no longer catches the glide path.
const LAST_CATCH: f64 = 1000.0;
/// The most that it corrects its vertical speed by on the glide path.
const CORRECTION: f64 = 4.0;

/// It slows to its approach speed 4 NM out, or as early as it needs to be that slow 1 NM later at the latest.
const SLOW_AT: f64 = 7408.0;
const SLOW_MARGIN: f64 = 1852.0;

/// The flare begins at this height, and ends at this sink rate.
const FLARE: f64 = 9.0;
const TOUCH: f64 = 0.8;

/// Where an aircraft is and moves as the runway sees it.
pub struct Place {
    runway: Runway,
    /// The nose's angle to the runway's direction, positive to the right.
    angle: f64,
    /// Before the threshold, and how fast that shrinks.
    ahead: f64,
    speed: f64,
    /// To the right of the localiser, looking at the runway, and how fast that grows.
    offset: f64,
    drift: f64,
    /// The part of the wind in that direction.
    crosswind: f64,
    /// Above the threshold.
    height: f64,
    vertical_speed: f64,
}

impl Place {
    fn of(aircraft: &Aircraft, runway: Runway, wind: Vec3) -> Place {
        let (east, north) = sin_cos(runway.heading);
        let from = aircraft.position - runway.threshold;
        let velocity = aircraft.ground_velocity(wind);
        Place {
            runway,
            angle: wrap_half(aircraft.heading - runway.heading),
            ahead: -(from.x * east + from.y * north),
            speed: velocity.x * east + velocity.y * north,
            offset: from.x * north - from.y * east,
            drift: velocity.x * north - velocity.y * east,
            crosswind: wind.x * north - wind.y * east,
            height: from.z,
            vertical_speed: aircraft.vertical_speed,
        }
    }

    /// Whether to turn onto the localiser now.
    fn is_catching_localiser(&self) -> bool {
        let distance = self.offset.abs();
        let is_in_reach = self.ahead > NEAREST && self.ahead < FARTHEST && distance < BEAM * (self.ahead + TRANSMITTER);
        if !is_in_reach || self.speed <= 0.0 || self.angle.abs() > GREATEST_ANGLE {
            return false;
        }
        let approaching = if self.offset > 0.0 { -self.drift } else { self.drift };
        if distance < NEARLY_ON {
            return approaching > -LEAVING * self.speed;
        }
        let left = (distance - ROLL_LEAD * approaching).max(0.0);
        approaching > 0.0 && closing(left, LINE_GAIN, LINE_LIMIT) <= approaching
    }

    /// The height above the glide path.
    fn above_path(&self) -> f64 {
        self.height - CROSSING - SLOPE * self.ahead
    }

    /// The vertical speed of a point that follows the glide path below the aircraft.
    fn path_climb(&self) -> f64 {
        -SLOPE * self.speed
    }

    fn is_on_localiser(&self) -> bool {
        self.offset.abs() < ESTABLISHED && self.ahead > LAST_CATCH
    }

    fn is_catching_glide_path(&self) -> bool {
        let above = self.above_path();
        let rising = self.vertical_speed - self.path_climb();
        self.is_on_localiser() && above < ABOVE && closing(-above, HEIGHT_GAIN, PLANNED_LIFT) <= rising.max(0.0)
    }

    /// The heading that leads onto the localiser and along it, through the wind.
    pub fn heading(&self, airspeed: f64) -> f64 {
        let drift = -closing(self.offset, LINE_GAIN, LINE_LIMIT);
        let sine = clamp((drift - self.crosswind) / airspeed.max(1.0), -GREATEST_SINE, GREATEST_SINE);
        self.runway.heading + atan2(sine, (1.0 - sine * sine).sqrt())
    }

    pub fn climb_on_path(&self) -> f64 {
        let correction = closing(-self.above_path(), HEIGHT_GAIN, PLANNED_LIFT);
        self.path_climb() + clamp(correction, -CORRECTION, CORRECTION)
    }

    /// `climb`, but no faster down than the glide path can be caught from above.
    pub fn held_above_path(&self, climb: f64) -> f64 {
        let above = self.above_path();
        if self.is_on_localiser() && above > 0.0 {
            climb.max(self.path_climb() - closing(above, HEIGHT_GAIN, PLANNED_LIFT))
        } else {
            climb
        }
    }

    pub fn climb_in_flare(&self) -> f64 {
        let sink = (-self.path_climb()).max(TOUCH);
        -(TOUCH + (sink - TOUCH) * clamp(self.height / FLARE, 0.0, 1.0))
    }

    pub fn is_time_to_slow(&self, airspeed: f64, performance: &Performance) -> bool {
        let speed = indicated(airspeed, self.height + self.runway.threshold.z);
        let slow = performance.approach_speed;
        let needed = (speed * speed - slow * slow) / (2.0 * performance.deceleration);
        self.ahead < SLOW_AT.max(needed + SLOW_MARGIN)
    }
}

/// Moves the phase on, and gives the aircraft's place if it is on an approach.
pub fn follow(aircraft: &mut Aircraft, targets: &Targets, wind: Vec3) -> Option<Place> {
    let runway = match targets.approach {
        Some(runway) if runway.is_sound() => runway,
        _ => {
            aircraft.phase = Phase::Free;
            return None;
        }
    };
    if aircraft.phase.runway() != Some(runway) {
        aircraft.phase = Phase::Free;
    }
    let place = Place::of(aircraft, runway, wind);
    if aircraft.phase == Phase::Free {
        if !place.is_catching_localiser() {
            return None;
        }
        aircraft.phase = Phase::Localiser(runway);
    }
    if aircraft.phase == Phase::Localiser(runway) && place.is_catching_glide_path() {
        aircraft.phase = Phase::GlidePath(runway);
    }
    if aircraft.phase == Phase::GlidePath(runway) && place.height < FLARE {
        aircraft.phase = Phase::Flare(runway);
    }
    Some(place)
}

/// Puts an aircraft that has flared down to the ground onto its wheels.
pub fn touch_down(aircraft: &mut Aircraft, wind: Vec3) {
    if let Phase::Flare(runway) = aircraft.phase {
        if aircraft.position.z <= runway.threshold.z {
            // From here on the wheels lead it along the runway, and the wind no longer matters.
            aircraft.airspeed = Place::of(aircraft, runway, wind).speed.max(0.0);
            aircraft.position.z = runway.threshold.z;
            aircraft.vertical_speed = 0.0;
            aircraft.phase = Phase::Ground(runway);
        }
    }
}

/// Rolls along the runway and slows down, while the nose swings from the wind to the runway.
pub fn roll_out(aircraft: &mut Aircraft, performance: &Performance, runway: &Runway) {
    let (east, north) = sin_cos(runway.heading);
    let from = aircraft.position - runway.threshold;
    let offset = from.x * north - from.y * east;
    let slower = toward(aircraft.airspeed, 0.0, performance.braking * STEP);
    let along = 0.5 * (aircraft.airspeed + slower) * STEP;
    // Back to the middle at a small angle.
    let across = -clamp(offset * LINE_GAIN * STEP, -0.05 * along, 0.05 * along);
    aircraft.position.x = clamp(aircraft.position.x + along * east + across * north, -super::FARTHEST, super::FARTHEST);
    aircraft.position.y = clamp(aircraft.position.y + along * north - across * east, -super::FARTHEST, super::FARTHEST);
    let swing = wrap_half(runway.heading - aircraft.heading);
    aircraft.heading = wrap_turn(aircraft.heading + clamp(swing, -ROLL_RATE * STEP, ROLL_RATE * STEP));
    aircraft.bank = toward(aircraft.bank, 0.0, ROLL_RATE * STEP);
    aircraft.airspeed = slower;
    aircraft.vertical_speed = 0.0;
}
