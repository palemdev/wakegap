//! What will happen soon if nobody says anything more.

use super::{judging, Craft, Id, Kind, Shift, SECOND};
use flight::{Flight, Phase};
use pilot::MILE;
use std::collections::BTreeMap;

/// How many seconds it looks ahead, and how often on the way it asks the judge.
const AHEAD: u64 = 60;
const EACH: u64 = 5;

/// Something that will go wrong, unless somebody acts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Looming {
    pub kind: Kind,
    /// As in an `Incident`.
    pub between: (Id, Id),
    /// From now on.
    pub seconds: u64,
}

/// Two on the same final, one after the other.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gap {
    pub ahead: Id,
    pub behind: Id,
    pub miles: f64,
    /// For the wake and the radar.
    pub needed: f64,
}

impl Shift {
    /// What will go wrong within a minute, without what already is. It flies everybody on by their present orders. What a
    /// pilot has heard and not begun yet doesn't count, and whoever is on the ground stays there.
    pub fn looming(&self) -> Vec<Looming> {
        let mut future: Vec<Craft> = self.craft.iter().filter(|craft| !craft.is_on_ground()).cloned().collect();
        let mut found: BTreeMap<(Id, Id), Looming> = BTreeMap::new();
        for part in 1..=AHEAD / EACH {
            for craft in future.iter_mut() {
                for _ in 0..EACH * SECOND {
                    let wind = self.wind_at(craft.flight.aircraft.position.z);
                    let Flight { aircraft, performance, targets } = &mut craft.flight;
                    flight::step(aircraft, performance, targets, wind);
                }
            }
            let airborne: Vec<&Craft> = future.iter().filter(|craft| !craft.is_on_ground()).collect();
            for (between, kind) in judging::judge(&airborne, |place| self.airport.lowest(place)) {
                let is_open = self.incidents.iter().any(|incident| incident.to.is_none() && incident.between == between && incident.kind != Kind::Runway);
                if !is_open {
                    found.entry(between).or_insert(Looming { kind, between, seconds: part * EACH });
                }
            }
        }
        found.into_values().collect()
    }

    /// The gaps on final, from the runway outwards.
    pub fn gaps(&self) -> Vec<Gap> {
        let runway = self.airport.runway;
        let mut line: Vec<(f64, &Craft)> = Vec::new();
        for craft in &self.craft {
            if matches!(craft.flight.aircraft.phase, Phase::Localiser(_) | Phase::GlidePath(_) | Phase::Flare(_)) {
                line.push((runway.seen(craft.flight.aircraft.position).0, craft));
            }
        }
        line.sort_by(|one, other| one.0.total_cmp(&other.0));
        let mut gaps = Vec::new();
        for pair in line.windows(2) {
            let ((near, ahead), (far, behind)) = (pair[0], pair[1]);
            let needed = judging::miles_behind(ahead, behind);
            gaps.push(Gap { ahead: ahead.id, behind: behind.id, miles: (far - near) / MILE, needed });
        }
        gaps
    }

    /// How many miles the next one on final is before the runway.
    pub fn next_on_final(&self) -> Option<f64> {
        let mut next: Option<f64> = None;
        for craft in &self.craft {
            if matches!(craft.flight.aircraft.phase, Phase::Localiser(_) | Phase::GlidePath(_) | Phase::Flare(_)) {
                let miles = (self.airport.runway.seen(craft.flight.aircraft.position).0 / MILE).max(0.0);
                next = Some(next.map_or(miles, |least| least.min(miles)));
            }
        }
        next
    }
}
