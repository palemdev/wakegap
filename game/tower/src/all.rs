//! The view out of the tower: the airport, the land around it, and the aircraft of a shift in it.
//!
//! `shapes` gives what the program uploads once, and `Tower::world` then says where each of them is drawn. Nothing here
//! draws, and nothing changes the shift.

mod aircraft;
mod field;
mod land;
mod light;
mod look;
mod mesh;
mod movement;
mod plan;
#[cfg(test)]
mod tests;

pub use look::{Lens, Look};
pub use movement::{Pose, Shown};

use flight::WakeCategory;
use math::{vec3, Mat3, Mat4, Quat, Vec3, FORWARD, IDENTITY, LEFT};
use movement::Movement;
use shift::{Airport, Id, Shift};
use tb_types::{Camera, Draw, Mesh, Shape};

const KINDS: [WakeCategory; 4] = [WakeCategory::Light, WakeCategory::Medium, WakeCategory::Heavy, WakeCategory::Super];
/// The order of `shapes`: these, and then four parts of each kind of aircraft.
const SKY: usize = 0;
const HILLS: usize = 1;
const FIELDS: usize = 2;
const STANDS: usize = 3;
const GROUND: usize = 4;
const BUILDINGS: usize = 5;
const AIRCRAFT: usize = 6;
const PARTS: usize = 4;

/// Aircraft have their wheels out below this height, in m.
const GEAR: f64 = 600.0;
/// How fast propellers turn, in rad for each tick. Faster ones would seem to stand still or to turn back.
const SPINNING: f64 = 0.9;
/// Those further away aren't drawn: they are smaller than a pixel. In m.
const FURTHEST: f64 = 45_000.0;
/// Shadows of what is near the tower are finer up to so far.
const NEARBY: f64 = 1_500.0;

/// What there is to upload, in the order in which `world` wants the meshes. A shape may be empty.
pub fn shapes(airport: &Airport) -> Vec<Shape> {
    let mut shapes = vec![land::sky(), land::hills(airport), land::fields(), land::stands(), field::ground(airport.length), field::buildings()];
    for kind in KINDS {
        let parts = aircraft::parts(kind);
        shapes.extend([parts.painted, parts.hull, parts.gear, parts.propeller]);
    }
    shapes
}

pub struct Tower {
    pub look: Look,
    /// Whom the binoculars follow.
    pub followed: Option<Id>,
    movement: Movement,
    airport: Airport,
    tick: u64,
}

/// An aircraft in the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    pub id: Id,
    pub pixel: [f64; 2],
    /// Half its size in pixels, and how far away it is in m.
    pub radius: f64,
    pub away: f64,
    /// It flies, and comes more or less towards the tower, so its landing light shows.
    pub has_light: bool,
}

impl Tower {
    pub fn new(airport: &Airport) -> Tower {
        let mut tower = Tower {
            look: Look { heading: 0.0, up: 0.0, field: 1.0 },
            followed: None,
            movement: Movement::new(),
            airport: airport.clone(),
            tick: 0,
        };
        // The runway from its beginning to where most have slowed down.
        tower.look = Look::towards(tower.eye(), tower.place(330.0, 0.0, 0.0));
        tower
    }

    fn place(&self, x: f64, y: f64, z: f64) -> Vec3 {
        self.airport.runway.threshold + plan::turn_of(&self.airport.runway).rotate(vec3(x, y, z))
    }

    /// Where the controller's eyes are.
    pub fn eye(&self) -> Vec3 {
        self.place(plan::TOWER[0], plan::TOWER[1], plan::EYES)
    }

    /// Once after every step of the shift.
    pub fn watch(&mut self, shift: &Shift) {
        self.tick = shift.tick;
        self.movement.watch(shift);
    }

    pub fn shown(&self, share: f64) -> Vec<Shown> {
        self.movement.shown(share, &self.airport.runway)
    }

    /// Once per picture. `seconds` are those of the clock, and `share` is as for `world`.
    pub fn pass(&mut self, seconds: f64, share: f64) {
        let Some(id) = self.followed else { return };
        match self.shown(share).iter().find(|shown| shown.id == Some(id)) {
            Some(shown) => self.look.follow(shown.pose.place + vec3(0.0, 0.0, 4.0) - self.eye(), seconds),
            None => self.followed = None,
        }
    }

    /// Those in the picture, with the nearest one last.
    pub fn sights(&self, lens: &Lens, share: f64) -> Vec<Sight> {
        let eye = self.eye();
        let mut sights = Vec::new();
        for shown in self.shown(share) {
            let Some(id) = shown.id else { continue };
            let away = shown.pose.place + vec3(0.0, 0.0, 4.0) - eye;
            let Some((pixel, scale)) = lens.pixel(away) else { continue };
            let (east, north) = flight::direction(shown.pose.heading);
            let is_coming = away.x * east + away.y * north < -0.5 * away.length();
            sights.push(Sight {
                id,
                pixel,
                radius: 0.6 * scale * aircraft::radius(shown.kind),
                away: away.length(),
                has_light: shown.is_airborne && is_coming,
            });
        }
        sights.sort_by(|one, other| other.away.total_cmp(&one.away));
        sights
    }

    /// `meshes` are those of `shapes`, and `share` of a step has passed since the one before the last.
    pub fn world(&self, meshes: &[Option<Mesh>], lens: &Lens, share: f64) -> (Camera, Vec<Draw>) {
        let eye = self.eye();
        let ground = self.airport.runway.threshold;
        let shown = self.shown(share);
        let mut draws = Vec::with_capacity(AIRCRAFT + 4 * shown.len());
        let mut add = |number: usize, turn: Quat, place: Vec3, tint: [f32; 4], flags: u32| {
            if let Some(Some(mesh)) = meshes.get(number) {
                let transform = Mat4::of(&Mat3::of(turn, vec3(1.0, 1.0, 1.0)), place - eye).to_f32();
                draws.push(Draw { flags, ..Draw::new(*mesh, transform, tint) });
            }
        };
        let turn = plan::turn_of(&self.airport.runway);
        let far_shadow = Draw::MAPS[1] | Draw::MAPS[2];
        add(SKY, IDENTITY, eye, PLAIN, 0);
        add(HILLS, IDENTITY, ground, PLAIN, 0);
        add(FIELDS, turn, ground, PLAIN, 0);
        add(STANDS, turn, ground, PLAIN, far_shadow);
        add(GROUND, turn, ground, PLAIN, 0);
        add(BUILDINGS, turn, ground, PLAIN, far_shadow | Draw::MAPS[0]);

        // The finest shadows are for the aircraft that is nearest to the middle of the picture.
        let mut focus = light::on_ground(eye, lens.forward, ground.z, NEARBY);
        let mut least = f64::INFINITY;
        let near_shadow = far_shadow | Draw::MAPS[0];
        for Shown { kind, code, pose, .. } in &shown {
            let away = pose.place - eye;
            let far = away.length();
            if !(far < FURTHEST) {
                continue;
            }
            let height = pose.place.z - ground.z;
            let aside = away.cross(lens.forward).length() / far.max(1.0);
            if away.dot(lens.forward) > 0.0 && aside < least && height < 100.0 {
                least = aside;
                focus = vec3(pose.place.x, pose.place.y, ground.z);
            }
            let turn = plan::yaw(pose.heading).times(Quat::about(LEFT, -pose.pitch)).times(Quat::about(FORWARD, pose.bank));
            let first = AIRCRAFT + PARTS * KINDS.iter().position(|other| other == kind).unwrap_or(1);
            add(first, turn, pose.place, colour_of(code), near_shadow);
            add(first + 1, turn, pose.place, PLAIN, near_shadow);
            if height < GEAR {
                add(first + 2, turn, pose.place, PLAIN, near_shadow);
            }
            for hub in aircraft::hubs(*kind).iter().flatten() {
                let spin = Quat::about(FORWARD, SPINNING * ((self.tick % 100_000) as f64 + share));
                add(first + 3, turn.times(spin), pose.place + turn.rotate(*hub), PLAIN, near_shadow);
            }
        }
        let day = light::day();
        let middles = [focus, light::on_ground(eye, lens.forward, ground.z, NEARBY), self.place(0.5 * self.airport.length, 0.0, 0.0)];
        let light = light::light(&day, eye, middles);
        let [red, green, blue] = light.horizon;
        (Camera { view_projection: lens.matrix(), clear_colour: [red, green, blue, 1.0], light }, draws)
    }
}

const PLAIN: [f32; 4] = [1.0; 4];

/// The airline's, of fin and engines.
fn colour_of(code: &str) -> [f32; 4] {
    match code {
        "MWE" => [0.020, 0.090, 0.330, 1.0],
        "FLK" => [0.480, 0.055, 0.030, 1.0],
        "KRA" => [0.620, 0.330, 0.010, 1.0],
        "DOL" => [0.050, 0.055, 0.065, 1.0],
        "ELS" => [0.010, 0.230, 0.200, 1.0],
        "RAB" => [0.140, 0.040, 0.240, 1.0],
        "SPZ" => [0.330, 0.170, 0.070, 1.0],
        "MIL" => [0.030, 0.230, 0.070, 1.0],
        _ => [0.350, 0.360, 0.380, 1.0],
    }
}
