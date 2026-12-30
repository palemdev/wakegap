//! The aircraft's shapes, which are made up: four sizes, one for each wake category.
//!
//! x is forward, y left and z up, and the origin is on the ground below the main wheels' axle.

use super::form::{disc, Foil, Section, Tube};
use super::mesh::{Builder, Side};
use super::{gear, lamps, livery};
use flight::WakeCategory;
use math::{vec3, Vec3, FORWARD, LEFT, UP};
use std::f64::consts::PI;
use tb_types::{Finish, Material, Shape};

const HULL: Finish = Finish::new(Material::Paint, [0.80, 0.81, 0.83]);
const BELLY: Finish = Finish::new(Material::Paint, [0.50, 0.52, 0.55]);
/// The airline's colour comes from the tint.
const PAINT: Finish = Finish::new(Material::Paint, [1.0, 1.0, 1.0]);
const WING: Finish = Finish::new(Material::Steel, [0.50, 0.52, 0.55]);
/// The gaps between a wing's parts, and around doors.
const GAP: Finish = Finish::new(Material::Plastic, [0.16, 0.17, 0.18]);
const SEAM: Finish = Finish::new(Material::Plastic, [0.36, 0.37, 0.39]);
const PANE: Finish = Finish::new(Material::Glass, [0.02, 0.025, 0.03]);
const LIT: Finish = Finish::new(Material::Lantern, [0.75, 0.66, 0.50]);
const DARK: Finish = Finish::new(Material::Plastic, [0.03, 0.03, 0.035]);
const DUCT: Finish = Finish::new(Material::Steel, [0.30, 0.31, 0.33]);
const BLADE: Finish = Finish::new(Material::Steel, [0.24, 0.25, 0.27]);
/// Bare, such as the front edges of wings and engines.
const BARE: Finish = Finish::new(Material::Steel, [0.70, 0.71, 0.73]);
const HOT: Finish = Finish::new(Material::Steel, [0.26, 0.23, 0.20]);
const TIP: Finish = Finish::new(Material::Plain, [0.80, 0.55, 0.05]);
const RED: Finish = Finish::new(Material::Glow, [0.75, 0.04, 0.02]);
const GREEN: Finish = Finish::new(Material::Glow, [0.02, 0.60, 0.18]);

/// The parts of one aircraft.
pub struct Parts {
    /// In the airline's colour.
    pub painted: Shape,
    pub hull: Shape,
    pub gear: Shape,
    /// One propeller around its hub, turning about x. Empty without any.
    pub propeller: Shape,
    /// The flaps where they are for a landing, and the spoilers as they stand up after it.
    pub flaps: Shape,
    pub spoilers: Shape,
    /// The names of `livery::AIRLINES`, in the airline's colour.
    pub names: Vec<Shape>,
}

/// In m.
pub(super) struct Size {
    pub length: f64,
    pub radius: f64,
    /// Of the hull's middle above the ground.
    pub height: f64,
    pub span: f64,
    /// Of the wing at the hull and at its tip, and how far back the tip's front edge is.
    pub chords: [f64; 2],
    pub sweep: f64,
    /// Of the fin above the hull.
    pub fin: f64,
    /// How far to the side the engines are, and their radius.
    pub engines: &'static [f64],
    pub engine: f64,
    pub is_propeller: bool,
}

fn size(kind: WakeCategory) -> Size {
    match kind {
        WakeCategory::Light => Size {
            length: 22.0, radius: 1.25, height: 2.1, span: 24.0, chords: [2.9, 1.5], sweep: 0.8, fin: 4.6, engines: &[3.9], engine: 0.55, is_propeller: true,
        },
        WakeCategory::Medium => Size {
            length: 38.0, radius: 2.0, height: 3.7, span: 35.0, chords: [6.6, 1.6], sweep: 7.4, fin: 6.4, engines: &[5.8], engine: 1.1, is_propeller: false,
        },
        WakeCategory::Heavy => Size {
            length: 64.0, radius: 2.95, height: 5.4, span: 61.0, chords: [11.5, 2.4], sweep: 15.0, fin: 9.2, engines: &[9.8], engine: 1.75, is_propeller: false,
        },
        WakeCategory::Super => Size {
            length: 73.0, radius: 3.9, height: 6.6, span: 79.0, chords: [16.5, 3.4], sweep: 18.0, fin: 13.0, engines: &[14.5, 25.5], engine: 1.6, is_propeller: false,
        },
    }
}

/// Where the propellers turn. `None` for a jet.
pub fn hubs(kind: WakeCategory) -> Option<[Vec3; 2]> {
    let size = size(kind);
    let y = *size.engines.first()?;
    let hub = |y: f64| vec3(0.10 * size.length + 0.5, y, size.height + 1.35);
    if size.is_propeller { Some([hub(y), hub(-y)]) } else { None }
}

/// No point is further from the middle.
pub fn radius(kind: WakeCategory) -> f64 {
    let size = size(kind);
    0.6 * size.length.max(size.span)
}

/// Where the flaps are when they have only just begun to come out, from where they end.
pub fn tucked(kind: WakeCategory) -> Vec3 {
    let chord = size(kind).chords[0];
    vec3(0.17 * chord, 0.0, 0.035 * chord)
}

/// The middle and the angles of things on the hull, that follow from its size.
struct Rows {
    /// The heights of the rows of windows above the hull's middle, for a radius of 1.
    windows: &'static [f64],
    /// Where doors are, as shares of the length from the nose.
    doors: &'static [f64],
}

fn rows(kind: WakeCategory) -> Rows {
    match kind {
        WakeCategory::Light => Rows { windows: &[0.22], doors: &[0.17, 0.66] },
        WakeCategory::Medium => Rows { windows: &[0.22], doors: &[0.13, 0.76] },
        WakeCategory::Heavy => Rows { windows: &[0.22], doors: &[0.115, 0.30, 0.58, 0.78] },
        WakeCategory::Super => Rows { windows: &[0.02, 0.55], doors: &[0.13, 0.30, 0.56, 0.76] },
    }
}

/// From the tail, which sweeps up, to the nose, which droops.
fn hull_of(size: &Size) -> Tube {
    let Size { length, radius, height, .. } = *size;
    let tail = -0.53 * length;
    let station = |share: f64, lift: f64, wide: f64| (tail + share * length, height + lift * radius, wide * radius);
    let through = [
        station(0.0, 0.55, 0.06), station(0.02, 0.52, 0.20), station(0.10, 0.36, 0.46), station(0.20, 0.17, 0.74), station(0.30, 0.03, 0.96),
        station(0.34, 0.0, 1.0), station(0.60, 0.0, 1.0), station(0.88, 0.0, 1.0), station(0.92, -0.02, 0.94), station(0.955, -0.07, 0.77),
        station(0.98, -0.14, 0.52), station(0.993, -0.185, 0.29), station(0.999, -0.205, 0.10), station(1.0, -0.21, 0.01),
    ];
    Tube::smooth(0.0, &through, 4)
}

/// What shines at night.
pub fn lamps(kind: WakeCategory) -> lamps::OfAircraft {
    let size = size(kind);
    let Size { length, radius, height, .. } = size;
    let (nose, tail, tube) = (0.47 * length, -0.53 * length, hull_of(&size));
    let wing = wing(&size, 1.0);
    let (tip, root) = (wing.at(1.0).front, wing.at(0.16).front);
    let (top, belly) = (tube.point(nose - 0.45 * length, 0.0, 0.25), tube.point(nose - 0.33 * length, PI, 0.25));
    lamps::of_aircraft(tip + vec3(0.1, 0.1, 0.0), top, belly, vec3(tail - 0.1, 0.0, height + 0.55 * radius), root + vec3(0.15, 0.0, 0.0), vec3(nose - 0.12 * length + 0.4, 0.0, 0.62 * height))
}

/// Its windows with the light on, a little before the dark ones.
pub fn cabin(kind: WakeCategory) -> Shape {
    let size = size(kind);
    let mut to = Builder::new();
    let (tube, rows) = (hull_of(&size), rows(kind));
    for &row in rows.windows {
        let angle = row.acos();
        for (number, x) in windows_along(&size, &rows).into_iter().enumerate() {
            for side in [1.0, -1.0] {
                // Some blinds are down.
                if (number * 7 + if side > 0.0 { 3 } else { 0 }) % 11 < 2 {
                    continue;
                }
                let radius = size.radius;
                tube.piece(&mut to, [x - 0.15, x + 0.15], [side * (angle - 0.21 / radius), side * (angle + 0.21 / radius)], [1, 1], 0.03, LIT);
            }
        }
    }
    to.finish()
}

pub fn parts(kind: WakeCategory) -> Parts {
    let size = size(kind);
    let (mut painted, mut hull, mut wheels, mut propeller) = (Builder::new(), Builder::new(), Builder::new(), Builder::new());
    let (mut flaps, mut spoilers) = (Builder::new(), Builder::new());
    let Size { length, radius, height, .. } = size;
    let (nose, tail) = (0.47 * length, -0.53 * length);

    let tube = hull_of(&size);
    // The belly is darker.
    const EDGE: f64 = 2.15;
    tube.build(&mut hull, [-EDGE, EDGE], 30, HULL);
    tube.build(&mut hull, [EDGE, 2.0 * PI - EDGE], 14, BELLY);
    on_hull(&mut hull, &tube, &size, &rows(kind), nose);
    disc(&mut hull, vec3(tail - 0.01, 0.0, height + 0.55 * radius), [0.0, 0.05 * radius], -1.0, DARK);

    // The airline's colour runs down from the fin, further back the lower it is.
    let half = 2.3;
    let around: Vec<Vec<(f64, f64)>> = (0..30)
        .map(|i| (i as f64 / 14.5 - 1.0) * half)
        .map(|angle| {
            let front = tail + (0.265 - 0.075 * angle.abs()) * length;
            (0..16).map(|j| (tail + 0.035 * length + (front - tail - 0.035 * length) * j as f64 / 15.0, angle)).collect()
        })
        .collect();
    tube.patch(&mut painted, &around, 0.03, PAINT);

    for side in [1.0, -1.0] {
        let wing = wing(&size, side);
        wing_on(&mut hull, &mut painted, &wing, &size, side);
        movables(&mut flaps, &mut spoilers, &wing);
        for &y in size.engines {
            if size.is_propeller {
                turboprop(&mut painted, &mut hull, &size, side * y);
            } else {
                jet(&mut painted, &mut hull, &size, &wing, side * y);
            }
        }
        tailplane(&mut hull, &size, side, tail);
    }
    fin(&mut painted, &mut hull, &size, tail);
    if !size.is_propeller {
        // Where the wings go through the hull.
        let (front, back) = (wing_front(&size) + 0.05 * length, wing_front(&size) - 1.35 * size.chords[0]);
        let stations = (0..17).map(|i| i as f64 / 16.0).map(|share| (back + share * (front - back), height - 0.46 * radius, 0.02 + 0.76 * radius * (PI * share).sin().max(0.0).powf(0.45)));
        Tube::new(0.0, stations.collect()).build(&mut hull, [0.0, 2.0 * PI], 28, BELLY);
    }
    aerials(&mut hull, &tube, &size, nose);
    gear::wheels(&mut wheels, &mut hull, &size, nose);
    if size.is_propeller {
        blades(&mut propeller);
    }
    let names = livery::AIRLINES
        .iter()
        .map(|(_, name)| {
            let mut to = Builder::new();
            // Between the decks and the top of the largest one, and above the windows of the others.
            let (angle, high) = if radius > 3.5 { (0.62, 0.62 * radius) } else { (0.79, 0.54 * radius) };
            livery::name(&mut to, &tube, name, nose - 0.16 * length, angle, high, PAINT);
            to.finish()
        })
        .collect();
    Parts {
        painted: painted.finish(),
        hull: hull.finish(),
        gear: wheels.finish(),
        propeller: propeller.finish(),
        flaps: flaps.finish(),
        spoilers: spoilers.finish(),
        names,
    }
}

/// Where the windows of a row are, but for the doors.
fn windows_along(size: &Size, rows: &Rows) -> Vec<f64> {
    let (length, nose) = (size.length, 0.47 * size.length);
    let is_near_door = |x: f64| rows.doors.iter().any(|door| (nose - door * length - x).abs() < 0.95);
    let count = (0.68 * length / 0.95) as usize;
    (0..count).map(|i| nose - 0.13 * length - 0.95 * i as f64).filter(|x| !is_near_door(*x)).collect()
}

/// Windows, doors and the cockpit.
fn on_hull(to: &mut Builder, tube: &Tube, size: &Size, rows: &Rows, nose: f64) {
    let Size { length, radius, .. } = *size;
    for &row in rows.windows {
        let angle = row.acos();
        for x in windows_along(size, rows) {
            for side in [1.0, -1.0] {
                tube.piece(to, [x - 0.15, x + 0.15], [side * (angle - 0.21 / radius), side * (angle + 0.21 / radius)], [1, 1], 0.02, PANE);
            }
        }
        for door in rows.doors {
            let x = nose - door * length;
            let (top, foot) = (angle - 0.55 / radius, angle + 1.25 / radius);
            let line = 0.035;
            for side in [1.0, -1.0] {
                let mut part = |x: [f64; 2], angles: [f64; 2], parts: usize, finish: Finish| tube.piece(to, x, [side * angles[0], side * angles[1]], [1, parts], 0.02, finish);
                part([x - 0.50, x - 0.50 + 2.0 * line], [top, foot], 6, SEAM);
                part([x + 0.50 - 2.0 * line, x + 0.50], [top, foot], 6, SEAM);
                part([x - 0.50, x + 0.50], [top, top + 2.0 * line / radius], 1, SEAM);
                part([x - 0.50, x + 0.50], [foot - 2.0 * line / radius, foot], 1, SEAM);
                part([x - 0.13, x + 0.13], [angle - 0.18 / radius, angle + 0.18 / radius], 1, PANE);
            }
        }
    }
    // Three panes on each side of the cockpit, by their angles. They lie between two lines across the nose, which run back the lower they are.
    for angles in [[0.05, 0.50], [0.56, 1.00], [1.06, 1.42]] {
        for side in [1.0, -1.0] {
            let patch: Vec<Vec<(f64, f64)>> = (0..6)
                .map(|i| angles[0] + (angles[1] - angles[0]) * i as f64 / 5.0)
                .map(|angle| {
                    let (from, end) = (0.9525 - 0.0030 * angle, 0.9745 - 0.0060 * angle * angle);
                    (0..7).map(|j| (nose - (1.0 - from - (end - from) * j as f64 / 6.0) * length, side * angle)).collect()
                })
                .collect();
            tube.patch(to, &patch, 0.025, PANE);
        }
    }
}

/// Where the front edge of the wing would be in the middle of the hull.
fn wing_front(size: &Size) -> f64 {
    0.10 * size.length + if size.is_propeller { 0.0 } else { 0.35 * size.chords[0] }
}

/// The left one if `side` is 1. The wings rise towards their tips, and those of the propeller aircraft are above the hull.
fn wing(size: &Size, side: f64) -> Foil {
    let Size { radius, height, span, chords, sweep, .. } = *size;
    let z = if size.is_propeller { height + 0.95 * radius } else { height - 0.55 * radius };
    let rise = if size.is_propeller { 0.0 } else { 0.055 * span };
    let front = wing_front(size);
    let inner = 0.3 * radius;
    // The back edge runs straight out from the hull at first.
    let bend = if size.is_propeller { 0.45 } else { 0.36 };
    let at_bend = if size.is_propeller { chords[0] } else { (chords[0] - bend * sweep).max(1.5 * chords[1]) };
    let section = |share: f64| {
        let chord = if share < bend { chords[0] + share / bend * (at_bend - chords[0]) } else { at_bend + (share - bend) / (1.0 - bend) * (chords[1] - at_bend) };
        let place = vec3(front - sweep * share, side * (inner + share * (0.5 * span - inner)), z + rise * share.powf(1.5));
        (share, Section { front: place, along: -FORWARD, across: UP, chord, thick: (0.14 - 0.04 * share) * chord })
    };
    let mut sections: Vec<(f64, Section)> = [0.0, 0.18, bend, 0.5, 0.65, 0.8, 0.92].into_iter().map(section).collect();
    sections.push(section(1.0));
    Foil { sections }
}

fn wing_on(hull: &mut Builder, painted: &mut Builder, wing: &Foil, size: &Size, side: f64) {
    let Size { span, .. } = *size;
    wing.build(hull, WING);
    let is_jet = !size.is_propeller;
    let first = if is_jet { 0.10 } else { 0.08 };
    for face in [1.0, -1.0] {
        // The bare front edge, and the gaps before the flaps and the aileron.
        wing.strip(hull, [0.0, 0.055], [first, 0.97], face, BARE);
        wing.strip(hull, [0.715, 0.728], [first, 0.72], face, GAP);
        wing.strip(hull, [0.745, 0.757], [0.75, 0.93], face, GAP);
        for share in [0.355, 0.72, 0.75, 0.93] {
            wing.strip(hull, [0.72, 0.99], [share, share + 0.05 / (0.5 * span)], face, GAP);
        }
    }
    let tip = wing.at(1.0);
    if is_jet {
        for i in 0..5 {
            let share = [0.13, 0.22, 0.43, 0.53, 0.63][i];
            wing.strip(hull, [0.56, 0.57], [share, share + 0.07], 1.0, GAP);
        }
        // What the flaps run on.
        for share in [0.24, 0.45, 0.64] {
            let (from, chord) = (wing.point(0.52, share, -1.0, 0.0), wing.at(share).chord);
            let long = 0.62 * chord;
            let r = 0.045 * chord + 0.08;
            let stations = [(-1.0, 0.02), (-0.8, 0.55), (-0.45, 1.0), (-0.15, 0.7), (0.0, 0.1)].map(|(x, wide)| (from.x + x * long, from.z - 0.4 * r + 0.10 * x * long, wide * r));
            Tube::smooth(from.y, &stations, 3).build(hull, [0.0, 2.0 * PI], 10, WING);
        }
        // The tip bends up in an arc, and goes on.
        let bend = 0.022 * span;
        let mut sections = vec![(0.0, tip)];
        let mut place = tip.front;
        let mut before = 0.0;
        for i in 1..8 {
            let share = i as f64 / 7.0;
            let angle: f64 = 1.25 * (share / 0.6).min(1.0);
            let step = if share <= 0.6 { 1.25 * bend * (share - before) / 0.6 } else { 0.034 * span * (share - before) / 0.4 };
            place += (vec3(0.0, side * angle.cos(), angle.sin()) - FORWARD * 0.75) * step;
            let chord = tip.chord * (1.0 - 0.62 * share);
            sections.push((share, Section { front: place, along: -FORWARD, across: vec3(0.0, -side * angle.sin(), angle.cos()), chord, thick: 0.09 * chord }));
            before = share;
        }
        Foil { sections }.build(painted, PAINT);
    }
    let light = tip.front + vec3(-0.10, -side * 0.15, 0.0);
    hull.block(light - vec3(0.16, 0.10, 0.06), light + vec3(0.14, 0.10, 0.07), if side > 0.0 { RED } else { GREEN });
}

/// The flaps and spoilers of one wing.
fn movables(flaps: &mut Builder, spoilers: &mut Builder, wing: &Foil) {
    let tilted = |angle: f64| (-FORWARD * angle.cos() - UP * angle.sin(), UP * angle.cos() - FORWARD * angle.sin());
    let plate = |from: f64, end: f64, at: &dyn Fn(f64) -> Vec3, angle: f64, long: f64, thick: f64| {
        let (along, across) = tilted(angle);
        let section = |share: f64| {
            let chord = long * wing.at(share).chord;
            Section { front: at(share), along, across, chord, thick: thick * chord }
        };
        Foil { sections: vec![(0.0, section(from)), (1.0, section(end))] }
    };
    for (from, end) in [(0.11, 0.345), (0.37, 0.715)] {
        let at = |share: f64| {
            let chord = wing.at(share).chord;
            wing.point(0.80, share, -1.0, 0.0) + vec3(0.0, 0.0, -0.012 * chord)
        };
        plate(from, end, &at, 0.55, 0.30, 0.13).build(flaps, WING);
    }
    for (from, end) in [(0.14, 0.33), (0.40, 0.70)] {
        let at = |share: f64| wing.point(0.57, share, 1.0, 0.02);
        plate(from, end, &at, -0.85, 0.13, 0.12).build(spoilers, HULL);
    }
}

/// `y` is where its middle is.
fn jet(painted: &mut Builder, hull: &mut Builder, size: &Size, wing: &Foil, y: f64) {
    let inner = 0.3 * size.radius;
    let share = (y.abs() - inner) / (0.5 * size.span - inner);
    let under = wing.at(share);
    let r = size.engine;
    let long = 3.5 * r;
    let (x, z) = (under.front.x + 0.40 * long, under.front.z - 1.28 * r);
    let ring = |back: f64, wide: f64| (x - back * long, z, wide * r);
    // The cowl, its bare lip, and the duct inside.
    let cowl = Tube::smooth(y, &[ring(0.80, 0.78), ring(0.62, 0.93), ring(0.38, 1.0), ring(0.16, 0.99), ring(0.05, 0.94)], 3);
    cowl.build(painted, [0.0, 2.0 * PI], 32, PAINT);
    cowl.piece(hull, [x - 0.445 * long, x - 0.435 * long], [0.0, 2.0 * PI], [1, 32], 0.012, GAP);
    let circle = |(x, z, wide): (f64, f64, f64)| -> Vec<Vec3> {
        (0..33).map(|i| super::mesh::angles_of(i % 32, 32).0).map(|angle| vec3(x, y + wide * angle.sin(), z + wide * angle.cos())).collect()
    };
    let lip = [ring(0.05, 0.94), ring(0.02, 0.915), ring(0.004, 0.885), ring(0.0, 0.855), ring(0.006, 0.825), ring(0.03, 0.795), ring(0.06, 0.785)].map(circle);
    hull.surface(&lip, Side::AwayFrom(vec3(x - 0.3 * long, y, z)), BARE);
    let fan = x - 0.27 * long;
    hull.open = 0.6;
    hull.surface(&[ring(0.06, 0.785), ring(0.15, 0.80), ring(0.27, 0.82)].map(circle), Side::Towards(vec3(x - 0.15 * long, y, z)), DUCT);
    hull.open = 0.35;
    disc(hull, vec3(fan, y, z), [0.0, 0.82 * r], 1.0, DARK);
    hull.open = 0.7;
    for i in 0..22 {
        let angle = i as f64 / 22.0 * 2.0 * PI;
        let point = |wide: f64, turn: f64, front: f64| vec3(fan + front * r, y + wide * r * (angle + turn).sin(), z + wide * r * (angle + turn).cos());
        // Each is twisted, and bent at its tip.
        hull.face([point(0.24, 0.0, 0.04), point(0.24, 0.24, 0.12), point(0.55, 0.20, 0.13), point(0.55, 0.04, 0.03)], vec3(fan - 5.0, y, z), BLADE);
        hull.face([point(0.55, 0.04, 0.03), point(0.55, 0.20, 0.13), point(0.80, 0.23, 0.12), point(0.80, 0.10, 0.02)], vec3(fan - 5.0, y, z), BLADE);
    }
    hull.open = 1.0;
    hull.body(y, &[(fan, z, 0.27 * r), (fan + 0.16 * r, z, 0.23 * r), (fan + 0.32 * r, z, 0.12 * r), (fan + 0.40 * r, z, 0.01)], 16, DUCT);
    // What comes out behind: the cold air around, and the hot one in the middle.
    disc(hull, vec3(x - 0.79 * long, y, z), [0.50 * r, 0.785 * r], -1.0, DARK);
    hull.body(y, &[ring(1.04, 0.33), ring(0.94, 0.44), ring(0.78, 0.55)], 24, HOT);
    disc(hull, vec3(x - 1.03 * long, y, z), [0.0, 0.335 * r], -1.0, DARK);
    hull.body(y, &[ring(1.20, 0.02), ring(1.12, 0.13), ring(1.02, 0.22)], 14, HOT);
    // What holds it below the wing.
    let pylon = |z: f64, front: f64, chord: f64| Section { front: vec3(front, y, z), along: -FORWARD, across: LEFT, chord, thick: 0.30 * r };
    let top = under.front.z - 0.01 * under.chord;
    Foil { sections: vec![(0.0, pylon(z + 0.6 * r, x - 0.22 * long, 0.80 * long)), (1.0, pylon(top, under.front.x + 0.12 * long, 0.95 * long))] }.build(hull, WING);
}

fn turboprop(painted: &mut Builder, hull: &mut Builder, size: &Size, y: f64) {
    let (x, z, r) = (0.10 * size.length + 0.4, size.height + 1.35, size.engine);
    let stations = [(x - 5.0, z - 0.1, 0.06), (x - 4.0, z - 0.1, 0.45 * r), (x - 2.6, z - 0.06, 0.88 * r), (x - 1.2, z, r), (x - 0.35, z, 0.80 * r), (x - 0.02, z, 0.52 * r)];
    let cowl = Tube::smooth(y, &stations, 3);
    cowl.build(painted, [0.0, 2.0 * PI], 24, PAINT);
    cowl.piece(hull, [x - 1.62, x - 1.59], [0.0, 2.0 * PI], [1, 24], 0.012, GAP);
    // The hub, the air's way in below it, and the pipes at the sides.
    hull.body(y, &[(x - 0.02, z, 0.27), (x + 0.12, z, 0.26), (x + 0.32, z, 0.17), (x + 0.45, z, 0.01)], 16, BARE);
    hull.block(vec3(x - 0.5, y - 0.26, z - 0.98 * r), vec3(x - 0.10, y + 0.26, z - 0.62 * r), BARE);
    hull.block(vec3(x - 0.12, y - 0.20, z - 0.92 * r), vec3(x - 0.09, y + 0.20, z - 0.68 * r), DARK);
    for side in [1.0, -1.0] {
        hull.body(y + side * 0.42, &[(x - 2.35, z - 0.05, 0.13), (x - 1.8, z - 0.05, 0.15), (x - 1.4, z - 0.05, 0.05)], 10, HOT);
    }
}

/// Six of them, about x.
fn blades(to: &mut Builder) {
    for i in 0..6 {
        let around = math::Quat::about(FORWARD, i as f64 * PI / 3.0);
        for (from, end, half, twist, finish) in [(0.15, 0.60, 0.09, 0.75, DARK), (0.60, 1.25, 0.14, 0.50, DARK), (1.25, 1.75, 0.13, 0.32, DARK), (1.75, 1.92, 0.10, 0.25, TIP)] {
            to.turn = around.times(math::Quat::about(UP, twist));
            to.block(vec3(-0.022, -half, from), vec3(0.022, half, end), finish);
        }
    }
}

/// On top of the fin of the propeller aircraft.
fn tailplane(to: &mut Builder, size: &Size, side: f64, tail: f64) {
    let Size { length, radius, height, span, .. } = *size;
    let chord = 0.55 * size.chords[0];
    let (x, z, reach) = if size.is_propeller {
        (tail + 2.2, height + radius + 0.95 * size.fin, 0.15 * span)
    } else {
        (tail + 0.12 * length, height + 0.45 * radius, 0.18 * span)
    };
    let section = |share: f64| {
        let long = chord * (1.0 - 0.58 * share);
        (share, Section { front: vec3(x - 0.45 * size.sweep * share, side * reach * share, z + 0.1 * reach * share), along: -FORWARD, across: UP, chord: long, thick: 0.10 * long })
    };
    let foil = Foil { sections: vec![section(0.0), section(0.5), section(0.9), section(1.0)] };
    foil.build(to, WING);
    for face in [1.0, -1.0] {
        foil.strip(to, [0.0, 0.06], [0.25, 0.97], face, BARE);
        foil.strip(to, [0.68, 0.70], [0.30, 0.95], face, GAP);
    }
}

fn fin(painted: &mut Builder, hull: &mut Builder, size: &Size, tail: f64) {
    let Size { length, radius, height, .. } = *size;
    let chord = 0.17 * length;
    let (low, high) = (height + 0.55 * radius, height + radius + size.fin);
    // Its front edge begins far ahead on the hull and then bends up.
    let section = |share: f64| {
        let long = chord * (1.0 - 0.58 * share);
        let back = tail + 0.06 * length + share * (-0.02 * chord - 0.06 * length);
        let ahead = 0.55 * chord * (1.0 - share / 0.30).max(0.0).powi(2);
        (share, Section { front: vec3(back + long + ahead, 0.0, low + share * (high - low)), along: -FORWARD, across: LEFT, chord: long + ahead, thick: 0.10 * long })
    };
    let fin = Foil { sections: [0.0, 0.06, 0.12, 0.18, 0.24, 0.30, 0.65, 0.97, 1.0].into_iter().map(section).collect() };
    fin.build(painted, PAINT);
    for side in [1.0, -1.0] {
        fin.strip(hull, [0.0, 0.035], [0.32, 0.97], side, BARE);
        // The bird is over the rudder's gap.
        fin.strip(hull, [0.70, 0.71], [0.22, 0.96], side, GAP);
    }
    livery::bird(hull, &fin, HULL);
}

/// Aerials, and the red lights at the top and below.
fn aerials(to: &mut Builder, tube: &Tube, size: &Size, nose: f64) {
    let Size { length, radius, height, .. } = *size;
    for share in [0.24, 0.52] {
        let foot = tube.point(nose - share * length, 0.0, -0.05);
        let section = |up: f64, back: f64, chord: f64| Section { front: foot + vec3(-back, 0.0, up), along: -FORWARD, across: LEFT, chord, thick: 0.08 };
        Foil { sections: vec![(0.0, section(0.0, 0.0, 0.55)), (1.0, section(0.50, 0.30, 0.25))] }.build(to, HULL);
    }
    if length > 50.0 {
        // The aerial for satellites.
        let x = nose - 0.40 * length;
        let stations = [(x - 1.7, 0.02), (x - 1.2, 0.35), (x, 0.45), (x + 1.0, 0.35), (x + 1.5, 0.02)].map(|(x, r)| (x, height + 0.985 * radius, r));
        Tube::smooth(0.0, &stations, 3).build(to, [-1.7, 1.7], 10, HULL);
    }
    let top = tube.point(nose - 0.45 * length, 0.0, 0.0);
    to.block(top - vec3(0.14, 0.10, 0.05), top + vec3(0.14, 0.10, 0.16), RED);
    let below = tube.point(nose - 0.33 * length, PI, 0.0);
    to.block(below - vec3(0.14, 0.10, 0.14), below + vec3(0.14, 0.10, 0.05), RED);
}
