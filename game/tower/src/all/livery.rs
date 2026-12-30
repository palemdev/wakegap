//! What makes an aircraft that of its airline: the name on the hull and the bird on the fin.

use super::form::{Foil, Tube};
use super::mesh::Builder;
use tb_types::Finish;

/// The airlines, which are all named after birds. The order is that of the shapes.
pub(super) const AIRLINES: [(&str, &str); 8] = [
    ("MWE", "MÖWE"),
    ("FLK", "FALKE"),
    ("KRA", "KRANICH"),
    ("DOL", "DOHLE"),
    ("ELS", "ELSTER"),
    ("RAB", "RAABE"),
    ("SPZ", "SPATZ"),
    ("MIL", "MILAN"),
];

/// Of a letter's height, which is 6.
const HALF_STROKE: f64 = 0.45;
const GAP: f64 = 1.7;

type Line = &'static [(f64, f64)];

/// The strokes of a letter, in a grid whose y goes up from 0 to 6, and its width.
fn letter(letter: char) -> (&'static [Line], f64) {
    match letter {
        'A' => (&[&[(0.0, 0.0), (1.7, 6.0), (3.4, 0.0)], &[(0.6, 1.9), (2.8, 1.9)]], 3.4),
        'B' => (&[&[(0.0, 0.0), (0.0, 6.0), (2.3, 6.0), (3.0, 5.3), (3.0, 3.9), (2.3, 3.1), (0.0, 3.1)], &[(2.3, 3.1), (3.1, 2.4), (3.1, 0.8), (2.3, 0.0), (0.0, 0.0)]], 3.1),
        'C' => (&[&[(3.0, 1.0), (2.1, 0.0), (0.9, 0.0), (0.0, 1.0), (0.0, 5.0), (0.9, 6.0), (2.1, 6.0), (3.0, 5.0)]], 3.0),
        'D' => (&[&[(0.0, 0.0), (0.0, 6.0), (2.0, 6.0), (3.1, 4.9), (3.1, 1.1), (2.0, 0.0), (0.0, 0.0)]], 3.1),
        'E' => (&[&[(2.8, 0.0), (0.0, 0.0), (0.0, 6.0), (2.8, 6.0)], &[(0.0, 3.1), (2.4, 3.1)]], 2.8),
        'F' => (&[&[(0.0, 0.0), (0.0, 6.0), (2.8, 6.0)], &[(0.0, 3.1), (2.3, 3.1)]], 2.8),
        'H' => (&[&[(0.0, 0.0), (0.0, 6.0)], &[(3.0, 0.0), (3.0, 6.0)], &[(0.0, 3.1), (3.0, 3.1)]], 3.0),
        'I' => (&[&[(0.0, 0.0), (0.0, 6.0)]], 0.0),
        'K' => (&[&[(0.0, 0.0), (0.0, 6.0)], &[(3.0, 6.0), (0.0, 2.6)], &[(1.1, 3.8), (3.1, 0.0)]], 3.1),
        'L' => (&[&[(0.0, 6.0), (0.0, 0.0), (2.7, 0.0)]], 2.7),
        'M' => (&[&[(0.0, 0.0), (0.0, 6.0), (1.9, 2.2), (3.8, 6.0), (3.8, 0.0)]], 3.8),
        'N' => (&[&[(0.0, 0.0), (0.0, 6.0), (3.1, 0.0), (3.1, 6.0)]], 3.1),
        'O' => (&[&[(0.9, 0.0), (0.0, 1.0), (0.0, 5.0), (0.9, 6.0), (2.3, 6.0), (3.2, 5.0), (3.2, 1.0), (2.3, 0.0), (0.9, 0.0)]], 3.2),
        'Ö' => (
            &[
                &[(0.9, 0.0), (0.0, 0.9), (0.0, 3.9), (0.9, 4.8), (2.3, 4.8), (3.2, 3.9), (3.2, 0.9), (2.3, 0.0), (0.9, 0.0)],
                &[(0.7, 6.3), (1.0, 6.3)],
                &[(2.2, 6.3), (2.5, 6.3)],
            ],
            3.2,
        ),
        'P' => (&[&[(0.0, 0.0), (0.0, 6.0), (2.3, 6.0), (3.0, 5.2), (3.0, 3.6), (2.3, 2.8), (0.0, 2.8)]], 3.0),
        'R' => (&[&[(0.0, 0.0), (0.0, 6.0), (2.3, 6.0), (3.0, 5.2), (3.0, 3.7), (2.3, 2.9), (0.0, 2.9)], &[(1.5, 2.9), (3.1, 0.0)]], 3.1),
        'S' => (&[&[(0.0, 0.9), (0.9, 0.0), (2.2, 0.0), (3.0, 0.9), (3.0, 2.2), (2.2, 3.0), (0.8, 3.1), (0.0, 3.9), (0.0, 5.1), (0.8, 6.0), (2.1, 6.0), (3.0, 5.1)]], 3.0),
        'T' => (&[&[(0.0, 6.0), (3.2, 6.0)], &[(1.6, 6.0), (1.6, 0.0)]], 3.2),
        'W' => (&[&[(0.0, 6.0), (1.1, 0.0), (2.3, 4.6), (3.5, 0.0), (4.6, 6.0)]], 4.6),
        'Z' => (&[&[(0.0, 6.0), (3.0, 6.0), (0.0, 0.0), (3.0, 0.0)]], 3.0),
        _ => (&[], 2.0),
    }
}

/// On both sides of a hull, beginning or ending at `x`, which is near the nose. `angle` is that of the letters' middle, and `high`
/// their height in m.
pub(super) fn name(to: &mut Builder, hull: &Tube, text: &str, x: f64, angle: f64, high: f64, finish: Finish) {
    let unit = high / 6.0;
    let radius = hull.at(x).1.max(0.1);
    let width = text.chars().map(|c| letter(c).1 + GAP).sum::<f64>() - GAP;
    for side in [1.0, -1.0] {
        // Whoever looks at the left side has the nose at the left, and at the right side at the right.
        let place = |(s, t): (f64, f64)| {
            let behind = if side > 0.0 { s } else { width - s };
            (x - unit * behind, side * (angle - (t - 3.0) * unit / radius))
        };
        let mut from = 0.0;
        for c in text.chars() {
            let (lines, wide) = letter(c);
            for line in lines {
                for i in 1..line.len() {
                    stroke(to, hull, line[i - 1], line[i], &|(s, t)| place((from + s, t)), finish);
                }
            }
            from += wide + GAP;
        }
    }
}

fn stroke(to: &mut Builder, hull: &Tube, a: (f64, f64), b: (f64, f64), place: &impl Fn((f64, f64)) -> (f64, f64), finish: Finish) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let long = dx.hypot(dy).max(1e-6);
    let (ex, ey) = (dx / long * HALF_STROKE, dy / long * HALF_STROKE);
    let (from, end) = ((a.0 - ex, a.1 - ey), (b.0 + ex, b.1 + ey));
    // In pieces, since the hull is round.
    let parts = 1 + (1.5 * dy.abs()) as usize;
    let rows: Vec<Vec<(f64, f64)>> = (0..parts + 1)
        .map(|i| i as f64 / parts as f64)
        .map(|share| (from.0 + share * (end.0 - from.0), from.1 + share * (end.1 - from.1)))
        .map(|(s, t)| vec![place((s - ey, t + ex)), place((s + ey, t - ex))])
        .collect();
    hull.patch(to, &rows, 0.03, finish);
}

/// A bird in flight on both sides of a fin.
pub(super) fn bird(to: &mut Builder, fin: &Foil, finish: Finish) {
    // Along the wings from the back tip over the body to the front one, with half the width there: shares of chord and height.
    const LINE: [(f64, f64, f64); 9] = [
        (0.88, 0.70, 0.002),
        (0.78, 0.745, 0.012),
        (0.68, 0.735, 0.021),
        (0.59, 0.665, 0.030),
        (0.52, 0.600, 0.040),
        (0.45, 0.655, 0.030),
        (0.36, 0.700, 0.021),
        (0.26, 0.690, 0.012),
        (0.16, 0.630, 0.002),
    ];
    let rows: Vec<Vec<(f64, f64)>> = LINE.iter().map(|&(back, share, half)| vec![(back, share - half), (back, share + half)]).collect();
    for side in [1.0, -1.0] {
        fin.patch(to, &rows, side, 0.03, finish);
    }
}
