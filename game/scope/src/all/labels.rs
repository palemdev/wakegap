//! Where labels go, so that each can be read.

use super::drawing::Scope;
use super::target::{Plate, Target};

/// In units of the design, from the target to the nearest side or corner of its label.
const DISTANCES: [f64; STEPS] = [16.0, 30.0, 48.0, 72.0];
const WAYS: usize = 8;
const STEPS: usize = 4;
/// How often each label looks again for a better spot.
const ROUNDS: usize = 4;
/// Between two labels, in units of the design.
const GAP: f64 = 3.0;
/// On a target's way of the next minute, this many points count, and as many between a target and its label.
const POINTS: usize = 5;

/// What is bad about a spot. All of a label under another one counts `COVERED`.
const COVERED: f64 = 400.0;
const TOUCHED: f64 = 10.0;
const ON_TARGET: f64 = 60.0;
const ON_WAY: f64 = 6.0;
const ON_DOT: f64 = 4.0;
const ON_NOTE: f64 = 25.0;
const OUTSIDE: f64 = 300.0;
const FURTHER: f64 = 5.0;
/// So that a label stays where it is, unless there is a reason.
const MOVED: f64 = 12.0;

/// One of the places around a target where its label can be.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Spot(u8);

impl Spot {
    pub const COUNT: usize = WAYS * STEPS;

    /// The spot of a number below `COUNT`. Others count from the start again.
    pub fn new(number: usize) -> Spot {
        Spot((number % Spot::COUNT) as u8)
    }

    /// To the right and down, of length 1. The first is up and to the right, and then they go round to the right.
    pub(super) fn way(self) -> [f64; 2] {
        const ASLANT: f64 = std::f64::consts::FRAC_1_SQRT_2;
        match self.0 as usize % WAYS {
            0 => [ASLANT, -ASLANT],
            1 => [1.0, 0.0],
            2 => [ASLANT, ASLANT],
            3 => [0.0, 1.0],
            4 => [-ASLANT, ASLANT],
            5 => [-1.0, 0.0],
            6 => [-ASLANT, -ASLANT],
            _ => [0.0, -1.0],
        }
    }

    pub(super) fn distance(self) -> f64 {
        DISTANCES[(self.0 as usize / WAYS).min(STEPS - 1)]
    }
}

/// What a label should not lie on.
struct Obstacle {
    at: [f64; 2],
    cost: f64,
    margin: f64,
}

impl Scope<'_> {
    /// Finds a spot for each label where it hides no other one and little else. That goes for the notes that are there
    /// already, so call it after those. `last` are those of the picture before, and
    /// the labels keep them if they can. It takes a while for many targets, so call it once for each turn of the radar and
    /// not for each picture.
    pub fn spots(&self, targets: &[Target<'_>], last: &[Spot]) -> Vec<Spot> {
        let scale = self.view.scale();
        let obstacles = self.obstacles(targets);
        let mut plates = Vec::with_capacity(targets.len());
        // For each target one after the other, its plate at each spot and what is bad about it whatever other labels do.
        let mut fixed = Vec::with_capacity(targets.len());
        for (i, target) in targets.iter().enumerate() {
            let size = self.label_size(target);
            let before = last.get(i).copied();
            let mut choices = Vec::with_capacity(Spot::COUNT);
            for number in 0..Spot::COUNT {
                let spot = Spot::new(number);
                let plate = self.label_plate(target, size, spot);
                let mut cost = FURTHER * (number / WAYS) as f64;
                if before.is_some_and(|before| before != spot) {
                    cost += MOVED;
                }
                let [width, height] = self.view.size();
                if plate.x < 0.0 || plate.y < 0.0 || plate.x + plate.w > width || plate.y + plate.h > height {
                    cost += OUTSIDE;
                }
                for obstacle in &obstacles {
                    if plate.has(obstacle.at, obstacle.margin) {
                        cost += obstacle.cost;
                    }
                }
                choices.push((plate, cost));
            }
            plates.push(choices[before.unwrap_or_default().0 as usize].0);
            fixed.push(choices);
        }

        let mut spots = vec![Spot::default(); targets.len()];
        for _ in 0..ROUNDS {
            for i in 0..targets.len() {
                let middle = self.view.pixel(targets[i].place);
                let mut least = f64::INFINITY;
                for number in 0..Spot::COUNT {
                    let (plate, mut cost) = fixed[i][number];
                    let end = plate.nearest(middle);
                    for j in 0..plates.len() {
                        if i == j || cost >= least {
                            continue;
                        }
                        let shared = plate.shared(&plates[j], scale * GAP);
                        if shared > 0.0 {
                            cost += TOUCHED + COVERED * shared / (plate.w * plate.h);
                        }
                        for k in 1..POINTS + 1 {
                            let share = k as f64 / (POINTS + 1) as f64;
                            let at = [middle[0] + share * (end[0] - middle[0]), middle[1] + share * (end[1] - middle[1])];
                            if plates[j].has(at, 0.0) {
                                cost += ON_WAY;
                            }
                        }
                    }
                    if cost < least {
                        least = cost;
                        spots[i] = Spot::new(number);
                    }
                }
                plates[i] = fixed[i][spots[i].0 as usize].0;
            }
        }
        spots
    }

    fn obstacles(&self, targets: &[Target<'_>]) -> Vec<Obstacle> {
        let scale = self.view.scale();
        let mut obstacles = Vec::with_capacity(targets.len() * (POINTS + 6));
        for target in targets {
            let (at, ahead) = (self.view.pixel(target.place), self.view.pixel(target.ahead()));
            obstacles.push(Obstacle { at, cost: ON_TARGET, margin: 7.0 * scale });
            for k in 1..POINTS + 1 {
                let share = k as f64 / POINTS as f64;
                let at = [at[0] + share * (ahead[0] - at[0]), at[1] + share * (ahead[1] - at[1])];
                obstacles.push(Obstacle { at, cost: ON_WAY, margin: scale });
            }
            for &dot in target.dots() {
                obstacles.push(Obstacle { at: self.view.pixel(dot), cost: ON_DOT, margin: 2.0 * scale });
            }
        }
        for &at in &self.notes {
            obstacles.push(Obstacle { at, cost: ON_NOTE, margin: 8.0 * scale });
        }
        obstacles
    }
}
