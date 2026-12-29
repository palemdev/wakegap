//! Draws the radar with 60 aircraft, without a window, and writes images for a person to look at. Then it measures how long
//! the graphics card takes for them, and for one with 5,000 strokes and 60 labels.
//!
//!   tools/rbuild build //game/scope/lab //backend:shaders
//!   tools/offscreen bazel-bin/game/scope/lab/lab bazel-bin/backend/shaders FOLDER
//!   tools/offscreen bazel-bin/game/scope/lab/lab bazel-bin/backend/shaders FOLDER --validation
//!
//! FOLDER has to exist. The images are PPM files, which `magick a.ppm a.png` converts. With `--validation`, Vulkan's
//! validation layer watches, and any error of it is one of this program. Then the times say nothing.

use canvas::{Align, Letters, Sheet};
use scope::{Look, Pen, Rings, Runway, Scope, Target, View, CENTRELINE, CHOSEN, GROUND, MILE, NOTE};
use std::process::ExitCode;
use std::time::Instant;
use tb_backend::{Backend, Config};
use tb_types::{Camera, Headset, Mirror, Quad, Stroke, Texture};

const SIZE: (u32, u32) = (1920, 1080);
const SIZES: [(u32, u32); 3] = [SIZE, (1280, 720), (3840, 2160)];
/// What the graphics card may spend on a picture with so many strokes, in ns.
const MOST_TIME: u32 = 1_000_000;
const STROKES: usize = 5000;
const AIRCRAFT: usize = 60;
const IMAGES: usize = 1000;
/// m/s for each knot.
const KNOT: f64 = MILE / 3600.0;
/// Of the radar's antenna, in s.
const TURN: f64 = 4.0;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let words: Vec<&str> = args.iter().skip(1).map(|word| word.as_str()).collect();
    let done = match words.as_slice() {
        [shaders, folder] => run(shaders, folder, false),
        [shaders, folder, "--validation"] => run(shaders, folder, true),
        _ => Err(String::from("usage: lab SHADERS FOLDER [--validation]")),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("lab: {message}");
            ExitCode::FAILURE
        }
    }
}

struct Aircraft {
    place: [f64; 2],
    velocity: [f64; 2],
    trail: Vec<[f64; 2]>,
    look: Look,
    name: String,
    info: String,
}

/// A direction in degrees clockwise from north, as x and y.
fn way(heading: f64) -> [f64; 2] {
    let angle = heading.to_radians();
    [angle.sin(), angle.cos()]
}

/// So many miles in a direction from the threshold, which is the origin.
fn at(bearing: f64, miles: f64) -> [f64; 2] {
    let [x, y] = way(bearing);
    [x * miles * MILE, y * miles * MILE]
}

fn aircraft(number: usize, place: [f64; 2], heading: f64, knots: f64, level: u32, climb: i32, look: Look) -> Aircraft {
    let [x, y] = way(heading);
    let velocity = [x * knots * KNOT, y * knots * KNOT];
    let mut trail = Vec::new();
    for i in 1..6 {
        // Each third turn of the antenna leaves a dot.
        let ago = 3.0 * TURN * i as f64;
        trail.push([place[0] - ago * velocity[0], place[1] - ago * velocity[1]]);
    }
    let airlines = ["FLK", "RAB", "MWE", "DOL", "KRA", "SPZ", "ELS"];
    let name = format!("{}{}", airlines[number * 5 % airlines.len()], 12 + number * 137 % 880);
    let arrow = if climb > 0 { "↑" } else if climb < 0 { "↓" } else { " " };
    Aircraft { place, velocity, trail, look, name, info: format!("{level:03}{arrow}{knots:.0}") }
}

/// Arrivals on the line to runway 24 and on their way there, departures to the west, and others that pass high above.
fn traffic() -> Vec<Aircraft> {
    let mut all: Vec<Aircraft> = Vec::new();
    for i in 0..6 {
        let miles = 3.0 + 4.2 * i as f64;
        all.push(aircraft(i, at(60.0, miles), 240.0, 138.0 + 8.0 * i as f64, (3.2 * miles) as u32, -1, Look::Plain));
    }
    // Downwind on both sides, and on base.
    for i in 0..4 {
        let [x, y] = at(60.0, 2.0 + 6.0 * i as f64);
        let ([left, up], [right, down]) = (at(330.0, 6.5), at(150.0, 7.5));
        all.push(aircraft(10 + i, [x + left, y + up], 60.0, 210.0, 60, 0, Look::Plain));
        all.push(aircraft(20 + i, [x + right, y + down], 60.0, 220.0, 70, -1, Look::Plain));
    }
    all.push(aircraft(30, at(73.0, 26.5), 330.0, 190.0, 40, 0, Look::Plain));
    for (i, (bearing, miles)) in [(240.0, 3.0), (240.0, 8.0), (262.0, 13.0), (215.0, 14.0), (285.0, 20.0), (200.0, 21.0), (245.0, 25.0)].iter().enumerate() {
        let level = 12 + (7.5 * miles) as u32;
        all.push(aircraft(40 + i, at(*bearing, *miles), bearing + 4.0, 170.0 + 9.0 * miles, level, 1, Look::Departure));
    }
    // The others are anywhere, but at least 3.5 miles from each other. A simple series stands in for chance.
    let mut chance = 7u64;
    let mut next = || {
        chance = chance.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (chance >> 33) as f64 / (1u64 << 31) as f64
    };
    while all.len() < AIRCRAFT - 1 {
        let place = [(82.0 * next() - 41.0) * MILE, (45.0 * next() - 22.5) * MILE];
        let is_free = all.iter().all(|other| (other.place[0] - place[0]).hypot(other.place[1] - place[1]) > 3.5 * MILE);
        if is_free {
            let inbound = place[0].atan2(place[1]).to_degrees() + 180.0;
            let is_passing = next() < 0.4;
            let heading = if is_passing { 360.0 * next() } else { inbound + 30.0 * next() - 15.0 };
            let level = if is_passing { 200 + 10 * (next() * 15.0) as u32 } else { 80 + 10 * (next() * 8.0) as u32 };
            // The higher, the faster.
            let knots = 215.0 + 0.6 * level as f64 + 10.0 * (next() * 3.0).floor();
            let climb = if is_passing { 0 } else { -((next() < 0.6) as i32) };
            all.push(aircraft(60 + all.len(), place, heading, knots, level, climb, Look::Plain));
        }
    }
    all.push(aircraft(50, at(84.0, 21.0), 330.0, 200.0, 40, 0, Look::Chosen));
    all
}

fn targets(traffic: &[Aircraft]) -> Vec<Target<'_>> {
    let mut targets = Vec::new();
    for one in traffic {
        targets.push(Target { place: one.place, velocity: one.velocity, trail: &one.trail, look: one.look, name: &one.name, info: &one.info });
    }
    targets
}

/// The whole radar. If there have to be more strokes, waypoints and airways in dashes fill it up to exactly so many.
fn picture(sheet: &Sheet, letters: Texture, size: (u32, u32), traffic: &[Aircraft], strokes: usize) -> (Vec<Stroke>, Vec<Quad>) {
    // 48 miles from the top to the bottom.
    let view = View::new([0.0, 0.0], 48.0 * MILE / size.1 as f64, size);
    let mut scope = Scope::new(view, sheet, letters);
    let hills = [(150.0, 24.0), (157.0, 17.5), (170.0, 14.5), (182.0, 15.5), (196.0, 13.0), (207.0, 16.5), (216.0, 21.0), (222.0, 27.0), (200.0, 26.0), (175.0, 23.0)];
    let mut corners = Vec::new();
    for (bearing, miles) in hills {
        corners.push(at(bearing, miles));
    }
    scope.high_ground(&corners, "min 6,500 ft");
    let ridge = [(318.0, 21.0), (326.0, 17.0), (337.0, 18.0), (342.0, 22.5), (330.0, 25.5)];
    corners.clear();
    for (bearing, miles) in ridge {
        corners.push(at(bearing, miles));
    }
    scope.high_ground(&corners, "min 4,800 ft");
    scope.rings(&Rings { middle: [0.0, 0.0], step: 5.0 * MILE, count: 8 });
    scope.runway(&Runway { threshold: [0.0, 0.0], end: at(240.0, 1.6) }, 25);

    let targets = targets(traffic);
    // The place on the line that is five miles behind the one before, and the heading that is being given.
    let chosen = traffic[traffic.len() - 1].place;
    let pen = Pen::new(1.5, CHOSEN).dashed(7.0, 5.0);
    let gap = at(60.0, 17.4);
    scope.circle(gap, 0.75 * MILE, Pen::new(1.4, CHOSEN).dashed(4.0, 3.0));
    let turned = [chosen[0] - 5.0 * MILE, chosen[1]];
    scope.line(chosen, turned, pen);
    scope.circle(turned, 0.12 * MILE, Pen::new(4.0, CHOSEN));
    let spots = scope.spots(&targets, &[]);

    let (mut miles, before) = (0.0, scope.stroke_count());
    while strokes > 0 && scope.stroke_count() + 11 * AIRCRAFT < strokes {
        // Lines through the whole window in all directions, which is more than any radar has.
        let middle = at(miles * 47.0, miles % 20.0);
        let [x, y] = way(miles * 31.0);
        let far = 60.0 * MILE;
        let pen = Pen::new(1.0, CENTRELINE).dashed(9.0, 7.0);
        scope.line([middle[0] - far * x, middle[1] - far * y], [middle[0] + far * x, middle[1] + far * y], pen);
        miles += 1.0;
    }
    scope.targets(&targets, &spots);
    scope.note(turned, [-4.0, -10.0], Align::Right, 11.0, "270", CHOSEN);
    scope.note(view.place([0.0, 0.0]), [16.0, 28.0], Align::Left, 11.0, "Approach 40 NM", NOTE);
    let (mut list, quads) = scope.into_parts();
    if strokes > 0 && list.len() > strokes {
        list.drain(before..before + list.len() - strokes);
    }
    (list, quads)
}

/// Far more than any radar needs: each is as long as the window is high, or longer.
fn long_lines() -> Vec<Stroke> {
    let mut lines = Vec::new();
    for i in 0..STROKES {
        let share = i as f32 / STROKES as f32;
        let (x, y) = (SIZE.0 as f32 * share, SIZE.1 as f32 * share);
        let (from, to) = if i % 2 == 0 { ([x, 0.0], [SIZE.0 as f32 - x, SIZE.1 as f32]) } else { ([0.0, y], [SIZE.0 as f32, SIZE.1 as f32 - y]) };
        lines.push(Stroke::new(from, to, 1.5, CENTRELINE));
    }
    lines
}

fn run(shaders: &str, folder: &str, validation: bool) -> Result<(), String> {
    let Letters { width, height, rgba } = canvas::letters();
    let config = Config {
        width: 64,
        height: 64,
        audio_rate: 48000,
        validation,
        headless: true,
        audio: false,
        vsync: false,
        fullscreen: false,
        headset: false,
    };
    let mut backend = Backend::start(&config, "scope lab", shaders).map_err(|error| format!("start: {error:?}"))?;
    let letters = backend.create_texture(width, height, &rgba).map_err(|error| format!("texture: {error:?}"))?;
    let (sheet, traffic) = (Sheet::new(), traffic());

    for size in SIZES {
        let (strokes, quads) = picture(&sheet, letters, size, &traffic, 0);
        let rgba = draw(&mut backend, &strokes, &quads, size)?;
        write(&rgba, size, &format!("{folder}/scope-{}x{}.ppm", size.0, size.1))?;
    }
    let begin = Instant::now();
    let (strokes, quads) = picture(&sheet, letters, SIZE, &traffic, 0);
    println!("{} us of the processor to make the picture and find the places of all labels", begin.elapsed().as_micros());
    time(&mut backend, "nothing", &[], &[])?;
    time(&mut backend, "the picture", &strokes, &quads)?;

    let (strokes, quads) = picture(&sheet, letters, SIZE, &traffic, STROKES);
    if strokes.len() != STROKES {
        return Err(format!("{} strokes and not {STROKES}", strokes.len()));
    }
    let rgba = draw(&mut backend, &strokes, &quads, SIZE)?;
    write(&rgba, SIZE, &format!("{folder}/full.ppm"))?;
    let middle = time(&mut backend, "the full picture", &strokes, &quads)?;
    time(&mut backend, "as many lines through the whole window", &long_lines(), &quads)?;

    let errors = backend.stats().map_err(|error| format!("stats: {error:?}"))?.validation_errors;
    if validation {
        // One on purpose, or else none would say nothing.
        backend.provoke_validation().map_err(|error| format!("validation: {error:?}"))?;
        let after = backend.stats().map_err(|error| format!("stats: {error:?}"))?.validation_errors;
        println!("validation: {errors} errors, and {} after one on purpose", after);
        if after == errors {
            return Err(String::from("validation doesn't watch"));
        }
    }
    if errors > 0 {
        return Err(format!("{errors} validation errors"));
    }
    if middle > MOST_TIME && !validation {
        return Err(format!("the full picture takes more than {MOST_TIME} ns"));
    }
    Ok(())
}

/// The time in the middle of many images, in ns.
fn time(backend: &mut Backend, name: &str, strokes: &[Stroke], quads: &[Quad]) -> Result<u32, String> {
    let mut times = Vec::new();
    // The first ones wake the card up.
    for i in 0..IMAGES + 100 {
        draw(backend, strokes, quads, SIZE)?;
        let stats = backend.stats().map_err(|error| format!("stats: {error:?}"))?;
        if stats.timed_images == 0 {
            return Err(String::from("the graphics card has no clock"));
        }
        if i >= 100 {
            times.push(stats.display_ns);
        }
    }
    times.sort();
    let (middle, slow) = (times[times.len() / 2], times[times.len() * 99 / 100]);
    println!(
        "{name}: {} strokes, {} quads: {} us in the middle of {IMAGES} images, {} us in 1 of 100",
        strokes.len(),
        quads.len(),
        middle as f64 / 1000.0,
        slow as f64 / 1000.0
    );
    Ok(middle)
}

fn draw(backend: &mut Backend, strokes: &[Stroke], quads: &[Quad], size: (u32, u32)) -> Result<Vec<u8>, String> {
    let camera = Camera::blank(GROUND);
    let mut rgba = vec![0; size.0 as usize * size.1 as usize * 4];
    let scene = tb_types::Scene {
        camera: &camera,
        draws: &[],
        lines: &[],
        strokes,
        quads,
        mirror: &Mirror::NONE,
        mirror_draws: &[],
        sides: &[],
        side_draws: &[],
        headset: &Headset::NONE,
    };
    backend.draw_offscreen(size.0, size.1, &scene, &mut rgba).map_err(|error| format!("draw: {error:?}"))?;
    Ok(rgba)
}

fn write(rgba: &[u8], size: (u32, u32), path: &str) -> Result<(), String> {
    let mut bytes = format!("P6\n{} {}\n255\n", size.0, size.1).into_bytes();
    for pixel in rgba.chunks(4) {
        bytes.extend_from_slice(&pixel[..3]);
    }
    std::fs::write(path, &bytes).map_err(|error| format!("{path}: {error}"))
}
