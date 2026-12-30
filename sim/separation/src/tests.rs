//! Checks that use no contract: the limits and the numbers on either side of them, extreme values, and random aircraft
//! beside a second judge in `i128`. Stock Rust runs them too, on the copy from `stock.py --test`.

use crate::{
    FINAL_APPROACH_LIMIT, Place, RADAR_LIMIT, VERTICAL_LIMIT, WIDE_RADAR_LIMIT, WakeCategory, conflicts, is_in_wake,
    is_near, too_close, wake_limit,
};

const HERE: Place = Place { x: 0, y: 0, altitude: 5_000 };
const EXTREMES: [i32; 8] = [i32::MIN, i32::MIN + 1, -1, 0, 1, 1_000, i32::MAX - 1, i32::MAX];

fn at(x: i32, y: i32, altitude: i32) -> Place {
    Place { x, y, altitude }
}

/// The rule once more, written plainly.
fn reference(limit: u32, one: Place, other: Place) -> bool {
    let x = one.x as i128 - other.x as i128;
    let y = one.y as i128 - other.y as i128;
    let height = one.altitude as i128 - other.altitude as i128;
    let limit = limit as i128;
    x * x + y * y < limit * limit && -1_000 < height && height < 1_000
}

/// Also asks the other way round.
fn agrees(limit: u32, one: Place, other: Place) -> bool {
    let wanted = reference(limit, one, other);
    assert!(too_close(limit, one, other) == wanted);
    assert!(too_close(limit, other, one) == wanted);
    wanted
}

#[test]
fn limits_are_in_metres_and_feet() {
    assert!(RADAR_LIMIT == 3 * 1_852);
    assert!(WIDE_RADAR_LIMIT == 5 * 1_852);
    assert!(2 * FINAL_APPROACH_LIMIT == 5 * 1_852);
    assert!(VERTICAL_LIMIT == 1_000);
}

#[test]
fn one_metre_decides() {
    for limit in [RADAR_LIMIT, WIDE_RADAR_LIMIT, FINAL_APPROACH_LIMIT] {
        let edge = limit as i32;
        for sign in [-1, 1] {
            assert!(too_close(limit, HERE, at(sign * (edge - 1), 0, 5_000)));
            assert!(!too_close(limit, HERE, at(sign * edge, 0, 5_000)));
            assert!(!too_close(limit, HERE, at(sign * (edge + 1), 0, 5_000)));
            assert!(too_close(limit, HERE, at(0, sign * (edge - 1), 5_000)));
            assert!(!too_close(limit, HERE, at(0, sign * edge, 5_000)));
            assert!(!too_close(limit, HERE, at(0, sign * (edge + 1), 5_000)));
        }
    }
}

/// A triangle with sides of 3, 4 and 5 NM.
#[test]
fn a_slanted_distance_is_exact() {
    assert!(!too_close(WIDE_RADAR_LIMIT, HERE, at(5_556, 7_408, 5_000)));
    assert!(too_close(WIDE_RADAR_LIMIT, HERE, at(5_555, 7_408, 5_000)));
    assert!(too_close(WIDE_RADAR_LIMIT, HERE, at(5_556, -7_407, 5_000)));
    assert!(!too_close(WIDE_RADAR_LIMIT, HERE, at(-5_557, 7_408, 5_000)));
}

#[test]
fn one_foot_decides() {
    for sign in [-1, 1] {
        assert!(too_close(RADAR_LIMIT, HERE, at(0, 0, 5_000 + sign * 999)));
        assert!(!too_close(RADAR_LIMIT, HERE, at(0, 0, 5_000 + sign * 1_000)));
        assert!(!too_close(RADAR_LIMIT, HERE, at(0, 0, 5_000 + sign * 1_001)));
    }
}

#[test]
fn extreme_values_are_judged() {
    for limit in [0, 1, RADAR_LIMIT, u32::MAX - 1, u32::MAX] {
        for x in EXTREMES {
            for y in EXTREMES {
                for altitude in EXTREMES {
                    for other in EXTREMES {
                        agrees(limit, at(x, y, altitude), at(other, y, 0));
                        agrees(limit, at(x, y, altitude), at(other, other, altitude));
                    }
                }
            }
        }
    }
    assert!(!too_close(0, HERE, HERE));
    assert!(too_close(1, HERE, HERE));
    assert!(!too_close(u32::MAX, at(i32::MIN, 0, 0), at(i32::MAX, 0, 0)));
    assert!(too_close(u32::MAX, at(i32::MIN, 0, 0), at(i32::MAX - 1, 0, 0)));
}

#[test]
fn wake_limits_are_the_table() {
    use WakeCategory::{Heavy, Light, Medium, Super};
    // Ahead downwards, behind across, in nautical miles.
    let all = [Super, Heavy, Medium, Light];
    let table = [[0, 5, 7, 8], [0, 4, 5, 6], [0, 0, 0, 5], [0, 0, 0, 0]];
    for ahead in 0..4 {
        for behind in 0..4 {
            let miles = table[ahead][behind];
            let wanted = if miles == 0 { None } else { Some(miles * 1_852) };
            assert!(wake_limit(all[ahead], all[behind]) == wanted);
        }
    }
}

#[test]
fn conflicts_are_in_order() {
    assert!(conflicts(RADAR_LIMIT, &[]).is_empty());
    assert!(conflicts(RADAR_LIMIT, &[HERE]).is_empty());
    let four = [HERE, HERE, at(1_000_000, 0, 0), HERE];
    let found = conflicts(RADAR_LIMIT, &four);
    assert!(found.len() == 3);
    assert!(found[0] == (0, 1) && found[1] == (0, 3) && found[2] == (1, 3));
    // The last two alone.
    let last = [at(1_000_000, 0, 0), at(-1_000_000, 0, 0), HERE, HERE];
    let found = conflicts(RADAR_LIMIT, &last);
    assert!(found.len() == 1 && found[0] == (2, 3));
}

/// Xorshift, so that each run is the same.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// From `-most` to `most`.
    fn around(&mut self, most: i64) -> i64 {
        ((self.next() >> 8) % (2 * most as u64 + 1)) as i64 - most
    }

    fn number(&mut self) -> i32 {
        (self.next() >> 32) as i32
    }
}

fn moved(from: i32, by: i64) -> i32 {
    (from as i64 + by).clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

/// Anywhere, near `one`, or within some metres of the limit and some feet of 1,000.
fn other_place(random: &mut Random, limit: u32, one: Place) -> Place {
    match random.next() % 4 {
        0 => at(random.number(), random.number(), random.number()),
        1 => at(
            moved(one.x, random.around(limit as i64 + 10)),
            moved(one.y, random.around(limit as i64 + 10)),
            moved(one.altitude, random.around(1_500)),
        ),
        _ => {
            let x = random.around(limit as i64);
            let y = ((limit as f64) * (limit as f64) - (x as f64) * (x as f64)).sqrt() as i64;
            let side = if random.next() % 2 == 0 { 1 } else { -1 };
            let up = if random.next() % 2 == 0 { 1_000 } else { 0 };
            at(
                moved(one.x, x),
                moved(one.y, side * (y + random.around(2))),
                moved(one.altitude, side * (up + random.around(2))),
            )
        }
    }
}

#[test]
fn random_pairs_agree_with_the_reference() {
    let mut random = Random(0x9e37_79b9_7f4a_7c15);
    let mut near = 0;
    for turn in 0..1_000_000 {
        let limit = match turn % 5 {
            0 => RADAR_LIMIT,
            1 => WIDE_RADAR_LIMIT,
            2 => FINAL_APPROACH_LIMIT,
            3 => (random.next() >> 32) as u32,
            _ => u32::MAX - (random.next() % 4) as u32,
        };
        let one = at(random.number(), random.number(), random.number());
        let other = other_place(&mut random, limit, one);
        if agrees(limit, one, other) {
            near += 1;
        }
    }
    // Both answers come up often.
    assert!(near > 100_000 && near < 900_000);
}

#[test]
fn random_conflicts_agree_with_the_reference() {
    let mut random = Random(0x2545_f491_4f6c_dd1d);
    for turn in 0..3_000 {
        let mut aircraft = Vec::new();
        for _ in 0..turn % 25 {
            aircraft.push(at(
                random.around(12_000) as i32,
                random.around(12_000) as i32,
                random.around(2_000) as i32,
            ));
        }
        let found = conflicts(RADAR_LIMIT, &aircraft);
        let mut next = 0;
        for i in 0..aircraft.len() {
            for j in i + 1..aircraft.len() {
                if reference(RADAR_LIMIT, aircraft[i], aircraft[j]) {
                    assert!(next < found.len() && found[next] == (i, j));
                    next += 1;
                }
            }
        }
        assert!(next == found.len());
    }
}

/// ICAO's table, each pair 1 m before its limit, at it and 1 m beyond it, in every direction and whatever the heights.
#[test]
fn one_metre_decides_about_every_wake() {
    use WakeCategory::{Heavy, Light, Medium, Super};
    let miles = [[0, 0, 0, 0], [5, 0, 0, 0], [6, 5, 4, 0], [8, 7, 5, 0]];
    for (i, ahead) in [Light, Medium, Heavy, Super].into_iter().enumerate() {
        for (j, behind) in [Light, Medium, Heavy, Super].into_iter().enumerate() {
            let edge = miles[i][j] * 1_852;
            for (x, y) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                for altitude in [5_000, 3_000, i32::MAX] {
                    let place = |far: i32| at(x * far, y * far, altitude);
                    assert!(is_in_wake(ahead, behind, HERE, place(edge - 1)) == (edge > 0));
                    assert!(!is_in_wake(ahead, behind, HERE, place(edge)));
                    assert!(!is_in_wake(ahead, behind, HERE, place(edge + 1)));
                    assert!(edge == 0 || is_near(edge as u32, HERE, place(edge - 1)));
                }
            }
        }
    }
}
