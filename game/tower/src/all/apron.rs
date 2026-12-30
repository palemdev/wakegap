//! What stands on the apron: the bridges to the aircraft, the vehicles between them, lamps and signs. In the airport's axes.

use super::form::{rod, wheel};
use super::mesh::Builder;
use super::plan::{self, STAND, STANDS};
use math::{vec3, Quat, Vec3, UP, ZERO};
use std::f64::consts::FRAC_PI_2;
use tb_types::{Finish, Material};

const WHITE: Finish = Finish::new(Material::Paint, [0.72, 0.73, 0.74]);
const YELLOW: Finish = Finish::new(Material::Paint, [0.75, 0.46, 0.03]);
const BLUE: Finish = Finish::new(Material::Paint, [0.05, 0.13, 0.32]);
const GREY: Finish = Finish::new(Material::Steel, [0.42, 0.44, 0.46]);
const LIGHT: Finish = Finish::new(Material::Steel, [0.64, 0.66, 0.67]);
const BRIDGE: Finish = Finish::new(Material::Steel, [0.30, 0.38, 0.46]);
const DARK: Finish = Finish::new(Material::Plastic, [0.045, 0.045, 0.05]);
const TYRE: Finish = Finish::new(Material::Rubber, [0.03, 0.03, 0.03]);
const PANE: Finish = Finish::new(Material::Glass, [0.03, 0.045, 0.055]);
const LAMP: Finish = Finish::new(Material::Lantern, [0.70, 0.70, 0.66]);
const ORANGE: Finish = Finish::new(Material::Plain, [0.80, 0.20, 0.02]);
const BAGS: [Finish; 3] =
    [Finish::new(Material::Plain, [0.10, 0.11, 0.14]), Finish::new(Material::Plain, [0.33, 0.07, 0.06]), Finish::new(Material::Plain, [0.12, 0.20, 0.30])];

/// The middle between two stands, and half the width of the strip there that no aircraft's wing reaches.
pub(super) fn between(stand: usize) -> f64 {
    plan::stand(stand) + 47.5
}
pub(super) const HALF_STRIP: f64 = 4.6;
/// Where these strips begin and end.
pub(super) const STRIP: [f64; 2] = [-420.0, -346.0];
/// The terminal's face.
pub(super) const FACE: f64 = -428.0;

pub(super) fn furnish(to: &mut Builder) {
    for stand in 0..STANDS {
        bridge(to, plan::stand(stand) + 10.6);
        sign(to, plan::stand(stand), stand + 1);
        if stand + 1 == STANDS {
            continue;
        }
        let x = between(stand);
        if stand % 2 == 0 {
            mast(to, x);
        }
        let mut at = |x: f64, y: f64, turn: f64, thing: fn(&mut Builder)| {
            to.offset = vec3(x, y, 0.0);
            to.turn = Quat::about(UP, turn);
            thing(to);
            to.turn = math::IDENTITY;
            to.offset = ZERO;
        };
        // Along the strip, as different from each other as they can be.
        match stand % 4 {
            0 => {
                at(x - 2.2, -366.0, -FRAC_PI_2, train);
                at(x + 2.2, -396.0, FRAC_PI_2, belt);
                at(x + 2.0, -412.0, FRAC_PI_2, generator);
            }
            1 => {
                at(x + 1.5, -374.0, FRAC_PI_2, tanker);
                at(x - 2.4, -402.0, FRAC_PI_2, van);
            }
            2 => {
                at(x, -368.0, FRAC_PI_2, tug);
                at(x + 2.2, -400.0, -FRAC_PI_2, train);
                at(x - 2.4, -408.0, FRAC_PI_2, belt);
            }
            _ => {
                at(x - 1.6, -378.0, FRAC_PI_2, caterer);
                at(x + 2.2, -404.0, FRAC_PI_2, stairs);
                at(x + 2.2, -362.0, FRAC_PI_2, van);
            }
        }
        for i in 0..4 {
            cone(to, vec3(x - HALF_STRIP + 0.3, STRIP[1] - 5.0 * i as f64, 0.0));
        }
    }
}

/// From the terminal to where the left side of an aircraft's nose will be. `x` is its middle.
fn bridge(to: &mut Builder, x: f64) {
    let end = STAND - 26.0;
    // A round room on a pillar, from which two tunnels go out, one inside the other.
    to.block(vec3(x - 1.5, FACE - 1.0, 4.3), vec3(x + 1.5, FACE + 3.0, 7.2), LIGHT);
    to.offset = vec3(x, FACE + 5.0, 0.0);
    to.round(&[(0.8, 0.0), (0.8, 3.7), (2.5, 3.9), (2.5, 7.5), (0.0, 7.9)], 18, LIGHT);
    to.offset = ZERO;
    let middle = 0.5 * (FACE + 5.0 + end);
    to.block(vec3(x - 1.45, FACE + 6.0, 4.4), vec3(x + 1.45, middle + 1.0, 7.0), LIGHT);
    to.block(vec3(x - 1.75, middle, 4.2), vec3(x + 1.75, end, 7.3), LIGHT);
    for side in [1.0, -1.0] {
        // Glass along both, with ribs over it.
        for (from, end, half) in [(FACE + 8.0, middle - 0.3, 1.45), (middle + 0.6, end - 0.6, 1.75)] {
            let y = x + side * half;
            to.block(vec3(y - 0.03, from, 5.4), vec3(y + 0.03, end, 6.5), PANE);
            let count = ((end - from) / 1.9) as usize;
            for i in 0..count + 1 {
                let place = from + (end - from) * i as f64 / count.max(1) as f64;
                to.block(vec3(y - 0.07, place - 0.07, 4.4), vec3(y + 0.07, place + 0.07, 7.1), GREY);
            }
        }
        // It stands on two legs with wheels below, on which it drives.
        rod(to, vec3(x + side * 1.95, end - 5.0, 0.9), vec3(x + side * 1.95, end - 5.0, 7.0), 0.17, BRIDGE);
        for along in [-0.6, 0.6] {
            to.turn = Quat::about(UP, FRAC_PI_2);
            wheel(to, vec3(end - 5.0 + along, -(x + side * 1.2), 0.5), 0.5, 0.4, TYRE, GREY);
            to.turn = math::IDENTITY;
        }
    }
    to.block(vec3(x - 2.15, end - 5.25, 3.7), vec3(x + 2.15, end - 4.75, 4.2), BRIDGE);
    to.block(vec3(x - 2.0, end - 5.3, 0.75), vec3(x + 2.0, end - 4.7, 1.15), BRIDGE);
    // The cab, which looks to the aircraft, with its folding hood.
    to.block(vec3(x - 2.2, end - 0.2, 4.0), vec3(x + 2.0, end + 4.2, 7.6), BRIDGE);
    to.block(vec3(x - 2.0, end + 4.2, 5.3), vec3(x + 1.8, end + 4.25, 6.8), PANE);
    for i in 0..4 {
        let out = x - 2.2 - 0.28 * i as f64;
        let grow = if i % 2 == 0 { 0.0 } else { 0.10 };
        to.block(vec3(out - 0.28, end + 0.3 - grow, 4.1 - grow), vec3(out, end + 3.9 + grow, 7.4 + grow), DARK);
    }
    // Steps down from it for the crew.
    for i in 0..12 {
        let share = i as f64 / 12.0;
        to.block(vec3(x + 2.1, end - 0.4 - 4.2 * share, 3.9 - 3.9 * share), vec3(x + 3.1, end - 0.05 - 4.2 * share, 4.0 - 3.9 * share), GREY);
    }
    for z in [0.05, 1.0] {
        rod(to, vec3(x + 3.1, end - 0.1, 3.95 + z), vec3(x + 3.1, end - 4.4, z), 0.04, YELLOW);
    }
}

/// Lamps on a high mast beside the terminal.
fn mast(to: &mut Builder, x: f64) {
    let y = FACE + 6.0;
    to.offset = vec3(x, y, 0.0);
    to.round(&[(0.55, 0.0), (0.55, 0.8), (0.30, 1.0), (0.17, 24.0), (0.0, 24.2)], 12, LIGHT);
    to.offset = ZERO;
    to.block(vec3(x - 2.4, y - 0.15, 23.3), vec3(x + 2.4, y + 0.15, 23.6), GREY);
    for i in 0..4 {
        let x = x + 1.35 * (i as f64 - 1.5);
        to.block(vec3(x - 0.45, y + 0.1, 22.9), vec3(x + 0.45, y + 0.75, 23.25), GREY);
        to.block(vec3(x - 0.38, y + 0.15, 22.86), vec3(x + 0.38, y + 0.70, 22.9), LAMP);
    }
}

/// The stand's number, for whoever comes in.
fn sign(to: &mut Builder, x: f64, number: usize) {
    let y = FACE + 4.2;
    to.block(vec3(x - 2.3, y, 8.6), vec3(x + 2.3, y + 0.25, 12.4), DARK);
    let digits = if number >= 10 { vec![number / 10 % 10, number % 10] } else { vec![number] };
    let count = digits.len();
    for (i, digit) in digits.into_iter().enumerate() {
        // Whoever looks at it from the apron has x at the left.
        let left = x + 1.05 * count as f64 - 2.1 * i as f64 - 0.25;
        for [low, high, start, end] in super::field::bars(digit) {
            let scale = 2.8 / 9.0;
            to.block(vec3(left - end * 1.7 * scale, y + 0.25, 9.1 + low * scale), vec3(left - start * 1.7 * scale, y + 0.29, 9.1 + high * scale), YELLOW);
        }
    }
    for side in [1.0, -1.0] {
        rod(to, vec3(x + side * 1.8, y + 0.1, 12.3), vec3(x + side * 1.8, y - 1.0, 13.0), 0.06, GREY);
    }
}

fn cone(to: &mut Builder, place: Vec3) {
    to.offset = place;
    to.block(vec3(-0.2, -0.2, 0.0), vec3(0.2, 0.2, 0.05), ORANGE);
    to.round(&[(0.15, 0.05), (0.03, 0.75), (0.0, 0.75)], 8, ORANGE);
    to.offset = ZERO;
}

// The vehicles look along x, with their middle at the origin.

fn wheels(to: &mut Builder, along: &[f64], half: f64, radius: f64) {
    for &x in along {
        for side in [1.0, -1.0] {
            wheel(to, vec3(x, side * (half - 0.12), radius), radius, 0.26, TYRE, GREY);
        }
    }
}

/// A driver's cab with glass around, from its back to its front.
fn cab(to: &mut Builder, x: [f64; 2], half: f64, foot: f64, high: f64, paint: Finish) {
    let sill = foot + 0.52 * (high - foot);
    to.block(vec3(x[0], -half, foot), vec3(x[1], half, sill), paint);
    to.block(vec3(x[0] + 0.05, -half + 0.05, sill), vec3(x[1] - 0.12, half - 0.05, high - 0.10), PANE);
    to.block(vec3(x[0], -half, high - 0.12), vec3(x[1] - 0.10, half, high), paint);
    for side in [1.0, -1.0] {
        for x in [x[0] + 0.06, x[1] - 0.14] {
            to.block(vec3(x - 0.06, side * half - 0.05, sill), vec3(x + 0.06, side * half + 0.05 - 0.05 * side.max(0.0), high - 0.1), paint);
        }
        to.block(vec3(x[1], side * (half - 0.35) - 0.13, foot + 0.22), vec3(x[1] + 0.03, side * (half - 0.35) + 0.13, foot + 0.40), LAMP);
    }
    to.block(vec3(x[0] + 0.2, -0.12, high), vec3(x[0] + 0.4, 0.12, high + 0.16), ORANGE);
}

/// It pushes aircraft back: low, wide and heavy.
fn tug(to: &mut Builder) {
    wheels(to, &[-2.2, 2.2], 1.65, 0.62);
    to.block(vec3(-3.9, -1.45, 0.45), vec3(3.9, 1.45, 1.35), YELLOW);
    to.block(vec3(-3.92, -1.5, 0.45), vec3(-3.7, 1.5, 0.75), DARK);
    to.block(vec3(3.7, -1.5, 0.45), vec3(3.92, 1.5, 0.75), DARK);
    cab(to, [1.2, 3.3], 1.05, 1.35, 2.45, YELLOW);
    to.block(vec3(-3.0, -0.9, 1.35), vec3(0.2, 0.9, 1.55), GREY);
    // The bar to the aircraft's nose.
    rod(to, vec3(-3.9, 0.0, 0.55), vec3(-8.2, 0.0, 0.45), 0.09, ORANGE);
}

/// A small tractor with three carts full of bags.
fn train(to: &mut Builder) {
    wheels(to, &[3.4, 4.9], 0.72, 0.33);
    to.block(vec3(2.8, -0.65, 0.35), vec3(5.4, 0.65, 0.95), WHITE);
    to.block(vec3(3.0, -0.6, 0.95), vec3(3.2, 0.6, 1.5), DARK);
    for (x, y) in [(3.0, -0.58), (3.0, 0.58), (4.5, -0.58), (4.5, 0.58)] {
        rod(to, vec3(x, y, 0.9), vec3(x, y, 1.95), 0.03, GREY);
    }
    to.block(vec3(2.9, -0.65, 1.95), vec3(4.6, 0.65, 2.02), WHITE);
    for i in 0..3 {
        let x = 0.6 - 3.7 * i as f64;
        wheels(to, &[x - 1.0, x + 1.0], 0.72, 0.22);
        to.block(vec3(x - 1.5, -0.75, 0.42), vec3(x + 1.5, 0.75, 0.54), GREY);
        rod(to, vec3(x + 1.5, 0.0, 0.45), vec3(x + 2.3, 0.0, 0.45), 0.04, GREY);
        for end in [-1.47, 1.43] {
            to.block(vec3(x + end, -0.75, 0.54), vec3(x + end + 0.04, 0.75, 1.75), GREY);
        }
        to.block(vec3(x - 1.5, -0.78, 1.75), vec3(x + 1.5, 0.78, 1.82), BLUE);
        for j in 0..8 {
            let (a, b) = (j % 4, j / 4);
            let (from, side) = (x - 1.35 + 0.68 * a as f64, -0.62 + 0.64 * b as f64);
            let high = 0.98 + 0.17 * ((i * 5 + j * 3) % 4) as f64;
            to.block(vec3(from, side, 0.54), vec3(from + 0.60, side + 0.58, high), BAGS[(i + j * 2) % 3]);
        }
    }
}

/// A belt that lifts bags to the hold.
fn belt(to: &mut Builder) {
    wheels(to, &[-1.8, 1.8], 0.95, 0.40);
    to.block(vec3(-2.7, -0.9, 0.42), vec3(2.6, 0.9, 0.95), WHITE);
    to.block(vec3(0.6, 0.35, 0.95), vec3(1.6, 0.85, 1.55), DARK);
    let (low, high) = (vec3(-3.8, -0.25, 0.9), vec3(4.2, -0.25, 2.6));
    to.solid(-0.25, super::mesh::slice(low.x, low.z - 0.12, low.z + 0.12, 0.45), super::mesh::slice(high.x, high.z - 0.12, high.z + 0.12, 0.45), GREY);
    to.solid(-0.25, super::mesh::slice(low.x, low.z + 0.12, low.z + 0.16, 0.36), super::mesh::slice(high.x, high.z + 0.12, high.z + 0.16, 0.36), DARK);
    rod(to, vec3(1.2, -0.25, 0.9), vec3(2.2, -0.25, 2.1), 0.07, GREY);
}

fn generator(to: &mut Builder) {
    wheels(to, &[-1.0, 1.0], 0.85, 0.32);
    to.block(vec3(-1.6, -0.8, 0.42), vec3(1.6, 0.8, 1.75), YELLOW);
    for side in [1.0, -1.0] {
        for i in 0..5 {
            let x = -1.1 + 0.4 * i as f64;
            to.block(vec3(x, side * 0.8 - 0.02, 0.8), vec3(x + 0.26, side * 0.8 + 0.02, 1.45), DARK);
        }
    }
    rod(to, vec3(1.6, 0.0, 0.5), vec3(2.7, 0.0, 0.4), 0.05, GREY);
}

fn tanker(to: &mut Builder) {
    wheels(to, &[-4.2, -2.9, 3.4], 1.25, 0.52);
    to.block(vec3(-5.6, -0.6, 0.65), vec3(4.6, 0.6, 1.0), DARK);
    cab(to, [2.7, 4.7], 1.2, 0.70, 2.75, WHITE);
    // A long drum, flatter than round.
    let row = |x: f64, wide: f64| -> Vec<Vec3> {
        (0..25).map(|i| super::mesh::angles_of(i % 24, 24).0).map(|angle| vec3(x, 1.22 * wide * angle.sin(), 2.0 + 0.95 * wide * angle.cos())).collect()
    };
    let rows = [row(-5.75, 0.02), row(-5.72, 0.60), row(-5.6, 0.90), row(-5.4, 1.0), row(2.2, 1.0), row(2.4, 0.90), row(2.5, 0.60), row(2.52, 0.02)];
    to.surface(&rows, super::mesh::Side::AwayFrom(vec3(-1.6, 0.0, 2.0)), WHITE);
    for x in [-4.0, -1.6, 0.8] {
        to.block(vec3(x - 0.35, -0.35, 2.9), vec3(x + 0.35, 0.35, 3.08), GREY);
    }
    for side in [1.0, -1.0] {
        to.block(vec3(-4.4, side * 1.12 - 0.12, 1.75), vec3(1.6, side * 1.12 + 0.12, 2.05), YELLOW);
    }
}

/// Its box goes up to the galley's door on scissors.
fn caterer(to: &mut Builder) {
    wheels(to, &[-2.7, 2.7], 1.2, 0.50);
    to.block(vec3(-4.0, -0.6, 0.62), vec3(3.8, 0.6, 0.95), DARK);
    cab(to, [2.1, 3.9], 1.15, 0.65, 2.55, BLUE);
    to.block(vec3(-4.2, -1.22, 1.15), vec3(1.8, 1.22, 3.45), WHITE);
    to.block(vec3(1.8, -1.2, 3.25), vec3(3.7, 1.2, 3.42), GREY);
    for side in [1.0, -1.0] {
        to.block(vec3(-3.9, side * 1.22 - 0.015, 1.75), vec3(1.5, side * 1.22 + 0.015, 2.25), BLUE);
    }
}

fn van(to: &mut Builder) {
    wheels(to, &[-1.5, 1.6], 0.95, 0.35);
    to.block(vec3(-2.5, -0.95, 0.35), vec3(0.7, 0.95, 2.05), YELLOW);
    cab(to, [0.7, 1.8], 0.94, 0.35, 2.0, YELLOW);
    to.block(vec3(1.8, -0.9, 0.35), vec3(2.6, 0.9, 1.10), YELLOW);
    for side in [1.0, -1.0] {
        to.block(vec3(-2.2, side * 0.95 - 0.012, 1.25), vec3(0.4, side * 0.95 + 0.012, 1.75), PANE);
    }
}

/// Steps on a small lorry, for aircraft without a bridge.
fn stairs(to: &mut Builder) {
    wheels(to, &[-2.0, 2.0], 1.0, 0.40);
    to.block(vec3(-3.0, -0.95, 0.45), vec3(3.0, 0.95, 0.85), WHITE);
    cab(to, [1.7, 3.0], 0.95, 0.60, 1.95, WHITE);
    let steps = 16;
    for i in 0..steps {
        let share = i as f64 / steps as f64;
        to.block(vec3(-3.4 + 5.4 * share, -0.75, 0.75 + 2.7 * share), vec3(-3.0 + 5.4 * share, 0.75, 0.92 + 2.7 * share), GREY);
    }
    to.block(vec3(2.0, -0.9, 3.35), vec3(3.6, 0.9, 3.5), GREY);
    for side in [1.0, -1.0] {
        let y = side * 0.82;
        rod(to, vec3(-3.4, y, 1.75), vec3(2.0, y, 4.45), 0.04, WHITE);
        rod(to, vec3(2.0, y, 4.45), vec3(3.6, y, 4.45), 0.04, WHITE);
        rod(to, vec3(3.6, y, 3.5), vec3(3.6, y, 4.45), 0.04, WHITE);
        rod(to, vec3(2.0, y, 0.9), vec3(2.0, y, 3.4), 0.07, GREY);
        rod(to, vec3(-0.6, y, 0.9), vec3(-0.6, y, 2.1), 0.07, GREY);
    }
}
