//! The airport's ground and its buildings, in the airport's axes as `plan` has them.

use super::mesh::Builder;
use super::plan::{self, APRON, EXITS, HALF_LANE, HALF_RUNWAY, HOLDING, LANE, STANDS};
use math::vec3;
use tb_types::{Finish, Material, Shape};

const GRASS: Finish = Finish::new(Material::Grass, [0.085, 0.150, 0.045]);
const MOWN: Finish = Finish::new(Material::Grass, [0.105, 0.180, 0.055]);
const ASPHALT: Finish = Finish::new(Material::Asphalt, [0.085, 0.086, 0.090]);
const OLD: Finish = Finish::new(Material::Asphalt, [0.120, 0.120, 0.120]);
const SLABS: Finish = Finish::new(Material::Concrete, [0.36, 0.355, 0.34]);
const WHITE: Finish = Finish::new(Material::Line, [0.78, 0.78, 0.76]);
const YELLOW: Finish = Finish::new(Material::Line, [0.80, 0.52, 0.04]);
/// Red lines on the apron.
const EDGE: Finish = Finish::new(Material::Line, [0.62, 0.06, 0.04]);
const WALL: Finish = Finish::new(Material::Concrete, [0.62, 0.61, 0.58]);
const PANES: Finish = Finish::new(Material::Glass, [0.035, 0.06, 0.075]);
const ROOF: Finish = Finish::new(Material::Steel, [0.46, 0.48, 0.50]);
const SHEET: Finish = Finish::new(Material::Steel, [0.30, 0.38, 0.46]);
const GATE: Finish = Finish::new(Material::Steel, [0.60, 0.62, 0.63]);
const DOME: Finish = Finish::new(Material::Plastic, [0.80, 0.81, 0.82]);
const RED: Finish = Finish::new(Material::Plain, [0.55, 0.05, 0.03]);

/// The grass within the fence.
pub const GROUND: [[f64; 2]; 2] = [[-900.0, -900.0], [3_900.0, 700.0]];

/// Heights of what lies on each other, in m. From so far away, less would flicker.
const ON_GRASS: f64 = 0.05;
const ON_THAT: f64 = 0.09;
const PAINTED: f64 = 0.13;

pub fn ground(length: f64) -> Shape {
    let mut to = Builder::new();
    let [[x0, y0], [x1, y1]] = GROUND;
    // In pieces, since the grain of a surface goes by how far off its corners are.
    let pieces = 12;
    let step = (x1 - x0) / pieces as f64;
    for i in 0..pieces {
        let x = [x0 + step * i as f64, x0 + step * (i + 1) as f64];
        to.floor(x, [y0, -150.0], 0.0, GRASS);
        to.floor(x, [-150.0, 150.0], 0.0, MOWN);
        to.floor(x, [150.0, y1], 0.0, GRASS);
    }
    for x in [0.0, length] {
        to.floor([x - 14.0, x + 14.0], [LANE, -HALF_RUNWAY], ON_GRASS, OLD);
    }
    for x in EXITS {
        to.floor([x - 13.0, x + 13.0], [LANE, -HALF_RUNWAY], ON_GRASS, OLD);
    }
    to.floor([-14.0, length + 14.0], [LANE - HALF_LANE, LANE + HALF_LANE], ON_GRASS, OLD);
    let [[a0, b0], [a1, b1]] = APRON;
    to.floor([a0, a1], [b1, LANE - HALF_LANE], ON_GRASS, OLD);
    to.floor([a0, a1], [b0, b1], ON_GRASS, SLABS);
    // Of the hangars.
    to.floor([2_100.0, 2_560.0], [-400.0, LANE - HALF_LANE], ON_GRASS, SLABS);
    runway(&mut to, length);
    lines(&mut to, length);
    to.finish()
}

fn runway(to: &mut Builder, length: f64) {
    // Where wheels touch down there is rubber, from either end.
    let rubber = |x: f64| {
        let near = |from: f64| (1.0 - ((from - 420.0) / 330.0).abs()).max(0.0);
        (0.85 * near(x)).max(0.45 * near(length - x))
    };
    let pieces = 60;
    let step = length / pieces as f64;
    for i in 0..pieces {
        let x = [step * i as f64, step * (i + 1) as f64];
        let share = rubber(0.5 * (x[0] + x[1]));
        to.floor(x, [-HALF_RUNWAY, -9.0], ON_THAT, ASPHALT);
        to.floor_under(x, [-9.0, 9.0], ON_THAT, ASPHALT, Material::Rubber, share);
        to.floor(x, [9.0, HALF_RUNWAY], ON_THAT, ASPHALT);
    }
    let mut paint = |x: [f64; 2], y: [f64; 2]| to.floor(x, y, PAINTED, WHITE);
    for y in [-HALF_RUNWAY + 0.5, HALF_RUNWAY - 1.4] {
        paint([0.0, length], [y, y + 0.9]);
    }
    let mut x = 100.0;
    while x < length - 100.0 {
        paint([x, x + 30.0], [-0.45, 0.45]);
        x += 50.0;
    }
    for end in [0.0, length] {
        // Inwards from this end.
        let inward = |from: f64, to: f64| if end == 0.0 { [from, to] } else { [length - to, length - from] };
        for side in [1.0, -1.0] {
            let mut beside = |from: f64, to: f64, inner: f64, outer: f64| {
                paint(inward(from, to), if side > 0.0 { [inner, outer] } else { [-outer, -inner] });
            };
            for i in 0..6 {
                beside(6.0, 36.0, 1.8 + 3.2 * i as f64, 3.6 + 3.2 * i as f64);
            }
            beside(400.0, 460.0, 9.0, 18.0);
            for from in [150.0, 300.0, 600.0, 750.0] {
                beside(from, from + 22.5, 9.0, 12.0);
                if from < 700.0 {
                    beside(from, from + 22.5, 13.5, 16.5);
                }
            }
        }
    }
    number(to, 50.0, 1.0, [2, 4]);
    number(to, length - 50.0, -1.0, [0, 6]);
}

/// The seven bars of a digit: top, middle, bottom, upper left, upper right, lower left, lower right. Each has its lower and upper
/// end, of 9, and its left and right one, of 3.
const BARS: [[f64; 4]; 7] =
    [[8.2, 9.0, 0.0, 3.0], [4.1, 4.9, 0.0, 3.0], [0.0, 0.8, 0.0, 3.0], [4.5, 9.0, 0.0, 0.8], [4.5, 9.0, 2.2, 3.0], [0.0, 4.5, 0.0, 0.8], [0.0, 4.5, 2.2, 3.0]];
const DIGITS: [u8; 10] = [0b1111101, 0b1010000, 0b0110111, 0b1010111, 0b1011010, 0b1001111, 0b1101111, 0b1010001, 0b1111111, 0b1011111];

pub(super) fn bars(digit: usize) -> Vec<[f64; 4]> {
    BARS.into_iter().enumerate().filter(|(i, _)| DIGITS[digit % 10] >> *i & 1 == 1).map(|(_, bar)| bar).collect()
}

/// Two digits as whoever lands sees them, 9 m high. `way` is 1 if they fly along x.
fn number(to: &mut Builder, x: f64, way: f64, digits: [usize; 2]) {
    for (i, digit) in digits.into_iter().enumerate() {
        let left = if i == 0 { 4.0 } else { -1.0 };
        for [from, up_to, start, end] in bars(digit) {
            let (one, two) = (x + way * 1.6 * from, x + way * 1.6 * up_to);
            let (three, four) = (way * (left - start), way * (left - end));
            to.floor([one.min(two), one.max(two)], [three.min(four), three.max(four)], PAINTED, WHITE);
        }
    }
}

/// The yellow ones.
fn lines(to: &mut Builder, length: f64) {
    let mut paint = |x: [f64; 2], y: [f64; 2]| to.floor(x, y, PAINTED, YELLOW);
    paint([0.0, length], [LANE - 0.25, LANE + 0.25]);
    for x in EXITS.into_iter().chain([0.0]) {
        paint([x - 0.25, x + 0.25], [LANE, -HALF_RUNWAY]);
        // Nobody goes on beyond these without being told to.
        for y in [HOLDING + 30.0, HOLDING + 31.5] {
            paint([x - 13.0, x + 13.0], [y, y + 0.6]);
        }
    }
    for i in 0..STANDS {
        let x = plan::stand(i);
        paint([x - 0.25, x + 0.25], [plan::STAND - 38.0, LANE]);
        paint([x - 4.0, x + 4.0], [plan::STAND - 38.3, plan::STAND - 37.7]);
    }
    // Around the vehicles between the stands, where no aircraft goes.
    for i in 0..STANDS - 1 {
        let (x, [from, end]) = (super::apron::between(i), super::apron::STRIP);
        let half = super::apron::HALF_STRIP;
        for side in [x - half, x + half] {
            to.floor([side - 0.12, side + 0.12], [from, end], PAINTED, EDGE);
        }
        for y in [from, end] {
            to.floor([x - half, x + half], [y - 0.12, y + 0.12], PAINTED, EDGE);
        }
    }
}

pub fn buildings() -> Shape {
    let mut to = Builder::new();
    terminal(&mut to);
    super::apron::furnish(&mut to);
    for i in 0..3 {
        hangar(&mut to, 2_170.0 + 155.0 * i as f64);
    }
    // Freight.
    for i in 0..4 {
        let x = 420.0 + 62.0 * i as f64;
        to.block(vec3(x, -470.0, 0.0), vec3(x + 58.0, -400.0, 13.0), if i % 2 == 0 { SHEET } else { ROOF });
        for j in 0..5 {
            to.block(vec3(x + 4.0 + 10.5 * j as f64, -400.0, 0.0), vec3(x + 11.0 + 10.5 * j as f64, -399.7, 5.0), WALL);
        }
    }
    // Tanks, the radar, and the fire station beside the runway.
    for i in 0..5 {
        to.offset = vec3(260.0 + 34.0 * i as f64, -560.0, 0.0);
        to.round(&[(13.0, 0.0), (13.0, 12.0), (0.0, 14.0)], 28, DOME);
    }
    to.offset = vec3(-420.0, -480.0, 0.0);
    to.round(&[(3.0, 0.0), (3.0, 22.0), (6.0, 23.0), (6.0, 24.0)], 16, WALL);
    let ball: Vec<(f64, f64)> = (0..13).map(|i| 0.35 + i as f64 / 12.0 * 2.79).map(|angle| (7.0 * angle.sin(), 30.5 - 7.0 * angle.cos())).collect();
    to.round(&ball, 24, DOME);
    to.offset = math::ZERO;
    to.block(vec3(1_440.0, 170.0, 0.0), vec3(1_500.0, 196.0, 8.0), RED);
    to.block(vec3(1_484.0, 172.0, 8.0), vec3(1_490.0, 178.0, 19.0), WALL);
    // The localiser's aerials beyond the end, and those of the glide path.
    for i in 0..15 {
        let y = 2.4 * (i as f64 - 7.0);
        to.block(vec3(3_290.0, y - 0.15, 0.0), vec3(3_291.5, y + 0.15, 3.0), RED);
    }
    to.block(vec3(300.0, 120.0, 0.0), vec3(300.6, 120.6, 15.0), RED);
    to.finish()
}

fn terminal(to: &mut Builder) {
    let (from, end, front, back) = (800.0, 2_040.0, -428.0, -474.0);
    to.block(vec3(from, back, 0.0), vec3(end, front, 4.2), WALL);
    to.block(vec3(from + 1.0, back + 1.0, 4.2), vec3(end - 1.0, front - 1.0, 12.5), PANES);
    to.block(vec3(from - 3.0, back - 3.0, 12.5), vec3(end + 3.0, front + 4.0, 13.6), ROOF);
    let mut x = from + 6.0;
    while x < end {
        to.block(vec3(x - 0.25, front - 1.0, 4.2), vec3(x + 0.25, front - 0.7, 12.5), GATE);
        x += 12.0;
    }
    // What stands on roofs.
    for i in 0..26 {
        let (x, y) = (from + 30.0 + 47.0 * i as f64, back + 9.0 + 13.0 * (i % 3) as f64);
        to.block(vec3(x, y, 13.6), vec3(x + 7.0, y + 4.0, 15.6), if i % 4 == 0 { WALL } else { ROOF });
    }
    // A long hall in the middle, higher than the rest.
    to.block(vec3(1_250.0, back - 38.0, 0.0), vec3(1_560.0, back, 15.0), PANES);
    to.block(vec3(1_244.0, back - 42.0, 15.0), vec3(1_566.0, back + 6.0, 16.4), ROOF);
    // Bands along the glass, and doors to the apron below it.
    for z in [6.9, 9.7] {
        to.block(vec3(from + 1.0, front - 1.0, z - 0.12), vec3(end - 1.0, front - 0.8, z + 0.12), GATE);
    }
    let mut x = from + 14.0;
    while x < end - 10.0 {
        to.block(vec3(x, front, 0.0), vec3(x + 5.0, front + 0.08, 3.4), SHEET);
        to.block(vec3(x + 8.0, front, 0.0), vec3(x + 9.2, front + 0.08, 2.2), GATE);
        x += 23.75;
    }
}

/// With a round roof along y.
fn hangar(to: &mut Builder, middle: f64) {
    let (half, front, back) = (64.0, -400.0, -490.0);
    to.block(vec3(middle - half, back, 0.0), vec3(middle + half, front, 14.0), SHEET);
    for i in 0..8 {
        let x = middle - half + 5.0 + 15.0 * i as f64;
        to.block(vec3(x, front, 0.0), vec3(x + 14.0, front + 0.5, 13.0), GATE);
    }
    let arch = |y: f64| -> Vec<math::Vec3> {
        (0..13).map(|i| i as f64 / 6.0 - 1.0).map(|share| vec3(middle + 1.02 * half * share, y, 14.0 + 11.0 * (1.0 - share * share))).collect()
    };
    let below = vec3(middle, 0.5 * (front + back), 5.0);
    to.surface(&[arch(back - 1.0), arch(front + 2.0)], super::mesh::Side::AwayFrom(below), ROOF);
    // The gable, in upright strips.
    for y in [front, back] {
        let top = arch(y);
        let foot: Vec<math::Vec3> = top.iter().map(|point| vec3(point.x, y, 14.0)).collect();
        to.surface(&[foot, top], super::mesh::Side::AwayFrom(below), WALL);
    }
}
