//! The aircraft's shapes, which are made up: four sizes, one for each wake category.
//!
//! x is forward, y left and z up, and the origin is on the ground below the main wheels' axle.

use super::mesh::{Builder, Section};
use flight::WakeCategory;
use math::{vec3, Vec3, UP};
use tb_types::{Finish, Material, Shape};

const HULL: Finish = Finish::new(Material::Paint, [0.80, 0.81, 0.83]);
/// The airline's colour comes from the tint.
const PAINT: Finish = Finish::new(Material::Paint, [1.0, 1.0, 1.0]);
const WING: Finish = Finish::new(Material::Steel, [0.50, 0.52, 0.55]);
const PANE: Finish = Finish::new(Material::Glass, [0.02, 0.025, 0.03]);
const DARK: Finish = Finish::new(Material::Plastic, [0.03, 0.03, 0.035]);
const TYRE: Finish = Finish::new(Material::Rubber, [0.03, 0.03, 0.03]);
const STRUT: Finish = Finish::new(Material::Steel, [0.55, 0.55, 0.56]);
const LEFT_SIDE: Vec3 = Vec3 { x: 0.0, y: 1.0, z: 0.0 };

/// The parts of one aircraft.
pub struct Parts {
    /// In the airline's colour.
    pub painted: Shape,
    pub hull: Shape,
    pub gear: Shape,
    /// One propeller around its hub, turning about x. Empty without any.
    pub propeller: Shape,
}

/// In m.
struct Size {
    length: f64,
    radius: f64,
    /// Of the hull's middle above the ground.
    height: f64,
    span: f64,
    /// Of the wing at the hull and at its tip, and how far back the tip is.
    chords: [f64; 2],
    sweep: f64,
    /// Of the fin above the hull.
    fin: f64,
    /// How far to the side the engines are, and their radius.
    engines: &'static [f64],
    engine: f64,
    is_propeller: bool,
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

pub fn parts(kind: WakeCategory) -> Parts {
    let size = size(kind);
    let (mut painted, mut hull, mut gear, mut propeller) = (Builder::new(), Builder::new(), Builder::new(), Builder::new());
    let Size { length, radius, height, span, .. } = size;
    let (nose, tail) = (0.47 * length, -0.53 * length);

    // From the tail, which sweeps up, to the nose, which droops.
    let station = |share: f64, lift: f64, wide: f64| (tail + share * length, height + lift * radius, wide * radius);
    let stations = [
        station(0.0, 0.55, 0.06), station(0.02, 0.52, 0.20), station(0.10, 0.36, 0.46), station(0.20, 0.17, 0.74), station(0.30, 0.03, 0.96),
        station(0.34, 0.0, 1.0), station(0.60, 0.0, 1.0), station(0.88, 0.0, 1.0), station(0.92, -0.02, 0.94), station(0.955, -0.07, 0.77),
        station(0.98, -0.14, 0.52), station(0.995, -0.19, 0.24), station(1.0, -0.21, 0.02),
    ];
    hull.body(0.0, &stations, 28, HULL);
    windows(&mut hull, &size, nose);

    // The wings, which rise towards their tips. Those of the propeller aircraft are above the hull.
    let root_z = if size.is_propeller { height + 0.95 * radius } else { height - 0.55 * radius };
    let front = 0.10 * length + if size.is_propeller { 0.0 } else { 0.35 * size.chords[0] };
    for side in [1.0, -1.0] {
        let inner = vec3(front, side * 0.3 * radius, root_z);
        let rise = if size.is_propeller { 0.0 } else { 0.05 * span };
        let outer = vec3(front - size.sweep, side * 0.5 * span, root_z + rise);
        let root = Section { front: inner, chord: size.chords[0], thick: 0.13 * size.chords[0] };
        let tip = Section { front: outer, chord: size.chords[1], thick: 0.10 * size.chords[1] };
        hull.wing(root, tip, UP, WING);
        if !size.is_propeller {
            // A bent tip.
            let up = Section { front: outer + vec3(-0.9 * size.chords[1], side * 0.02 * span, 0.035 * span), chord: 0.5 * size.chords[1], thick: 0.08 };
            painted.wing(tip, up, LEFT_SIDE, PAINT);
        }
        // The tailplane, which is on top of the fin of the propeller aircraft.
        let chord = 0.55 * size.chords[0];
        let (x, z, reach) = if size.is_propeller {
            (tail + 2.2, height + radius + 0.93 * size.fin, 0.15 * span)
        } else {
            (tail + 0.12 * length, height + 0.45 * radius, 0.18 * span)
        };
        let root = Section { front: vec3(x, 0.0, z), chord, thick: 0.11 * chord };
        let tip = Section { front: vec3(x - 0.45 * size.sweep, side * reach, z + 0.1 * reach), chord: 0.45 * chord, thick: 0.05 * chord };
        hull.wing(root, tip, UP, WING);

        for &y in size.engines {
            // The leading edge is further back out there.
            let share = y / (0.5 * span);
            let edge = front - share * size.sweep;
            let (r, long) = (size.engine, 3.6 * size.engine);
            let (x, z) = if size.is_propeller { (edge + 0.4, height + 1.35) } else { (edge + 0.35 * long, root_z + share * rise - 1.25 * r) };
            let y = side * y;
            let stations = if size.is_propeller {
                vec![(x - 5.0, z, 0.1), (x - 3.0, z, 0.8 * r), (x - 0.6, z, r), (x - 0.1, z, 0.6 * r), (x + 0.3, z, 0.05)]
            } else {
                vec![(x - long, z, 0.45 * r), (x - 0.7 * long, z, 0.85 * r), (x - 0.3 * long, z, r), (x - 0.05 * long, z, 0.96 * r), (x, z, 0.86 * r)]
            };
            painted.body(y, &stations, 18, PAINT);
            if !size.is_propeller {
                // The fan, a little inside, and what comes out behind.
                hull.body(y, &[(x - 0.25 * r, z, 0.86 * r), (x - 0.20 * r, z, 0.02)], 18, DARK);
                hull.body(y, &[(x - 1.2 * long, z, 0.05), (x - long, z, 0.44 * r)], 12, DARK);
                let pylon = |z: f64| Section { front: vec3(x - 0.25 * long, y, z), chord: 0.9 * long, thick: 0.35 * r };
                hull.wing(pylon(z + 0.6 * r), pylon(z + 1.7 * r), LEFT_SIDE, WING);
            }
        }
    }
    let chord = 0.17 * length;
    let root = Section { front: vec3(tail + 0.06 * length + chord, 0.0, height + 0.55 * radius), chord, thick: 0.10 * chord };
    let tip = Section { front: vec3(tail + 0.4 * chord, 0.0, height + radius + size.fin), chord: 0.42 * chord, thick: 0.04 * chord };
    painted.wing(root, tip, LEFT_SIDE, PAINT);
    wheels(&mut gear, &size, nose);
    if size.is_propeller {
        for i in 0..4 {
            propeller.turn = math::Quat::about(math::FORWARD, i as f64 * std::f64::consts::FRAC_PI_2);
            propeller.block(vec3(-0.04, -0.13, 0.0), vec3(0.04, 0.13, 1.9), DARK);
        }
    }
    Parts { painted: painted.finish(), hull: hull.finish(), gear: gear.finish(), propeller: propeller.finish() }
}

/// Rows of panes along the hull, and those of the cockpit.
fn windows(hull: &mut Builder, size: &Size, nose: f64) {
    let Size { length, radius, height, .. } = *size;
    // The largest has two decks.
    let rows: &[f64] = if radius > 3.5 { &[0.02, 0.55] } else { &[0.22] };
    for &row in rows {
        let out = radius * (1.0 - row * row).max(0.0).sqrt() + 0.012;
        let count = (0.60 * length / 1.05) as usize;
        for i in 0..count {
            let x = nose - 0.14 * length - 1.05 * i as f64;
            for side in [1.0, -1.0] {
                let (z, y) = (height + row * radius, side * out);
                // The hull leans in there.
                let lean = 0.2 * row / (1.0 - row * row).max(0.1).sqrt();
                let slice = |x: f64| super::mesh::slice(x, z - 0.2, z + 0.2, 0.012 + 0.5 * lean * 0.4);
                hull.solid(y - side * 0.1 * lean, slice(x - 0.17), slice(x + 0.17), PANE);
            }
        }
    }
    // The cockpit's lie on the hull over the nose, between the stations that `parts` has there.
    let row = |share: f64, lift: f64, wide: f64| -> Vec<Vec3> {
        (0..15).map(|i| (i as f64 / 7.0 - 1.0) * 1.35).map(|angle| {
            let r = 1.015 * wide * radius;
            vec3(nose - (1.0 - share) * length, r * angle.sin(), height + lift * radius + r * angle.cos())
        }).collect()
    };
    let rows = [row(0.945, -0.056, 0.815), row(0.955, -0.07, 0.77), row(0.974, -0.123, 0.58)];
    hull.surface(&rows, super::mesh::Side::AwayFrom(vec3(nose - 0.1 * length, 0.0, height)), PANE);
}

fn wheels(gear: &mut Builder, size: &Size, nose: f64) {
    let Size { length, radius, height, .. } = *size;
    let r = 0.16 * radius + 0.22;
    let track = if size.is_propeller { 1.9 } else { 1.05 * radius + 0.6 };
    let bogies = ((length / 22.0) as usize).max(1);
    let mut wheel = |x: f64, y: f64| {
        // Round about y, so a body along x that is turned.
        gear.turn = math::Quat::about(UP, std::f64::consts::FRAC_PI_2);
        gear.offset = vec3(x, y, 0.0);
        let half = 0.4 * r;
        gear.body(0.0, &[(-half, r, 0.02), (-half, r, 0.9 * r), (-0.6 * half, r, r), (0.6 * half, r, r), (half, r, 0.9 * r), (half, r, 0.02)], 14, TYRE);
        gear.turn = math::IDENTITY;
        gear.offset = math::ZERO;
    };
    for side in [1.0, -1.0] {
        for i in 0..bogies {
            let x = 2.3 * r * (i as f64 - 0.5 * (bogies as f64 - 1.0));
            wheel(x, side * (track - 0.5 * r));
            wheel(x, side * (track + 0.5 * r));
        }
        wheel(nose - 0.12 * length, side * 0.45 * r);
    }
    let thick = 0.12 * radius;
    for (x, y) in [(0.0, track), (0.0, -track), (nose - 0.12 * length, 0.0)] {
        gear.block(vec3(x - thick, y - thick, r), vec3(x + thick, y + thick, height - 0.3 * radius), STRUT);
    }
}
