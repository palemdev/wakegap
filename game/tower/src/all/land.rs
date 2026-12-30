//! What lies around the airport: the sky, fields, woods, villages, and the high ground of the radar as hills.
//!
//! In the airport's axes, apart from the hills, whose corners are in the world's.

use super::field::GROUND;
use super::mesh::Builder;
use math::{clamp, vec3, UP};
use shift::Airport;
use std::f64::consts::{FRAC_PI_2, TAU};
use tb_types::{Finish, Material, Shape};

/// The radius of the sky in m, which the shader paints. All land is nearer.
const FAR: f64 = 60_000.0;
/// Small fields up to so far to each side, and large ones beyond.
const NEAR: f64 = 7_000.0;
const SMALL: f64 = 350.0;
const WIDE: f64 = 49_000.0;
const LARGE: f64 = 1_400.0;
/// So many trees stand in a small field that is a wood.
const TREES: usize = 85;
const BELOW: f64 = -0.5;
/// Nobody may fly nearer to the ground than this over high ground, so it is so much lower than its number, in feet.
const CLEARANCE: f64 = 1_000.0;

const fn grass(colour: [f64; 3]) -> Finish {
    Finish::new(Material::Grass, colour)
}

const FIELDS: [Finish; 7] = [
    grass([0.110, 0.180, 0.050]), grass([0.080, 0.145, 0.040]), grass([0.300, 0.245, 0.090]), grass([0.360, 0.300, 0.130]), grass([0.140, 0.200, 0.060]),
    grass([0.170, 0.115, 0.065]), grass([0.220, 0.230, 0.080]),
];
const WOOD: Finish = grass([0.028, 0.058, 0.022]);
const ROCK: Finish = grass([0.170, 0.165, 0.150]);

/// A number from 0 to 1 that belongs to a cell.
pub(super) fn chance(x: i64, y: i64, which: u64) -> f64 {
    let mut word = (x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (y as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f) ^ which.wrapping_mul(0x1656_67b1_9e37_79f9);
    word = (word ^ (word >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    word = (word ^ (word >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((word ^ (word >> 31)) >> 40) as f64 / 16_777_216.0
}

pub fn sky() -> Shape {
    let mut to = Builder::new();
    let rows: Vec<Vec<math::Vec3>> = [-0.1, 0.2, 0.5, 0.9, 1.3, FRAC_PI_2]
        .iter()
        .map(|&height: &f64| {
            (0..49).map(|i| (i % 48) as f64 / 48.0 * TAU).map(|angle| vec3(angle.cos() * height.cos(), angle.sin() * height.cos(), height.sin()) * FAR).collect()
        })
        .collect();
    let normals: Vec<Vec<math::Vec3>> = rows.iter().map(|row| row.iter().map(|point| *point * (-1.0 / FAR)).collect()).collect();
    to.surface_with(&rows, &normals, Finish::new(Material::Sky, [0.0; 3]));
    to.finish()
}

fn is_wood(x: i64, y: i64) -> bool {
    // Woods lie together, so a coarser number says most of it.
    0.6 * chance(x.div_euclid(3), y.div_euclid(3), 1) + 0.4 * chance(x, y, 2) > 0.66
}

/// Whether anything may stand in a small field. Not on the airport, nor below the last part of an approach.
fn is_open(x: f64, y: f64) -> bool {
    let [[x0, y0], [x1, y1]] = GROUND;
    let is_on_airport = x > x0 - SMALL && x < x1 + SMALL && y > y0 - SMALL && y < y1 + SMALL;
    !is_on_airport && !(y.abs() < 500.0 && x > -2_500.0 && x < 5_500.0)
}

fn is_village(x: i64, y: i64) -> bool {
    !is_wood(x, y) && chance(x.div_euclid(2), y.div_euclid(2), 3) > 0.965
}

pub fn fields() -> Shape {
    let mut to = Builder::new();
    for (step, far, hole, which) in [(SMALL, NEAR, 0.0, 10), (LARGE, WIDE, NEAR, 20)] {
        let count = (far / step).round() as i64;
        let empty = (hole / step).round() as i64;
        // The corners of a field are moved a little, but not where the two sizes meet.
        let corner = |i: i64, j: i64| {
            let is_edge = i.abs() >= count || j.abs() >= count || (i.abs() <= empty && j.abs() <= empty);
            let much = if is_edge { 0.0 } else { 0.5 * step };
            vec3(step * i as f64 + much * (chance(i, j, which + 1) - 0.5), step * j as f64 + much * (chance(i, j, which + 2) - 0.5), BELOW)
        };
        for i in -count..count {
            for j in -count..count {
                if i >= -empty && i < empty && j >= -empty && j < empty {
                    continue;
                }
                let is_wood = if hole > 0.0 { chance(i, j, which) > 0.72 } else { is_wood(i, j) };
                let kind = (chance(i, j, which + 3) * FIELDS.len() as f64) as usize;
                let finish = if is_wood { WOOD } else { FIELDS[kind.min(FIELDS.len() - 1)] };
                let corners = [corner(i, j), corner(i + 1, j), corner(i + 1, j + 1), corner(i, j + 1)];
                let [a, b, c, d] = corners.map(|corner| to.vertex(corner, UP, finish));
                to.joined(a, b, c, d);
            }
        }
    }
    to.finish()
}

/// Trees and houses.
pub fn stands() -> Shape {
    let mut to = Builder::new();
    let count = (NEAR / SMALL) as i64;
    for i in -count..count {
        for j in -count..count {
            let (x, y) = (SMALL * i as f64, SMALL * j as f64);
            if !is_open(x + 0.5 * SMALL, y + 0.5 * SMALL) {
                continue;
            }
            let (is_wood, is_village) = (is_wood(i, j), is_village(i, j));
            let things = if is_wood { TREES } else if is_village { 26 } else if chance(i, j, 4) > 0.6 { 5 } else { 0 };
            for k in 0..things as u64 {
                let at = [x + SMALL * chance(i, j, 100 + 4 * k), y + SMALL * chance(i, j, 101 + 4 * k)];
                let (size, shade) = (chance(i, j, 102 + 4 * k), chance(i, j, 103 + 4 * k));
                if is_village { house(&mut to, at, size, shade) } else { tree(&mut to, at, size, shade) }
            }
        }
    }
    to.finish()
}

/// Where lamps are at night, each with a number from 0 to 1: beside the houses of the villages, and in towns further away.
pub(super) fn lit() -> Vec<(math::Vec3, f64)> {
    let mut lit = Vec::new();
    let count = (NEAR / SMALL) as i64;
    for i in -count..count {
        for j in -count..count {
            let (x, y) = (SMALL * i as f64, SMALL * j as f64);
            if !is_village(i, j) || !is_open(x + 0.5 * SMALL, y + 0.5 * SMALL) {
                continue;
            }
            for k in 0..26 {
                let at = |which: u64, low: f64| low + SMALL * chance(i, j, which + 4 * k);
                lit.push((vec3(at(100, x), at(101, y), 5.0), chance(i, j, 300 + k)));
            }
        }
    }
    let far = (WIDE / LARGE) as i64;
    for i in -far..far {
        for j in -far..far {
            let (x, y) = (LARGE * i as f64, LARGE * j as f64);
            let away = x.hypot(y);
            if away < NEAR || away > 30_000.0 || chance(i, j, 400) < 0.93 {
                continue;
            }
            for k in 0..45 {
                // Denser in the middle.
                let side = |which: u64| 0.5 * (chance(i, j, which + 3 * k) + chance(i, j, which + 1_000 + 3 * k));
                lit.push((vec3(x + LARGE * side(500), y + LARGE * side(501), 6.0), 0.6 + 0.4 * chance(i, j, 502 + 3 * k)));
            }
        }
    }
    lit
}

fn tree(to: &mut Builder, [x, y]: [f64; 2], size: f64, shade: f64) {
    let (high, wide) = (11.0 + 13.0 * size, 3.5 + 3.5 * shade);
    let dark = 0.75 + 0.5 * size;
    let leaves = Finish::new(Material::Leaves, [0.040 * dark, (0.075 + 0.03 * shade) * dark, 0.024 * dark]);
    to.offset = vec3(x, y, BELOW);
    // Some are round and some pointed.
    if shade > 0.45 {
        to.crown(&[(0.35 * wide, 0.0), (0.9 * wide, 0.22 * high), (wide, 0.45 * high), (0.8 * wide, 0.74 * high), (0.42 * wide, 0.94 * high), (0.02, high)], 8, leaves);
    } else {
        to.crown(&[(0.75 * wide, 0.0), (0.95 * wide, 0.10 * high), (0.5 * wide, 0.62 * high), (0.02, 1.2 * high)], 7, leaves);
    }
    to.offset = math::ZERO;
}

fn house(to: &mut Builder, [x, y]: [f64; 2], size: f64, shade: f64) {
    let (long, wide, high) = (5.0 + 5.0 * size, 4.0 + 2.0 * shade, 4.5 + 3.0 * size);
    let wall = Finish::new(Material::Plain, [0.62, 0.58, 0.50]).times(0.8 + 0.3 * shade);
    let roof = Finish::new(Material::Plain, [0.27, 0.085, 0.05]).times(0.7 + 0.6 * size);
    to.offset = vec3(x, y, BELOW);
    to.turn = math::Quat::about(UP, TAU * shade);
    to.block(vec3(-long, -wide, 0.0), vec3(long, wide, high), wall);
    let (eaves, ridge) = (high - 0.2, high + 0.8 * wide);
    let inside = vec3(0.0, 0.0, high);
    let end = |x: f64| vec![vec3(x, -wide - 0.5, eaves), vec3(x, 0.0, ridge), vec3(x, wide + 0.5, eaves)];
    to.surface(&[end(-long - 0.4), end(long + 0.4)], super::mesh::Side::AwayFrom(inside), roof);
    to.turn = math::IDENTITY;
    to.offset = math::ZERO;
}

/// The high ground, in m from the runway's threshold in the world's axes.
pub fn hills(airport: &Airport) -> Shape {
    const RINGS: usize = 14;
    const SIDES: usize = 72;
    let mut to = Builder::new();
    let ground = airport.runway.threshold;
    for (number, hill) in airport.high_ground.iter().enumerate() {
        let count = hill.corners.len().max(1) as f64;
        let middle = hill.corners.iter().fold([0.0, 0.0], |sum, corner| [sum[0] + corner[0] / count, sum[1] + corner[1] / count]);
        let peak = ((hill.lowest as f64 - CLEARANCE) * pilot::FOOT - ground.z).max(0.0);
        let mut rows = Vec::with_capacity(RINGS + 1);
        for ring in 0..RINGS + 1 {
            let share = ring as f64 / RINGS as f64;
            let mut row = Vec::with_capacity(SIDES + 1);
            for side in 0..SIDES + 1 {
                let side = side % SIDES;
                let angle = side as f64 / SIDES as f64 * TAU;
                let reach = share * edge(&hill.corners, middle, angle);
                // Ridges and valleys, less of them at the top and at the foot.
                let rough = chance(side as i64, ring as i64, 40 + number as u64) - 0.5 + 0.8 * (5.0 * angle + number as f64).sin();
                let height = (1.0 - share * share) * (1.0 + 0.30 * rough * share) * if ring == 0 { 1.0 } else { 0.94 };
                let (x, y) = (middle[0] + reach * angle.cos() - ground.x, middle[1] + reach * angle.sin() - ground.y);
                row.push(vec3(x, y, 2.0 * BELOW + peak * clamp(height, 0.0, 1.0)));
            }
            rows.push(row);
        }
        let below = vec3(middle[0] - ground.x, middle[1] - ground.y, -20_000.0);
        // Rock at the top, and woods below.
        let half = RINGS / 3;
        to.surface(&rows[..half + 1], super::mesh::Side::AwayFrom(below), ROCK);
        to.surface(&rows[half..], super::mesh::Side::AwayFrom(below), WOOD.times(1.4));
    }
    to.finish()
}

/// How far the edge of an area is from a place within it, in a direction.
fn edge(corners: &[[f64; 2]], from: [f64; 2], angle: f64) -> f64 {
    let (x, y) = (angle.cos(), angle.sin());
    let mut furthest: f64 = 0.0;
    let mut before = corners.last().copied().unwrap_or(from);
    for &corner in corners {
        let (a, b) = ([before[0] - from[0], before[1] - from[1]], [corner[0] - before[0], corner[1] - before[1]]);
        let across = x * b[1] - y * b[0];
        if across.abs() > 1e-9 {
            let (along, share) = ((a[0] * b[1] - a[1] * b[0]) / across, (a[0] * y - a[1] * x) / across);
            if (0.0..=1.0).contains(&share) {
                furthest = furthest.max(along);
            }
        }
        before = corner;
    }
    furthest
}
