//! Lamps, which are points from the tower: those of the runway, the taxiways, the apron, the land around, and aircraft. And
//! what else shines at night: windows, and the light on the ground.

use super::apron::{self, FACE};
use super::mesh::Builder;
use super::plan::{self, EXITS, HALF_LANE, HALF_RUNWAY, HOLDING, LANE, STANDS};
use super::land;
use math::{vec3, Vec3, FORWARD, UP};
use shift::Airport;
use tb_types::{Finish, Material, Shape};

const WHITE: [f64; 3] = [1.0, 0.93, 0.80];
const COLD: [f64; 3] = [0.92, 0.96, 1.0];
const WARM: [f64; 3] = [1.0, 0.70, 0.36];
const GREEN: [f64; 3] = [0.12, 1.0, 0.38];
const RED: [f64; 3] = [1.0, 0.10, 0.05];
const BLUE: [f64; 3] = [0.14, 0.30, 1.0];
const YELLOW: [f64; 3] = [1.0, 0.72, 0.10];

/// So narrow is no lamp. It tells the shader that the ground below it mirrors.
const MIRRORED: f64 = 1.0 / 255.0;

/// One lamp for `Material::Beacon`.
#[derive(Clone, Copy)]
pub(super) struct Lamp {
    pub place: Vec3,
    pub colour: [f64; 3],
    /// How bright it is: 1 is just bright from so far that 1 m is a pixel.
    pub power: f64,
    /// Where it shines to, and how narrowly, 0 to 1. 0 is everywhere.
    pub to: Vec3,
    pub narrow: f64,
    /// It stands on the ground, and whether that is asphalt, on which it has an image while it is wet.
    pub is_low: bool,
    pub is_mirrored: bool,
}

pub(super) fn lamp(place: Vec3, colour: [f64; 3], power: f64) -> Lamp {
    Lamp { place, colour, power, to: UP, narrow: 0.0, is_low: false, is_mirrored: false }
}

impl Lamp {
    pub fn low(self) -> Lamp {
        Lamp { is_low: true, ..self }
    }

    pub fn on_asphalt(self) -> Lamp {
        Lamp { is_low: true, is_mirrored: true, ..self }
    }

    pub fn towards(self, to: Vec3, narrow: f64) -> Lamp {
        Lamp { to, narrow, ..self }
    }

    pub fn build(&self, to: &mut Builder) {
        let finish = Finish::new(Material::Beacon, self.colour.map(|part| part * self.power)).seeing(if self.is_low { 1.0 } else { 0.0 });
        let foot = if self.is_mirrored { -1.8 } else { -1.0 };
        let narrow = if self.is_mirrored { MIRRORED } else { self.narrow };
        let corners = [[-1.0, foot], [1.0, foot], [1.0, 1.0], [-1.0, 1.0]].map(|corner| {
            let index = to.vertex(self.place, self.to, finish);
            to.change_last(|vertex| vertex.under(Material::Rubber, narrow).placed(corner));
            index
        });
        to.joined(corners[0], corners[1], corners[2], corners[3]);
    }
}

fn built(lamps: &[Lamp]) -> Shape {
    let mut to = Builder::new();
    for lamp in lamps {
        lamp.build(&mut to);
    }
    to.finish()
}

/// How far apart things are along a way, so that whole steps fit.
fn steps(from: f64, end: f64, wanted: f64) -> impl Iterator<Item = f64> {
    let count = ((end - from).abs() / wanted).round().max(1.0) as usize;
    (0..count + 1).map(move |i| from + (end - from) * i as f64 / count as f64)
}

/// The bars of the approach lights before the threshold.
const APPROACH: f64 = 30.0;
const BARS: usize = 30;

pub fn airport(length: f64) -> Shape {
    let mut all: Vec<Lamp> = Vec::new();
    // Only the runway and the ways from it are of asphalt.
    let mut put = |x: f64, y: f64, colour: [f64; 3], power: f64| {
        let one = lamp(vec3(x, y, 0.35), colour, power);
        let is_mirrored = colour != BLUE && x > -10.0 && x < length + 10.0 && y < HALF_RUNWAY + 5.0;
        all.push(if is_mirrored { one.on_asphalt() } else { one.low() });
    };
    // The runway: its edges, its middle, and where one touches down.
    for x in steps(0.0, length, 60.0) {
        for side in [1.0, -1.0] {
            put(x, side * (HALF_RUNWAY + 1.5), if length - x < 600.0 { YELLOW } else { WHITE }, 5.0);
        }
    }
    for x in steps(15.0, length - 15.0, 30.0) {
        put(x, 0.0, if length - x < 300.0 { RED } else { WHITE }, 0.9);
    }
    for x in steps(60.0, 900.0, 60.0) {
        for y in [9.0, 10.5, 12.0] {
            for side in [1.0, -1.0] {
                put(x, side * y, WHITE, 0.6);
            }
        }
    }
    for y in steps(-HALF_RUNWAY, HALF_RUNWAY, 3.0) {
        put(-1.5, y, GREEN, 2.2);
        put(length + 1.5, y, RED, 1.8);
    }
    // Before it: bars in the middle, and one across after each 150 m.
    for i in 1..BARS + 1 {
        let x = -APPROACH * i as f64;
        for y in steps(-2.0, 2.0, 1.0) {
            put(x, y, WHITE, 1.6);
        }
        if i % 5 == 0 {
            let half = 7.0 + 0.5 * i as f64;
            for y in steps(4.0, half, 2.7) {
                put(x, y, WHITE, 1.6);
                put(x, -y, WHITE, 1.6);
            }
        }
        if i < 10 {
            for y in [9.0, 10.5, 12.0] {
                put(x, y, RED, 1.2);
                put(x, -y, RED, 1.2);
            }
        }
    }
    // Four beside it tell pilots whether they are too high. On the glide path, two are red.
    for i in 0..4 {
        put(330.0, 40.0 + 9.0 * i as f64, if i < 2 { RED } else { WHITE }, 4.0);
    }
    // Taxiways: blue at the edges, green in the middle, and a red bar where one has to stop.
    let entries = || EXITS.into_iter().chain([0.0]);
    let is_open = |x: f64| entries().any(|entry| (entry - x).abs() < 24.0);
    for x in steps(-14.0, length + 14.0, 40.0) {
        if !is_open(x) {
            put(x, LANE + HALF_LANE + 1.0, BLUE, 0.9);
        }
        if !(760.0..2_080.0).contains(&x) && !(2_090.0..2_570.0).contains(&x) {
            put(x, LANE - HALF_LANE - 1.0, BLUE, 0.9);
        }
    }
    for x in steps(0.0, length, 22.0) {
        put(x, LANE, GREEN, 0.16);
    }
    for x in entries() {
        for y in steps(LANE + HALF_LANE + 12.0, -HALF_RUNWAY - 12.0, 30.0) {
            put(x - 14.0, y, BLUE, 0.9);
            put(x + 14.0, y, BLUE, 0.9);
        }
        for y in steps(LANE + 15.0, -HALF_RUNWAY - 4.0, 15.0) {
            put(x, y, GREEN, 0.16);
        }
        for across in steps(-12.0, 12.0, 3.0) {
            put(x + across, HOLDING + 29.0, RED, 0.7);
        }
    }
    for i in 0..STANDS {
        for y in steps(plan::STAND - 36.0, LANE - 14.0, 22.0) {
            put(plan::stand(i), y, GREEN, 0.09);
        }
    }
    // Above the ground: the masts of the apron, what is high, and the doors of halls.
    for x in masts() {
        for i in 0..4 {
            let place = vec3(x + 1.35 * (i as f64 - 1.5), FACE + 6.4, 22.8);
            all.push(lamp(place, COLD, 7.0).towards(vec3(0.0, 0.8, -0.6), 0.10));
        }
    }
    for (x, y, z) in [(-420.0, -480.0, 38.0), (300.3, 120.3, 15.6), (1_487.0, 175.0, 19.6), (2_170.0, -445.0, 26.0), (2_480.0, -445.0, 26.0), (1_405.0, -490.0, 17.4)] {
        all.push(lamp(vec3(x, y, z), RED, 2.0));
    }
    for i in 0..15 {
        all.push(lamp(vec3(3_290.0, 2.4 * (i as f64 - 7.0), 3.3), RED, 0.15));
    }
    for (x, y, z) in halls() {
        all.push(lamp(vec3(x, y + 0.8, z), WARM, 2.2).towards(vec3(0.0, 0.8, -0.6), 0.08));
    }
    built(&all)
}

/// Where they stand along the apron.
fn masts() -> impl Iterator<Item = f64> {
    (0..STANDS - 1).filter(|stand| stand % 2 == 0).map(apron::between)
}

/// The lamps over the doors of the hangars, the freight and the fire station.
fn halls() -> impl Iterator<Item = (f64, f64, f64)> {
    let hangars = (0..6).map(|i| (2_138.0 + 77.0 * i as f64, -399.4, 13.6));
    let freight = (0..8).map(|i| (434.0 + 31.0 * i as f64, -399.6, 9.0));
    hangars.chain(freight).chain([(1_455.0, 196.4, 7.0), (1_485.0, 196.4, 7.0)])
}

/// The flash that runs along the approach lights to the threshold, for one bar at the origin.
pub fn flash() -> Shape {
    built(&[lamp(vec3(0.0, 0.0, 0.6), COLD, 60.0).low()])
}

/// Where the flash is now, along the runway: twice a second it runs through all the bars. `None` between two runs.
pub fn flash_at(seconds: f64) -> Option<f64> {
    let bar = (seconds.rem_euclid(0.5) / 0.4 * BARS as f64) as usize;
    if bar < BARS { Some(-APPROACH * (BARS - bar) as f64) } else { None }
}

/// The lamps of villages and streets, in the airport's axes.
pub fn land() -> Shape {
    let lamps: Vec<Lamp> = land::lit().into_iter().map(|(place, shade)| lamp(place, if shade > 0.8 { COLD } else { WARM }, 1.0 + 5.0 * shade * shade)).collect();
    built(&lamps)
}

/// Windows with somebody behind them, a little before those that mirror the sky by day. Only for the night.
pub fn windows() -> Shape {
    let mut to = Builder::new();
    let mut pane = |from: Vec3, end: Vec3, bright: f64, warm: f64| {
        let finish = Finish::new(Material::Lantern, [0.85, 0.85, 0.85]);
        let first = [vec3(from.x, from.y, from.z), vec3(end.x, end.y, from.z), end, vec3(from.x, from.y, end.z)];
        let normal = (first[1] - first[0]).cross(first[3] - first[0]).normalized_or(UP);
        let corners = first.map(|corner| {
            let index = to.vertex(corner, normal, finish);
            to.change_last(|vertex| vertex.placed([bright, warm]));
            index
        });
        to.joined(corners[0], corners[1], corners[2], corners[3]);
    };
    // The terminal, between its posts and bands. Its front looks along y.
    let (from, end, front) = (801.0, 2_039.0, FACE - 0.94);
    let mut x = from + 5.3;
    let mut number = 0;
    while x + 11.5 < end {
        for (low, high) in [(4.3, 6.75), (7.05, 9.55), (9.85, 12.4)] {
            let some = land::chance(number, (10.0 * low) as i64, 70);
            pane(vec3(x + 11.4, front, low), vec3(x, front, high), 0.10 + 0.34 * some * some + if low > 9.0 { 0.10 } else { 0.0 }, 0.35 + 0.4 * some);
        }
        x += 12.0;
        number += 1;
    }
    // The hall in the middle, above the rest of the roof.
    for i in 0..30 {
        let x = 1_251.0 + 10.3 * i as f64;
        pane(vec3(x + 9.8, -473.9, 13.7), vec3(x, -473.9, 14.9), 0.4, 0.5);
    }
    // The bridges, on both sides.
    for i in 0..STANDS {
        let x = plan::stand(i) + 10.6;
        for side in [1.0, -1.0] {
            for (from, end, half) in [(FACE + 8.0, 0.5 * (FACE + plan::STAND - 21.0) - 0.4, 1.5), (0.5 * (FACE + plan::STAND - 21.0) + 0.6, plan::STAND - 26.6, 1.8)] {
                let y = x + side * half;
                let (a, b) = if side > 0.0 { (from, end) } else { (end, from) };
                pane(vec3(y, a, 5.45), vec3(y, b, 6.45), 0.30, 0.45);
            }
        }
    }
    to.finish()
}

/// The light on the ground, as `Images::Pools` has it, with so many pixels along each side.
pub struct Pools {
    pub side: u32,
    pub bytes: Vec<u8>,
}

const SIDE: usize = 1_024;
pub const WIDE: f64 = 2_600.0;
/// The middle of it, in the airport's axes.
const MIDDLE: [f64; 2] = [1_450.0, -370.0];
/// Of a white surface below a mast, and of a lamp over a door, times the square of its height.
const BRIGHT: f64 = 1.05;

/// Its corner with the least x and y in the world's axes, from the threshold.
pub fn pools_corner(airport: &Airport) -> Vec3 {
    plan::turn_of(&airport.runway).rotate(vec3(MIDDLE[0], MIDDLE[1], 0.0)) - vec3(0.5 * WIDE, 0.5 * WIDE, 0.0)
}

pub fn pools(airport: &Airport) -> Pools {
    let turn = plan::turn_of(&airport.runway);
    let corner = pools_corner(airport);
    let pixel = WIDE / SIDE as f64;
    // Each with its height, how bright it is, and how far before it its brightest place is.
    let mut lamps: Vec<(f64, f64, f64, f64, f64)> = masts().map(|x| (x, FACE + 6.0, 34.0, 0.55, 24.0)).collect();
    lamps.extend(masts().map(|x| (x, FACE + 6.0, 44.0, 0.45, 78.0)));
    lamps.extend(halls().map(|(x, y, z)| (x, y, z.max(8.0), 0.55, 5.0)));
    lamps.extend((0..50).map(|i| (815.0 + 24.5 * i as f64, FACE, 7.0, 0.20, 3.0)));
    let mut light = vec![0.0f32; SIDE * SIDE];
    let reach = 7.0;
    for (x, y, height, power, ahead) in lamps {
        let middle = turn.rotate(vec3(x, y + ahead, 0.0)) - corner;
        let far = reach * height;
        let place = |at: f64| ((at / pixel).max(0.0) as usize).min(SIDE - 1);
        for row in place(middle.y - far)..place(middle.y + far) + 1 {
            for column in place(middle.x - far)..place(middle.x + far) + 1 {
                let (across, along) = ((column as f64 + 0.5) * pixel - middle.x, (row as f64 + 0.5) * pixel - middle.y);
                let level = across * across + along * along;
                let away = level / (height * height) + 1.0;
                let end = (1.0 - level / (far * far)).max(0.0);
                light[row * SIDE + column] += (BRIGHT * power / (away * away.sqrt()) * end) as f32;
            }
        }
    }
    // Its root has finer steps in the dark. Smaller sizes don't count, but have to be there.
    let mut bytes: Vec<u8> = light.iter().map(|part| (part.min(1.0).sqrt() * 255.0 + 0.5) as u8).collect();
    let mut smaller = SIDE / 2;
    while smaller > 0 {
        let blocks = smaller.div_ceil(4);
        bytes.resize(bytes.len() + 16 * blocks * blocks, 0);
        smaller /= 2;
    }
    Pools { side: SIDE as u32, bytes }
}

/// The lamps of an aircraft: those that always burn, the red ones, the flashes, and those for landing and taxiing.
pub struct OfAircraft {
    pub steady: Shape,
    pub red: Shape,
    pub flash: Shape,
    pub landing: Shape,
    pub taxi: Shape,
}

/// `tip` is that of the left wing, `top` and `belly` are on the hull, `tail` at its end, `root` where the left wing begins, and
/// `nose` at the front wheels.
pub fn of_aircraft(tip: Vec3, top: Vec3, belly: Vec3, tail: Vec3, root: Vec3, nose: Vec3) -> OfAircraft {
    let right = |place: Vec3| vec3(place.x, -place.y, place.z);
    let ahead = |down: f64| (FORWARD - UP * down).normalized_or(FORWARD);
    let out = |side: f64| vec3(0.75, side * 0.9, 0.0).normalized_or(UP);
    OfAircraft {
        steady: built(&[
            lamp(tip, RED, 1.3).towards(out(1.0), 0.16),
            lamp(right(tip), GREEN, 1.3).towards(out(-1.0), 0.16),
            lamp(tail, WHITE, 0.9).towards(-FORWARD, 0.16),
        ]),
        red: built(&[lamp(top, RED, 9.0), lamp(belly, RED, 9.0)]),
        flash: built(&[
            lamp(tip, COLD, 60.0).towards(out(1.0), 0.10),
            lamp(right(tip), COLD, 60.0).towards(out(-1.0), 0.10),
            lamp(tail, COLD, 50.0).towards(-FORWARD, 0.12),
        ]),
        landing: built(&[
            lamp(root, COLD, 900.0).towards(ahead(0.05), 0.75),
            lamp(right(root), COLD, 900.0).towards(ahead(0.05), 0.75),
            // What one sees of them from the side.
            lamp(root, COLD, 2.0).towards(FORWARD, 0.12),
            lamp(right(root), COLD, 2.0).towards(FORWARD, 0.12),
        ]),
        taxi: built(&[lamp(nose, COLD, 120.0).towards(ahead(0.05), 0.45), lamp(nose, COLD, 1.0).towards(FORWARD, 0.12)]),
    }
}

/// Whether the red lamps and the flashes of an aircraft burn now. Each has a time of its own.
pub fn is_red(seconds: f64, own: f64) -> bool {
    (seconds + own).rem_euclid(1.1) < 0.14
}

pub fn is_flash(seconds: f64, own: f64) -> bool {
    let part = (seconds + own).rem_euclid(1.3);
    part < 0.05 || (0.14..0.19).contains(&part)
}
