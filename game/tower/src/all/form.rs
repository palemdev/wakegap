//! Curved forms on which other things can lie: hulls, wings, and rods.

use super::mesh::{Builder, Side};
use math::{clamp, vec3, Vec3, FORWARD, LEFT, UP};
use tb_types::Finish;

/// A round body along x, whose radius and height change on the way.
pub(super) struct Tube {
    pub y: f64,
    /// x, the middle's z and the radius, from the tail to the nose.
    stations: Vec<(f64, f64, f64)>,
}

impl Tube {
    /// Exactly through these.
    pub fn new(y: f64, stations: Vec<(f64, f64, f64)>) -> Tube {
        Tube { y, stations }
    }

    /// Smoothly through these, in `steps` pieces between two of them.
    pub fn smooth(y: f64, through: &[(f64, f64, f64)], steps: usize) -> Tube {
        let mut stations = Vec::new();
        let last = through.len().max(1) - 1;
        for i in 0..last {
            let (a, b, c, d) = (through[i.max(1) - 1], through[i], through[i + 1], through[(i + 2).min(last)]);
            for step in 0..steps {
                let share = step as f64 / steps as f64;
                stations.push((
                    b.0 + share * (c.0 - b.0),
                    between([(a.0, a.1), (b.0, b.1), (c.0, c.1), (d.0, d.1)], share),
                    between([(a.0, a.2), (b.0, b.2), (c.0, c.2), (d.0, d.2)], share),
                ));
            }
        }
        stations.extend(through.last().copied());
        Tube { y, stations }
    }

    /// The middle's z and the radius there.
    pub fn at(&self, x: f64) -> (f64, f64) {
        let Some(&first) = self.stations.first() else { return (0.0, 0.0) };
        let mut before = first;
        for &station in &self.stations {
            if station.0 >= x {
                let long = station.0 - before.0;
                let share = if long > 0.0 { clamp((x - before.0) / long, 0.0, 1.0) } else { 1.0 };
                return (before.1 + share * (station.1 - before.1), before.2 + share * (station.2 - before.2));
            }
            before = station;
        }
        (before.1, before.2)
    }

    /// On the surface or `out` from it. The angle is 0 at the top, and grows to the left.
    pub fn point(&self, x: f64, angle: f64, out: f64) -> Vec3 {
        let (z, radius) = self.at(x);
        vec3(x, self.y + (radius + out) * angle.sin(), z + (radius + out) * angle.cos())
    }

    fn normal(&self, x: f64, angle: f64) -> Vec3 {
        let (Some(first), Some(last)) = (self.stations.first(), self.stations.last()) else { return UP };
        let step = 0.004 * (last.0 - first.0);
        let (from, to) = ((x - step).max(first.0), (x + step).min(last.0));
        let ((z0, r0), (z1, r1)) = (self.at(from), self.at(to));
        let long = (to - from).max(1e-6);
        let slope = (r1 - r0) / long + angle.cos() * (z1 - z0) / long;
        vec3(-slope, angle.sin(), angle.cos()).normalized_or(UP)
    }

    /// What lies on it, in rows of places (x, angle).
    pub fn patch(&self, to: &mut Builder, rows: &[Vec<(f64, f64)>], out: f64, finish: Finish) {
        let points: Vec<Vec<Vec3>> = rows.iter().map(|row| row.iter().map(|&(x, angle)| self.point(x, angle, out)).collect()).collect();
        let normals: Vec<Vec<Vec3>> = rows.iter().map(|row| row.iter().map(|&(x, angle)| self.normal(x, angle)).collect()).collect();
        to.surface_with(&points, &normals, finish);
    }

    /// A piece of it between two x and two angles, as fine as its own surface along x.
    pub fn piece(&self, to: &mut Builder, x: [f64; 2], angles: [f64; 2], parts: [usize; 2], out: f64, finish: Finish) {
        let rows: Vec<Vec<(f64, f64)>> = (0..parts[0] + 1)
            .map(|i| x[0] + (x[1] - x[0]) * i as f64 / parts[0].max(1) as f64)
            .map(|x| (0..parts[1] + 1).map(|j| (x, angles[0] + (angles[1] - angles[0]) * j as f64 / parts[1].max(1) as f64)).collect())
            .collect();
        self.patch(to, &rows, out, finish);
    }

    /// All of it between two angles.
    pub fn build(&self, to: &mut Builder, angles: [f64; 2], sides: usize, finish: Finish) {
        let rows: Vec<Vec<(f64, f64)>> = self
            .stations
            .iter()
            .map(|station| (0..sides + 1).map(|j| (station.0, angles[0] + (angles[1] - angles[0]) * j as f64 / sides.max(1) as f64)).collect())
            .collect();
        self.patch(to, &rows, 0.0, finish);
    }
}

/// Between the second and the third of four points (place, value), and never beyond these two.
fn between(points: [(f64, f64); 4], share: f64) -> f64 {
    let [a, b, c, d] = points;
    let long = c.0 - b.0;
    let slope = |from: (f64, f64), to: (f64, f64)| if to.0 > from.0 { (to.1 - from.1) / (to.0 - from.0) * long } else { 0.0 };
    let (start, end) = (slope(a, c), slope(b, d));
    let (s2, s3) = (share * share, share * share * share);
    let value = (2.0 * s3 - 3.0 * s2 + 1.0) * b.1 + (s3 - 2.0 * s2 + share) * start + (3.0 * s2 - 2.0 * s3) * c.1 + (s3 - s2) * end;
    clamp(value, b.1.min(c.1), b.1.max(c.1))
}

/// Across a wing or a fin.
#[derive(Clone, Copy)]
pub(super) struct Section {
    /// Its front edge.
    pub front: Vec3,
    /// From the front to the back edge, and the way of its thickness. Both of length 1.
    pub along: Vec3,
    pub across: Vec3,
    pub chord: f64,
    pub thick: f64,
}

/// A wing, a fin or a flap.
pub(super) struct Foil {
    /// Each with its share of the way from the root to the tip, which grows.
    pub sections: Vec<(f64, Section)>,
}

/// Where on a chord its points are, from the front.
const CHORD: [f64; 9] = [0.0, 0.012, 0.05, 0.13, 0.25, 0.40, 0.60, 0.80, 1.0];

/// Half the thickness of an aerofoil there, for a whole one of 1.
fn half_thickness(share: f64) -> f64 {
    let x = clamp(share, 0.0, 1.0);
    5.0 * (0.2969 * x.sqrt() - 0.1260 * x - 0.3516 * x * x + 0.2843 * x * x * x - 0.1036 * x * x * x * x)
}

impl Foil {
    /// The section at a share of the way to the tip.
    pub fn at(&self, share: f64) -> Section {
        let mut before = self.sections[0];
        for &(place, section) in &self.sections {
            if place >= share {
                let long = place - before.0;
                let part = if long > 0.0 { clamp((share - before.0) / long, 0.0, 1.0) } else { 1.0 };
                let old = before.1;
                return Section {
                    front: old.front.blend(section.front, part),
                    along: old.along.blend(section.along, part).normalized_or(-FORWARD),
                    across: old.across.blend(section.across, part).normalized_or(UP),
                    chord: old.chord + part * (section.chord - old.chord),
                    thick: old.thick + part * (section.thick - old.thick),
                };
            }
            before = (place, section);
        }
        before.1
    }

    /// A share `back` of the chord from the front edge, on the side to which `across` points (1) or the other one (-1).
    pub fn point(&self, back: f64, share: f64, side: f64, out: f64) -> Vec3 {
        on(&self.at(share), back, side, out)
    }

    pub fn build(&self, to: &mut Builder, finish: Finish) {
        let mut rows = Vec::with_capacity(self.sections.len());
        let (mut middle, mut count) = (math::ZERO, 0.0);
        for (_, section) in &self.sections {
            let mut row: Vec<Vec3> = CHORD.iter().rev().map(|back| on(section, *back, 1.0, 0.0)).collect();
            row.extend(CHORD.iter().skip(1).map(|back| on(section, *back, -1.0, 0.0)));
            rows.push(row);
            middle += section.front + section.along * (0.4 * section.chord);
            count += 1.0;
        }
        to.surface(&rows, Side::AwayFrom(middle * (1.0 / count)), finish);
        // The tip is closed.
        if let Some(row) = rows.last() {
            let count = row.len();
            let half = count / 2;
            let upper: Vec<Vec3> = row[..half + 1].to_vec();
            let lower: Vec<Vec3> = (half..count).rev().map(|i| row[i]).collect();
            to.surface(&[upper, lower], Side::AwayFrom(middle * (1.0 / count as f64)), finish);
        }
    }

    /// What lies on one side of it, in rows of places (share of the chord, share of the way to the tip).
    pub fn patch(&self, to: &mut Builder, rows: &[Vec<(f64, f64)>], side: f64, out: f64, finish: Finish) {
        let points: Vec<Vec<Vec3>> = rows.iter().map(|row| row.iter().map(|&(back, share)| self.point(back, share, side, out)).collect()).collect();
        let normals: Vec<Vec<Vec3>> = rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|&(back, share)| {
                        let section = self.at(share);
                        let step = 0.02;
                        let slope = (half_thickness(back + step) - half_thickness(back - step)) * section.thick / (2.0 * step * section.chord.max(1e-6));
                        (section.across * side - section.along * slope).normalized_or(UP)
                    })
                    .collect()
            })
            .collect();
        to.surface_with(&points, &normals, finish);
    }

    /// A piece between two shares of the chord and two of the way to the tip.
    pub fn strip(&self, to: &mut Builder, back: [f64; 2], share: [f64; 2], side: f64, finish: Finish) {
        let rows: Vec<Vec<(f64, f64)>> = (0..9)
            .map(|i| share[0] + (share[1] - share[0]) * i as f64 / 8.0)
            .map(|share| (0..3).map(|j| (back[0] + (back[1] - back[0]) * j as f64 / 2.0, share)).collect())
            .collect();
        self.patch(to, &rows, side, ON_WING, finish);
    }
}

/// How far what is painted on a wing is above it, in m.
const ON_WING: f64 = 0.02;

fn on(section: &Section, back: f64, side: f64, out: f64) -> Vec3 {
    section.front + section.along * (back * section.chord) + section.across * (side * (half_thickness(back) * section.thick + out))
}

/// A round rod between two points.
pub(super) fn rod(to: &mut Builder, from: Vec3, end: Vec3, radius: f64, finish: Finish) {
    let way = (end - from).normalized_or(UP);
    let aside = way.cross(if way.z.abs() > 0.8 { FORWARD } else { UP }).normalized_or(LEFT);
    let other = way.cross(aside);
    let sides = 8;
    let normals: Vec<Vec3> = (0..sides + 1).map(|i| super::mesh::angles_of(i % sides, sides).0).map(|angle| aside * angle.cos() + other * angle.sin()).collect();
    let ring = |middle: Vec3| -> Vec<Vec3> { normals.iter().map(|normal| middle + *normal * radius).collect() };
    to.surface_with(&[ring(from), ring(end)], &[normals.clone(), normals.clone()], finish);
}

/// A flat ring or disc across x, seen from the side to which `way` points along x.
pub(super) fn disc(to: &mut Builder, middle: Vec3, radii: [f64; 2], way: f64, finish: Finish) {
    let sides = 24;
    let ring = |radius: f64| -> Vec<Vec3> {
        (0..sides + 1).map(|i| super::mesh::angles_of(i % sides, sides).0).map(|angle| middle + vec3(0.0, radius * angle.cos(), radius * angle.sin())).collect()
    };
    to.surface_with(&[ring(radii[0]), ring(radii[1])], &[vec![FORWARD * way; sides + 1], vec![FORWARD * way; sides + 1]], finish);
}

/// A wheel whose axle runs along y.
pub(super) fn wheel(to: &mut Builder, middle: Vec3, radius: f64, width: f64, tyre: Finish, hub: Finish) {
    let sides = 18;
    let half = 0.5 * width;
    let ring = |y: f64, radius: f64| -> Vec<Vec3> {
        (0..sides + 1).map(|i| super::mesh::angles_of(i % sides, sides).0).map(|angle| middle + vec3(radius * angle.sin(), y, radius * angle.cos())).collect()
    };
    let rows = [ring(-half, 0.55 * radius), ring(-half, 0.88 * radius), ring(-0.6 * half, radius), ring(0.6 * half, radius), ring(half, 0.88 * radius), ring(half, 0.55 * radius)];
    to.surface(&rows, Side::AwayFrom(middle), tyre);
    for side in [1.0, -1.0] {
        // The rim, a little inside.
        let normals = [vec![LEFT * side; sides + 1], vec![LEFT * side; sides + 1]];
        to.surface_with(&[ring(side * 0.8 * half, 0.0), ring(side * 0.8 * half, 0.6 * radius)], &normals, hub);
    }
}
