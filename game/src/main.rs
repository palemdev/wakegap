//! Wakegap: opens the window and shows the start page.
//!
//!   game SHADERS                    the window
//!   game SHADERS --frames N         the same for N images, and then a line of numbers, for tests
//!   game SHADERS --picture FILE     one image as a PPM file, without a window

use menu::{Answer, Device, Item, Menu, Page, Place};
use std::io::Write;
use std::process::ExitCode;
use std::time::{Duration, Instant};
use tb_backend::{Backend, Config, Frame};
use tb_types::{Camera, Event, Headset, Mirror, Quad, Scene};

const SIZE: (u32, u32) = (1920, 1080);
/// The night of a radar room, in linear colours.
const GROUND: [f32; 4] = [0.004, 0.008, 0.011, 1.0];
const QUIT: u32 = 2;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let words: Vec<&str> = args.iter().skip(1).map(|word| word.as_str()).collect();
    let done = match words.as_slice() {
        [shaders] => play(shaders, None),
        [shaders, "--frames", count] => match count.parse::<u64>() {
            Ok(count) => play(shaders, Some(count)),
            Err(_) => Err(format!("{count} isn't a number of images")),
        },
        [shaders, "--picture", path] => picture(shaders, path),
        _ => Err(String::from("usage: game SHADERS [--frames N | --picture FILE]")),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            // Nobody may be reading, and that is no reason to panic.
            let _ = writeln!(std::io::stderr(), "wakegap: {message}");
            ExitCode::FAILURE
        }
    }
}

fn config(headless: bool) -> Config {
    Config {
        width: 1280,
        height: 720,
        audio_rate: 48_000,
        validation: false,
        headless,
        audio: !headless,
        vsync: !headless,
        fullscreen: false,
        headset: false,
    }
}

fn open(headless: bool, shaders: &str) -> Result<(Backend, Menu), String> {
    let mut backend = Backend::start(&config(headless), "Wakegap", shaders).map_err(|error| format!("can't start: {error:?}"))?;
    let letters = canvas::letters();
    let texture = backend.create_texture(letters.width, letters.height, &letters.rgba).map_err(|error| format!("no letters: {error:?}"))?;
    Ok((backend, Menu::new(texture, Device::Mouse)))
}

fn start_page() -> Page {
    let mut shift = Item::button(1, "Start a shift").large();
    shift.why_not = Some(String::from("There is no airport yet."));
    Page {
        title: String::from("Wakegap"),
        subtitle: String::from("Air traffic control"),
        text: String::new(),
        tabs: Vec::new(),
        tab: 0,
        items: vec![shift, Item::button(QUIT, "Quit").quiet()],
        place: Place::Side,
        darkness: 0.0,
        is_sudden: false,
        back: None,
        card: Vec::new(),
        has_sign: false,
    }
}

fn scene<'a>(camera: &'a Camera, quads: &'a [Quad]) -> Scene<'a> {
    Scene { camera, draws: &[], lines: &[], strokes: &[], quads, mirror: &Mirror::NONE, mirror_draws: &[], sides: &[], side_draws: &[], headset: &Headset::NONE }
}

fn play(shaders: &str, count: Option<u64>) -> Result<(), String> {
    let (mut backend, mut menu) = open(false, shaders)?;
    let (camera, page) = (Camera::blank(GROUND), start_page());
    let mut size = (1280, 720);
    let (mut events, mut answers) = (Vec::new(), Vec::new());
    let (mut last, mut images) = (Instant::now(), 0);
    let mut is_open = true;
    while is_open && count.is_none_or(|count| images < count) {
        backend.wait().map_err(|error| format!("can't draw: {error:?}"))?;
        events.clear();
        backend.poll(&mut events).map_err(|error| format!("no events: {error:?}"))?;
        for event in &events {
            match *event {
                Event::Quit => is_open = false,
                Event::Resized { width, height } => size = (width, height),
                _ => {}
            }
            menu.watch(event);
            menu.handle(event, &page, &mut answers);
        }
        let now = Instant::now();
        menu.pass(now.duration_since(last).as_secs_f64(), &page, &mut answers);
        last = now;
        for answer in answers.drain(..) {
            if answer == Answer::Chosen(QUIT) {
                is_open = false;
            }
        }
        let quads = menu.quads(&page, size, 0.0);
        match backend.draw(&scene(&camera, &quads)).map_err(|error| format!("can't draw: {error:?}"))? {
            Frame::Shown => images += 1,
            // Nobody sees the window, and the call may have returned at once.
            Frame::Skipped => std::thread::sleep(Duration::from_millis(10)),
        }
    }
    if count.is_some() {
        let stats = backend.stats().map_err(|error| format!("no numbers: {error:?}"))?;
        let _ = writeln!(std::io::stdout(), "{} images, {} skipped, {} x {}", stats.frames, stats.skipped_frames, stats.width, stats.height);
    }
    backend.close().map_err(|error| format!("didn't end well: {error:?}"))
}

fn picture(shaders: &str, path: &str) -> Result<(), String> {
    let (mut backend, mut menu) = open(true, shaders)?;
    let quads = menu.quads(&start_page(), SIZE, 0.0);
    let mut rgba = vec![0; SIZE.0 as usize * SIZE.1 as usize * 4];
    backend.draw_offscreen(SIZE.0, SIZE.1, &scene(&Camera::blank(GROUND), &quads), &mut rgba).map_err(|error| format!("can't draw: {error:?}"))?;
    let mut bytes = format!("P6\n{} {}\n255\n", SIZE.0, SIZE.1).into_bytes();
    for pixel in rgba.chunks(4) {
        bytes.extend_from_slice(&pixel[..3]);
    }
    std::fs::write(path, &bytes).map_err(|error| format!("{path}: {error}"))
}
