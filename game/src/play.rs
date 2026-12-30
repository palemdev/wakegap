//! The window: events in, pictures out, and the shift's time between them.

use super::pages;
use canvas::Sheet;
use desk::{Desk, Wish};
use menu::{Answer, Device, Menu, Page};
use shift::Shift;
use std::io::Write;
use std::time::{Duration, Instant};
use tb_backend::{Backend, Config, Frame};
use tb_types::{Camera, Event, Headset, Mirror, Quad, Scene, Stroke};

/// SDL's number of the key.
const KEY_F11: u32 = 68;
const SIZE: (u32, u32) = (1600, 900);
/// If a picture takes longer than this in seconds, the shift waits for it.
const LONGEST: f64 = 0.1;

pub struct Options {
    pub title: String,
    /// Begins right in the shift.
    pub is_shift: bool,
    pub is_fullscreen: bool,
    /// Ends after so many images.
    pub count: Option<u64>,
}

fn config(headless: bool, fullscreen: bool) -> Config {
    Config {
        width: SIZE.0,
        height: SIZE.1,
        audio_rate: 48_000,
        validation: false,
        headless,
        audio: !headless,
        vsync: !headless,
        fullscreen,
        headset: false,
    }
}

pub struct Table {
    pub menu: Menu,
    pub desk: Desk,
    pub sheet: Sheet,
    /// `None` before the first one.
    pub shift: Option<Shift>,
    /// The page that is open.
    pub page: Option<Page>,
    /// The part of a step that has passed, in seconds.
    rest: f64,
    pub is_open: bool,
}

/// Without `options` there is no window.
pub fn open(options: Option<&Options>, shaders: &str, size: (u32, u32)) -> Result<(Backend, Table), String> {
    let title = options.map_or("Wakegap", |options| options.title.as_str());
    let config = config(options.is_none(), options.is_some_and(|options| options.is_fullscreen));
    let mut backend = Backend::start(&config, title, shaders).map_err(|error| format!("can't start: {error:?}"))?;
    let letters = canvas::letters();
    let texture = backend.create_texture(letters.width, letters.height, &letters.rgba).map_err(|error| format!("no letters: {error:?}"))?;
    let table = Table {
        menu: Menu::new(texture, Device::Mouse),
        desk: Desk::new(texture, size),
        sheet: Sheet::new(),
        shift: None,
        page: Some(pages::start()),
        rest: 0.0,
        is_open: true,
    };
    Ok((backend, table))
}

impl Table {
    pub fn show(&mut self, page: Page) {
        self.page = Some(page);
        self.menu.open(None);
    }

    pub fn begin(&mut self) {
        self.desk.clear();
        self.shift = Some(Shift::first());
        self.page = None;
        self.rest = 0.0;
    }

    pub fn obey(&mut self, wishes: &[Wish]) {
        for wish in wishes {
            match *wish {
                Wish::Say(id, order) => {
                    if let Some(shift) = &mut self.shift {
                        shift.instruct(id, order);
                    }
                }
                Wish::Menu => self.show(pages::paused()),
            }
        }
    }

    fn handle(&mut self, event: &Event) {
        if *event == Event::Quit {
            self.is_open = false;
        }
        let mut wishes = Vec::new();
        self.menu.watch(event);
        if let Some(page) = &self.page {
            let mut answers = Vec::new();
            self.menu.handle(event, page, &mut answers);
            self.answer(&answers);
        } else if let Some(shift) = &self.shift {
            self.desk.handle(event, shift, &mut wishes);
            self.obey(&wishes);
        }
    }

    fn answer(&mut self, answers: &[Answer]) {
        for answer in answers {
            match *answer {
                Answer::Chosen(pages::START) => self.begin(),
                Answer::Chosen(pages::QUIT) => self.is_open = false,
                Answer::Chosen(pages::GO_ON) => self.page = None,
                Answer::Back if self.page.as_ref().is_some_and(|page| page.back.is_some()) => self.page = None,
                _ => {}
            }
        }
    }

    /// `seconds` have passed on the clock.
    pub fn pass(&mut self, seconds: f64) {
        if let Some(page) = &self.page {
            let mut answers = Vec::new();
            self.menu.pass(seconds, page, &mut answers);
            self.answer(&answers);
            return;
        }
        let Some(shift) = &mut self.shift else { return };
        let mut wishes = Vec::new();
        self.desk.pass(seconds, shift, &mut wishes);
        self.rest += seconds.clamp(0.0, LONGEST) * self.desk.pace() as f64;
        while self.rest >= flight::STEP && !shift.is_over() {
            self.rest -= flight::STEP;
            shift.step();
        }
        let is_over = shift.is_over();
        self.obey(&wishes);
        if is_over {
            if let Some(shift) = &self.shift {
                self.show(pages::over(shift));
            }
        }
    }

    pub fn picture(&mut self, size: (u32, u32)) -> (Vec<Stroke>, Vec<Quad>) {
        let (strokes, mut quads) = match &self.shift {
            Some(shift) => self.desk.draw(shift, &self.sheet),
            None => (Vec::new(), Vec::new()),
        };
        if let Some(page) = &self.page {
            quads.extend(self.menu.quads(page, size, 0.0));
        }
        (strokes, quads)
    }
}

pub fn scene<'a>(camera: &'a Camera, strokes: &'a [Stroke], quads: &'a [Quad]) -> Scene<'a> {
    Scene { camera, draws: &[], lines: &[], strokes, quads, mirror: &Mirror::NONE, mirror_draws: &[], sides: &[], side_draws: &[], headset: &Headset::NONE }
}

pub fn play(shaders: &str, options: &Options) -> Result<(), String> {
    let (mut size, count) = (SIZE, options.count);
    let (mut backend, mut table) = open(Some(options), shaders, size)?;
    if options.is_shift {
        table.begin();
    }
    let camera = Camera::blank(scope::GROUND);
    let mut events = Vec::new();
    let (mut last, mut images, mut is_full) = (Instant::now(), 0, false);
    while table.is_open && count.is_none_or(|count| images < count) {
        backend.wait().map_err(|error| format!("can't draw: {error:?}"))?;
        events.clear();
        backend.poll(&mut events).map_err(|error| format!("no events: {error:?}"))?;
        for event in &events {
            match *event {
                Event::Resized { width, height } => {
                    size = (width, height);
                    table.desk.resize(size);
                }
                Event::Fullscreen(is_on) => is_full = is_on,
                Event::Key { scancode: KEY_F11, down: true } => {
                    backend.set_fullscreen(!is_full).map_err(|error| format!("no full screen: {error:?}"))?;
                }
                _ => {}
            }
            table.handle(event);
        }
        let now = Instant::now();
        table.pass(now.duration_since(last).as_secs_f64());
        last = now;
        let (strokes, quads) = table.picture(size);
        match backend.draw(&scene(&camera, &strokes, &quads)).map_err(|error| format!("can't draw: {error:?}"))? {
            Frame::Shown => images += 1,
            // Nobody sees the window, and the call may have returned at once.
            Frame::Skipped => std::thread::sleep(Duration::from_millis(10)),
        }
    }
    if count.is_some() {
        let stats = backend.stats().map_err(|error| format!("no numbers: {error:?}"))?;
        let tick = table.shift.as_ref().map_or(0, |shift| shift.tick);
        let _ = writeln!(std::io::stdout(), "{} images, {} skipped, {} x {}, {tick} ticks", stats.frames, stats.skipped_frames, stats.width, stats.height);
    }
    backend.close().map_err(|error| format!("didn't end well: {error:?}"))
}
