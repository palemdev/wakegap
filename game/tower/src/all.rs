//! The view out of the tower: the airport, the land around it, and the aircraft of a shift in it.
//!
//! `shapes` gives what the program uploads once, and `Tower::world` then says where each of them is drawn. Nothing here
//! draws, and nothing changes the shift.

mod aircraft;
mod apron;
mod field;
mod form;
mod gear;
mod lamps;
mod land;
mod light;
mod livery;
mod look;
mod mesh;
mod movement;
mod plan;
#[cfg(test)]
mod tests;
mod weather;

pub use lamps::{pools, Pools};
pub use look::{Lens, Look};
pub use movement::{Lamps, Pose, Shown};

use flight::WakeCategory;
use math::{vec3, Mat3, Mat4, Quat, Vec3, FORWARD, IDENTITY, LEFT};
use movement::Movement;
use shift::{Airport, Id, Shift};
use tb_types::{Camera, Draw, Light, Mesh, Shape, Stroke};
use weather::Weather;

const KINDS: [WakeCategory; 4] = [WakeCategory::Light, WakeCategory::Medium, WakeCategory::Heavy, WakeCategory::Super];
/// The order of `shapes`: these, then so many parts of each kind of aircraft, and then the airlines' names for each kind.
const SKY: usize = 0;
const HILLS: usize = 1;
const FIELDS: usize = 2;
const STANDS: usize = 3;
const GROUND: usize = 4;
const BUILDINGS: usize = 5;
const AIRCRAFT: usize = 6;
const PARTS: usize = 6;
const NAMES: usize = AIRCRAFT + PARTS * KINDS.len();
/// Then the lamps of the airport and the land, the flash of the approach lights, the windows at night, and each kind's lamps.
const LAMPS: usize = NAMES + livery::AIRLINES.len() * KINDS.len();
const TOWNS: usize = LAMPS + 1;
const FLASH: usize = LAMPS + 2;
const WINDOWS: usize = LAMPS + 3;
const ON_AIRCRAFT: usize = LAMPS + 4;
/// Its windows, those that always burn, the red ones, the flashes, and those for landing and taxiing.
const KINDS_OF_LAMPS: usize = 6;
/// Lamps for landing burn below this height, in m: 10,000 ft.
const LANDING: f64 = 3_048.0;
/// How large an aircraft's beam is compared with the headlamps that the shader has.
const BEAM: f64 = 5.0;
/// And how bright.
const BEAMS: f32 = 10.0;
/// Lamps on the tailplane light up the airline's colours at night, so that one sees whose it is. So much brighter they are.
const LOGO: f32 = 2.5;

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
    let mut names = Vec::new();
    for kind in KINDS {
        let parts = aircraft::parts(kind);
        shapes.extend([parts.painted, parts.hull, parts.gear, parts.propeller, parts.flaps, parts.spoilers]);
        names.extend(parts.names);
    }
    shapes.extend(names);
    shapes.extend([lamps::airport(airport.length), lamps::land(), lamps::flash(), lamps::windows()]);
    for kind in KINDS {
        let lamps::OfAircraft { steady, red, flash, landing, taxi } = aircraft::lamps(kind);
        shapes.extend([aircraft::cabin(kind), steady, red, flash, landing, taxi]);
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
    weather: Weather,
}

/// An aircraft in the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    pub id: Id,
    pub pixel: [f64; 2],
    /// Half its size in pixels, and how far away it is in m.
    pub radius: f64,
    pub away: f64,
}

impl Tower {
    pub fn new(airport: &Airport) -> Tower {
        let mut tower = Tower {
            look: Look { heading: 0.0, up: 0.0, field: 1.0 },
            followed: None,
            movement: Movement::new(),
            airport: airport.clone(),
            tick: 0,
            weather: weather::FINE,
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
        self.weather = Weather::of(shift);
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

    /// How far away one can see an aircraft, in m.
    pub fn reach(&self) -> f64 {
        self.weather.reach()
    }

    /// The rain that falls before the window.
    pub fn drops(&self, lens: &Lens, share: f64) -> Vec<Stroke> {
        self.weather.drops(lens, self.seconds(share))
    }

    /// Of the shift, for what blinks and falls.
    fn seconds(&self, share: f64) -> f64 {
        (self.tick as f64 + share) * flight::STEP
    }

    /// Those in the picture, with the nearest one last.
    pub fn sights(&self, lens: &Lens, share: f64) -> Vec<Sight> {
        let eye = self.eye();
        let mut sights = Vec::new();
        for shown in self.shown(share) {
            let Some(id) = shown.id else { continue };
            let away = shown.pose.place + vec3(0.0, 0.0, 4.0) - eye;
            let Some((pixel, scale)) = lens.pixel(away) else { continue };
            sights.push(Sight {
                id,
                pixel,
                radius: 0.6 * scale * aircraft::radius(shown.kind),
                away: away.length(),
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
        let day = self.weather.day();
        let lit = 1.0 + LOGO * day.lamps;
        let near_shadow = far_shadow | Draw::MAPS[0];
        for shown in &shown {
            let pose = &shown.pose;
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
            let wheels = height < GEAR;
            for (number, turn, place, [red, green, blue, alpha]) in dressed(shown, wheels, self.tick, share) {
                add(number, turn, place, [red * lit, green * lit, blue * lit, alpha], near_shadow);
            }
        }
        // By day lamps hardly show, but in fog they are turned up.
        let dark = day.lamps as f64;
        let bright = [0.05 + 0.95 * dark, (3_000.0 / self.weather.visibility - 0.5).clamp(0.0, 0.7)].into_iter().fold(0.0, f64::max);
        let on = |by: f64| [by as f32, by as f32, by as f32, lens.slope() as f32];
        let seconds = self.seconds(share);
        if day.shine > 0.0 {
            add(WINDOWS, turn, ground, PLAIN, 0);
            add(TOWNS, turn, ground, on(dark), Draw::GLASS);
        }
        add(LAMPS, turn, ground, on(bright), Draw::GLASS);
        if let Some(x) = lamps::flash_at(seconds) {
            add(FLASH, turn, self.place(x, 0.0, 0.0), on(bright), Draw::GLASS);
        }
        let mut beams: Vec<(f64, [f32; 16])> = Vec::new();
        for one in &shown {
            let Shown { pose, kind, .. } = *one;
            let (away, height) = ((pose.place - eye).length(), pose.place.z - ground.z);
            if !(away < FURTHEST) {
                continue;
            }
            let first = ON_AIRCRAFT + KINDS_OF_LAMPS * number_of(kind);
            let turn = turn_of(&pose);
            let own = one.id.unwrap_or(0) as f64 * 0.37;
            let mut burn = |number: usize, by: f64| add(first + number, turn, pose.place, on(by), Draw::GLASS);
            burn(1, bright);
            let is_moving = one.lamps != Lamps::Parked;
            if is_moving && lamps::is_red(seconds, own) {
                burn(2, 0.3 + 0.7 * dark);
            }
            let has_beams = one.lamps == Lamps::Flying && height < LANDING;
            if one.lamps == Lamps::Flying && lamps::is_flash(seconds, own) {
                burn(3, 0.4 + 0.6 * dark);
            }
            if has_beams {
                burn(4, 0.4 + 0.6 * dark);
            }
            if is_moving && height < GEAR {
                burn(5, 0.3 + 0.7 * dark);
            }
            if day.shine > 0.0 {
                add(first, turn, pose.place, PLAIN, 0);
            }
            if has_beams && dark > 0.0 && height < 120.0 {
                beams.push((away, beam(turn, pose.place - eye)));
            }
        }
        beams.sort_by(|one, other| one.0.total_cmp(&other.0));
        let middles = [focus, light::on_ground(eye, lens.forward, ground.z, NEARBY), self.place(0.5 * self.airport.length, 0.0, 0.0)];
        let mut light = light::light(&day, eye, middles);
        for (i, (_, matrix)) in beams.iter().take(Light::CARS).enumerate() {
            light.cars[i] = *matrix;
            light.lamps[i] = day.lamps * BEAMS;
        }
        let corner = ground + lamps::pools_corner(&self.airport) - eye;
        light.pools = POOLS.map(|part| part * day.lamps);
        light.pool_place = [corner.x as f32, corner.y as f32, (1.0 / lamps::WIDE) as f32];
        let [red, green, blue] = light.horizon;
        (Camera { view_projection: lens.matrix(), clear_colour: [red, green, blue, 1.0], light }, draws)
    }
}

/// What a white surface gets right below a mast.
const POOLS: [f32; 3] = [1.05, 0.96, 0.80];

/// From a place, seen from the eye, to an aircraft's axes, for the light that it throws ahead.
fn beam(turn: Quat, place: Vec3) -> [f32; 16] {
    let axes = [FORWARD, LEFT, math::UP].map(|axis| turn.rotate(axis) * (1.0 / BEAM));
    let row = |part: fn(&Vec3) -> f64| [part(&axes[0]), part(&axes[1]), part(&axes[2]), 0.0];
    let moved = axes.map(|axis| -axis.dot(place));
    Mat4 { columns: [row(|axis| axis.x), row(|axis| axis.y), row(|axis| axis.z), [moved[0], moved[1], moved[2], 1.0]] }.to_f32()
}

fn number_of(kind: WakeCategory) -> usize {
    KINDS.iter().position(|other| *other == kind).unwrap_or(1)
}

fn turn_of(pose: &Pose) -> Quat {
    plan::yaw(pose.heading).times(Quat::about(LEFT, -pose.pitch)).times(Quat::about(FORWARD, pose.bank))
}

/// The shapes that make one aircraft, each with its turn, its place and its tint.
fn dressed(shown: &Shown, has_wheels: bool, tick: u64, share: f64) -> Vec<(usize, Quat, Vec3, [f32; 4])> {
    let Shown { kind, code, pose, flaps, has_spoilers, .. } = *shown;
    let (turn, number) = (turn_of(&pose), number_of(kind));
    let first = AIRCRAFT + PARTS * number;
    let mut all = vec![(first, turn, pose.place, colour_of(code)), (first + 1, turn, pose.place, PLAIN)];
    if has_wheels {
        all.push((first + 2, turn, pose.place, PLAIN));
    }
    for hub in aircraft::hubs(kind).iter().flatten() {
        let spin = Quat::about(FORWARD, SPINNING * ((tick % 100_000) as f64 + share));
        all.push((first + 3, turn.times(spin), pose.place + turn.rotate(*hub), PLAIN));
    }
    if flaps > 0.02 {
        all.push((first + 4, turn, pose.place + turn.rotate(aircraft::tucked(kind) * (1.0 - flaps)), PLAIN));
    }
    if has_spoilers {
        all.push((first + 5, turn, pose.place, PLAIN));
    }
    if let Some(airline) = livery::AIRLINES.iter().position(|(other, _)| *other == code) {
        all.push((NAMES + livery::AIRLINES.len() * number + airline, turn, pose.place, colour_of(code)));
    }
    all
}

/// All four kinds from close by, for pictures: on the taxiway as after a landing, seen from ahead and a little above.
pub fn parade(airport: &Airport, meshes: &[Option<Mesh>], size: (u32, u32)) -> (Camera, Vec<Draw>) {
    let tower = Tower::new(airport);
    let eye = tower.place(1_214.0, -282.0, 9.0);
    let ahead = tower.place(1_290.0, -212.0, 5.0);
    let lens = Lens::new(&Look { field: 0.62, ..Look::towards(eye, ahead) }, size, size.0 as f64);
    let ground = airport.runway.threshold;
    let turn = plan::turn_of(&airport.runway);
    let mut draws = Vec::new();
    let near = Draw::MAPS[0] | Draw::MAPS[1] | Draw::MAPS[2];
    let mut add = |number: usize, turn: Quat, place: Vec3, tint: [f32; 4], flags: u32| {
        if let Some(Some(mesh)) = meshes.get(number) {
            let transform = Mat4::of(&Mat3::of(turn, vec3(1.0, 1.0, 1.0)), place - eye).to_f32();
            draws.push(Draw { flags, ..Draw::new(*mesh, transform, tint) });
        }
    };
    add(SKY, IDENTITY, eye, PLAIN, 0);
    add(HILLS, IDENTITY, ground, PLAIN, 0);
    for number in [FIELDS, STANDS, GROUND, BUILDINGS] {
        add(number, turn, ground, PLAIN, 0);
    }
    for (kind, code, x, y) in [
        (WakeCategory::Light, "SPZ", 1_250.0, -252.0),
        (WakeCategory::Medium, "KRA", 1_278.0, -228.0),
        (WakeCategory::Heavy, "MWE", 1_322.0, -180.0),
        (WakeCategory::Super, "ELS", 1_375.0, -104.0),
    ] {
        let pose = Pose { place: tower.place(x, y, 0.0), heading: airport.runway.heading + math::wrap_turn(std::f64::consts::PI + 0.12), pitch: 0.0, bank: 0.0 };
        let shown = Shown { id: None, kind, code, pose, is_airborne: false, flaps: 1.0, has_spoilers: kind == WakeCategory::Medium, lamps: Lamps::Parked };
        for (number, turn, place, tint) in dressed(&shown, true, 0, 0.0) {
            add(number, turn, place, tint, near);
        }
    }
    let day = weather::FINE.day();
    let middle = vec3(ahead.x, ahead.y, ground.z);
    let light = light::light(&day, eye, [middle, middle, middle]);
    let [red, green, blue] = light.horizon;
    (Camera { view_projection: lens.matrix(), clear_colour: [red, green, blue, 1.0], light }, draws)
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
