//! The window: events in, pictures out, and the shift's time between them.

use super::pages;
use super::saves::Saves;
use super::sound::{read_voices, Sound};
use canvas::Sheet;
use controller::Controller;
use desk::{Desk, Wish};
use menu::{Answer, Device, Menu, Page};
use results::{Result as Outcome, Results};
use shift::{Id, Shift, SECOND, SHIFTS};
use sounds::Ear;
use std::io::Write;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tb_backend::{Backend, Config, Frame};
use tb_types::{Camera, Draw, Event, Headset, Images, Mesh, Mirror, Quad, Scene, Stroke};

/// SDL's number of the key.
const KEY_F11: u32 = 68;
const SIZE: (u32, u32) = (1600, 900);
/// If a picture takes longer than this in seconds, the shift waits for it.
const LONGEST: f64 = 0.1;
/// The scripted controller solves every shift with these seeds, from 1 on, as `towerlab shifts` checks.
const SEEDS: u64 = 20;
/// It gives up after two hours.
const LONGEST_SHIFT: u64 = 7200 * SECOND;

pub struct Options {
    pub title: String,
    /// Begins right in this shift. 0 is the first one, and those of `SHIFTS` come after it.
    pub shift: Option<usize>,
    /// For its timetable. Without one, the clock chooses.
    pub seed: Option<u64>,
    /// The computer plays for so many seconds.
    pub after: u64,
    /// Out of the tower at first.
    pub is_outside: bool,
    pub is_fullscreen: bool,
    /// The folder for results and settings, if not the user's own one.
    pub data: Option<String>,
    /// The file with the pilots' voices, if not the one beside the shaders.
    pub voices: Option<String>,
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
    pub results: Results,
    /// They aren't in the file yet.
    is_unsaved: bool,
    /// The shift's name.
    name: String,
    /// The player has played all of it.
    is_whole: bool,
    ear: Ear,
    /// What the loudspeaker hasn't got yet.
    sounds: Vec<sounds::Sound>,
    /// Those of `tower::shapes`.
    pub meshes: Vec<Option<Mesh>>,
}

/// Without `options` there is no window.
pub fn open(options: Option<&Options>, shaders: &str, size: (u32, u32)) -> Result<(Backend, Table), String> {
    let title = options.map_or("Wakegap", |options| options.title.as_str());
    let config = config(options.is_none(), options.is_some_and(|options| options.is_fullscreen));
    let mut backend = Backend::start(&config, title, shaders).map_err(|error| format!("can't start: {error:?}"))?;
    let letters = canvas::letters();
    let texture = backend.create_texture(letters.width, letters.height, &letters.rgba).map_err(|error| format!("no letters: {error:?}"))?;
    // All shifts are at this airport.
    let airport = shift::moorfeld().map_err(|error| format!("the airport: {error}"))?;
    let mut meshes = Vec::new();
    for shape in tower::shapes(&airport) {
        // The backend takes no empty one.
        let mesh = if shape.indices.is_empty() { None } else { Some(backend.create_mesh(&shape.vertices, &shape.indices)) };
        meshes.push(mesh.transpose().map_err(|error| format!("no airport: {error:?}"))?);
    }
    // Without it the apron is dark at night, and all else is as before.
    let pools = tower::pools(&airport);
    match backend.set_images(Images::Pools, pools.side, 1, &pools.bytes) {
        Ok(()) | Err(tb_backend::Error::Limit | tb_backend::Error::Graphics) => {}
        Err(error) => return Err(format!("no light on the apron: {error:?}")),
    }
    let results = Results::read("", &[]);
    let table = Table {
        menu: Menu::new(texture, Device::Mouse),
        desk: Desk::new(texture, size, &airport),
        sheet: Sheet::new(),
        shift: None,
        page: Some(pages::start(&results)),
        rest: 0.0,
        is_open: true,
        results,
        is_unsaved: false,
        name: String::new(),
        is_whole: true,
        ear: Ear::default(),
        sounds: Vec::new(),
        meshes,
    };
    Ok((backend, table))
}

impl Table {
    pub fn show(&mut self, page: Page) {
        self.page = Some(page);
        self.menu.open(None);
    }

    /// Begins a shift by its number, with a seed for its timetable.
    pub fn begin(&mut self, number: usize, seed: u64) {
        self.name = pages::names().get(number).cloned().unwrap_or_default();
        match number.checked_sub(1) {
            None => self.begin_with(Shift::first()),
            Some(i) => match Shift::load(i, seed) {
                Ok(shift) => self.begin_with(shift),
                Err(message) => self.show(pages::failed(&message)),
            },
        }
    }

    fn begin_with(&mut self, shift: Shift) {
        self.desk.clear(&shift.airport);
        self.shift = Some(shift);
        self.ear = Ear::default();
        self.is_whole = true;
        self.sounds = vec![sounds::Sound::Hush];
        self.page = None;
        self.rest = 0.0;
    }

    /// The scripted controller plays for so many seconds, or to the end of the shift.
    pub fn skip(&mut self, seconds: u64) {
        let Some(shift) = &mut self.shift else { return };
        let mut controller = Controller::new();
        let end = seconds.saturating_mul(SECOND).min(LONGEST_SHIFT);
        while shift.tick < end && !shift.is_over() {
            for (id, order) in controller.think(shift) {
                shift.instruct(id, order);
            }
            shift.step();
            self.desk.watch(shift);
            // The radar has to see all of it for its trails.
            self.desk.pass(0.0, shift, &mut Vec::new());
            self.is_whole = false;
        }
        // All of that was said long ago.
        self.ear.hear(shift, &[], 0.0);
    }

    pub fn obey(&mut self, wishes: &[Wish]) {
        for wish in wishes {
            match *wish {
                Wish::Say(id, order) => {
                    if let Some(shift) = &mut self.shift {
                        shift.instruct(id, order);
                    }
                }
                Wish::Menu => self.show(pages::paused(&self.results)),
                Wish::Sound => self.switch_sound(),
            }
        }
    }

    fn switch_sound(&mut self) {
        self.results.has_sound = !self.results.has_sound;
        self.is_unsaved = true;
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
                Answer::Chosen(pages::AGAIN) => {
                    if let Some(shift) = &self.shift {
                        self.begin_with(shift.again());
                    }
                }
                Answer::Chosen(pages::OTHERS) => {
                    self.shift = None;
                    self.show(pages::start(&self.results));
                }
                Answer::Chosen(id) if id >= pages::SHIFT => self.begin((id - pages::SHIFT) as usize, any_seed()),
                Answer::Chosen(pages::SOUND) => {
                    self.switch_sound();
                    // The same page, so whatever is chosen on it stays so.
                    self.page = Some(if self.shift.is_some() { pages::paused(&self.results) } else { pages::start(&self.results) });
                }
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
            self.desk.watch(shift);
        }
        self.desk.set_share(self.rest / flight::STEP);
        let is_over = shift.is_over();
        if self.desk.pace() > 0 {
            let looming: Vec<(Id, Id)> = self.desk.looming().iter().map(|looming| looming.between).collect();
            self.sounds.extend(self.ear.hear(shift, &looming, seconds));
        }
        self.obey(&wishes);
        if is_over {
            if let Some(shift) = &self.shift {
                let scripted = scripted(shift);
                let is_best = self.is_whole && self.results.add(&self.name, Outcome::of(shift, &scripted));
                self.is_unsaved = self.is_unsaved || is_best;
                let page = pages::over(shift, &scripted, is_best);
                self.show(page);
            }
        }
    }

    /// What is behind strokes and quads.
    pub fn world(&self) -> (Camera, Vec<Draw>) {
        self.shift.as_ref().and_then(|_| self.desk.world(&self.meshes)).unwrap_or_else(|| (Camera::blank(scope::GROUND), Vec::new()))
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

/// One of those that are known to be solvable, by the clock.
fn any_seed() -> u64 {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_nanos() as u64);
    1 + (nanos / 1000) % SEEDS
}

/// The same shift, played by the scripted controller. It takes some hundredths of a second.
fn scripted(shift: &Shift) -> Shift {
    let (mut shift, mut controller) = (shift.again(), Controller::new());
    while !shift.is_over() && shift.tick < LONGEST_SHIFT {
        for (id, order) in controller.think(&shift) {
            shift.instruct(id, order);
        }
        shift.step();
    }
    shift
}

pub fn scene<'a>(camera: &'a Camera, draws: &'a [Draw], strokes: &'a [Stroke], quads: &'a [Quad]) -> Scene<'a> {
    Scene { camera, draws, lines: &[], strokes, quads, mirror: &Mirror::NONE, mirror_draws: &[], sides: &[], side_draws: &[], headset: &Headset::NONE }
}

pub fn play(shaders: &str, options: &Options) -> Result<(), String> {
    let (mut size, count) = (SIZE, options.count);
    let (mut backend, mut table) = open(Some(options), shaders, size)?;
    // A test must not touch what the player has reached.
    let saves = Saves::open(options.data.clone(), options.count.is_none());
    table.results = saves.read(&pages::names());
    table.page = Some(pages::start(&table.results));
    let mut sound = Sound::new(read_voices(options.voices.as_deref(), shaders));
    if let Some(number) = options.shift {
        if number > SHIFTS.len() {
            return Err(format!("there is no shift {number}, only 0 to {}", SHIFTS.len()));
        }
        table.begin(number, options.seed.unwrap_or_else(any_seed));
        table.skip(options.after);
    }
    table.desk.look_outside(options.is_outside);
    let mut is_typing = false;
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
        let wants_letters = table.page.is_none() && table.desk.is_typing();
        if wants_letters != is_typing {
            is_typing = wants_letters;
            backend.set_typing(is_typing).map_err(|error| format!("no typing: {error:?}"))?;
        }
        let now = Instant::now();
        let seconds = now.duration_since(last).as_secs_f64();
        table.pass(seconds);
        let heard = std::mem::take(&mut table.sounds);
        let runway = table.shift.as_ref().map_or("", |shift| shift.airport.runway_name.as_str());
        sound.feed(&mut backend, &heard, runway, table.results.has_sound, seconds);
        if table.is_unsaved {
            table.is_unsaved = false;
            saves.write(&table.results);
        }
        last = now;
        let (strokes, quads) = table.picture(size);
        let (camera, draws) = table.world();
        match backend.draw(&scene(&camera, &draws, &strokes, &quads)).map_err(|error| format!("can't draw: {error:?}"))? {
            Frame::Shown => images += 1,
            // Nobody sees the window, and the call may have returned at once.
            Frame::Skipped => std::thread::sleep(Duration::from_millis(10)),
        }
    }
    saves.finish();
    if count.is_some() {
        let stats = backend.stats().map_err(|error| format!("no numbers: {error:?}"))?;
        let tick = table.shift.as_ref().map_or(0, |shift| shift.tick);
        let _ = writeln!(std::io::stdout(), "{} images, {} skipped, {} x {}, {tick} ticks", stats.frames, stats.skipped_frames, stats.width, stats.height);
    }
    backend.close().map_err(|error| format!("didn't end well: {error:?}"))
}
