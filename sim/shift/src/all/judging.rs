//! Who is too close to whom, and who flies too low. It asks `separation`, which is proved, about the distances. What is
//! here decides which rule applies to two aircraft, and that is only tested.
//!
//! The rules are those of ICAO Doc 4444, with these simplifications:
//!
//! - **Wake in the air** counts between two aircraft on the same localiser, and behind one that flies straight on with
//!   the other directly behind it, at its height or less than 1,000 ft below.
//! - **Wake at take-off** counts in time, from one start of the roll to the next. An arrival leaves none for a departure.
//! - **An arrival on the glide path and whoever is beyond the threshold** aren't compared, since the tower sees both and
//!   they fly apart.

use super::{Craft, Id};
use flight::{Phase, Runway, WakeCategory};
use math::Vec3;
use pilot::{FOOT, MILE};
use separation::{conflicts, is_in_wake, Place, RADAR_LIMIT};
use std::collections::BTreeMap;

/// So far beside the way that the one ahead has come, another one still is directly behind it, in m.
const BESIDE: f64 = 0.5 * MILE;
/// So much higher in feet still is the same height.
const SAME_HEIGHT: i32 = 200;
/// Its wake lies straight behind an aircraft only while it doesn't turn: at most 3 degrees of bank.
const STRAIGHT: f64 = 0.05;
/// The cosine of 45 degrees, up to which the second one counts as following.
const FOLLOWING: f64 = 0.7071067811865476;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Closer than 3 NM and 1,000 ft.
    Near,
    /// The second one is in the wake of the first.
    Wake,
    /// Below the least height above high ground. Both are the same aircraft.
    Ground,
    /// Both were allowed to use the runway at once.
    Runway,
}

/// In whole metres and feet, as the judge wants it.
pub fn place_of(position: Vec3) -> Place {
    Place { x: position.x.round() as i32, y: position.y.round() as i32, altitude: (position.z / FOOT).round() as i32 }
}

fn category(craft: &Craft) -> separation::WakeCategory {
    match craft.flight.performance.wake {
        WakeCategory::Light => separation::WakeCategory::Light,
        WakeCategory::Medium => separation::WakeCategory::Medium,
        WakeCategory::Heavy => separation::WakeCategory::Heavy,
        WakeCategory::Super => separation::WakeCategory::Super,
    }
}

/// How many miles behind another aircraft on final this one has to stay, for the wake and for the radar.
pub fn miles_behind(ahead: &Craft, behind: &Craft) -> f64 {
    let limit = separation::wake_limit(category(ahead), category(behind)).unwrap_or(RADAR_LIMIT);
    limit.max(RADAR_LIMIT) as f64 / MILE
}

/// Seconds between the starts of two rolls, by Doc 4444, 5.8.3.
pub fn seconds_behind(ahead: WakeCategory, behind: WakeCategory) -> u64 {
    use WakeCategory::{Heavy, Light, Medium, Super};
    match (ahead, behind) {
        (Super, Medium | Light) => 180,
        (Super, Heavy) | (Heavy, Medium | Light) | (Medium, Light) => 120,
        _ => 0,
    }
}

/// The runway whose localiser it is on.
fn final_of(craft: &Craft) -> Option<Runway> {
    match craft.flight.aircraft.phase {
        Phase::Localiser(runway) | Phase::GlidePath(runway) | Phase::Flare(runway) => Some(runway),
        _ => None,
    }
}

/// Whether one lands while the other is already beyond the threshold.
fn is_parted(lands: &Craft, other: &Craft) -> bool {
    match lands.flight.aircraft.phase {
        Phase::GlidePath(runway) | Phase::Flare(runway) => {
            final_of(other).is_none() && runway.seen(other.flight.aircraft.position).0 < 0.0
        }
        _ => false,
    }
}

/// Whether the second one is where the first one's wake may be, however far behind.
fn is_behind(ahead: &Craft, behind: &Craft) -> bool {
    let (one, other) = (&ahead.flight.aircraft, &behind.flight.aircraft);
    if let (Some(runway), Some(same)) = (final_of(ahead), final_of(behind)) {
        return runway == same && runway.seen(one.position).0 < runway.seen(other.position).0;
    }
    if one.bank.abs() > STRAIGHT {
        return false;
    }
    let (east, north) = flight::direction(one.heading);
    let (its_east, its_north) = flight::direction(other.heading);
    let between = one.position - other.position;
    let above = place_of(one.position).altitude - place_of(other.position).altitude;
    between.x * east + between.y * north > 0.0
        && (between.x * north - between.y * east).abs() < BESIDE
        && above > -SAME_HEIGHT
        && above < separation::VERTICAL_LIMIT as i32
        && east * its_east + north * its_north > FOLLOWING
}

/// All that is wrong now, by the two aircraft with the lower number first. There is one line for each pair.
pub fn judge(airborne: &[&Craft], lowest: impl Fn([f64; 2]) -> u32) -> BTreeMap<(Id, Id), Kind> {
    let mut found = BTreeMap::new();
    let places: Vec<Place> = airborne.iter().map(|craft| place_of(craft.flight.aircraft.position)).collect();
    for (i, &ahead) in airborne.iter().enumerate() {
        for (j, &behind) in airborne.iter().enumerate() {
            // The distance rules most of them out, so it comes first.
            if i != j
                && is_in_wake(category(ahead), category(behind), places[i], places[j])
                && is_behind(ahead, behind)
                && !is_parted(behind, ahead)
            {
                found.insert((ahead.id.min(behind.id), ahead.id.max(behind.id)), Kind::Wake);
            }
        }
        let position = ahead.flight.aircraft.position;
        let is_landing = matches!(ahead.flight.aircraft.phase, Phase::GlidePath(_) | Phase::Flare(_));
        if !is_landing && places[i].altitude < lowest([position.x, position.y]) as i32 {
            found.insert((ahead.id, ahead.id), Kind::Ground);
        }
    }
    for (i, j) in conflicts(RADAR_LIMIT, &places) {
        let (one, other) = (airborne[i], airborne[j]);
        if !is_parted(one, other) && !is_parted(other, one) {
            found.insert((one.id.min(other.id), one.id.max(other.id)), Kind::Near);
        }
    }
    found
}
