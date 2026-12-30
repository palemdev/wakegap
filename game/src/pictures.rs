//! Pictures of the program at fixed moments, for a person or a test to look at. The scripted controller plays up to there.

use super::pages;
use super::play::{open, scene, Table};
use controller::Controller;
use flight::{Phase, WakeCategory};
use pilot::Order;
use shift::{Craft, SECOND};
use tb_types::Event;

const SIZE: (u32, u32) = (1920, 1080);

/// A shift after so many seconds, or at its end.
fn run(table: &mut Table, number: usize, seconds: u64, is_guided: bool) {
    table.begin(number, 7);
    let mut controller = Controller::new();
    let Some(shift) = &mut table.shift else { return };
    // Without a controller, it ends as soon as two are too close, and 8 s later the radar shows it.
    let mut until = seconds * SECOND;
    let is_to_the_end = number > 0;
    while shift.tick < until && !shift.is_over() {
        if !is_guided && !is_to_the_end && !shift.incidents.is_empty() {
            until = until.min(shift.incidents[0].from + 8 * SECOND);
        }
        if is_guided {
            for (id, order) in controller.think(shift) {
                shift.instruct(id, order);
            }
        }
        // Departures have to go, or that shift would never end. All others get the same height, which is a bad idea.
        if !is_guided && is_to_the_end {
            let mut orders = Vec::new();
            for craft in &shift.craft {
                if craft.is_waiting() && !craft.told().is_released {
                    orders.push((craft.id, Order::TakeOff));
                } else if craft.told().feet > 5_000 {
                    orders.push((craft.id, Order::Altitude { feet: 5_000 }));
                }
            }
            for (id, order) in orders {
                shift.instruct(id, order);
            }
        }
        shift.step();
        table.desk.watch(shift);
        // The radar has to see all of it for its trails.
        let mut wishes = Vec::new();
        table.desk.pass(0.0, shift, &mut wishes);
    }
}

/// Until two are on final one after the other, while somebody waits to take off.
fn on_final(table: &mut Table) {
    table.begin(3, 7);
    let mut controller = Controller::new();
    let Some(shift) = &mut table.shift else { return };
    while !shift.is_over() && (shift.gaps().is_empty() || !shift.craft.iter().any(|craft| craft.is_waiting())) {
        for (id, order) in controller.think(shift) {
            shift.instruct(id, order);
        }
        shift.step();
        table.desk.pass(0.0, shift, &mut Vec::new());
    }
}

/// Nobody says anything until the first warning.
fn soon(table: &mut Table) {
    table.begin(0, 7);
    let Some(shift) = &mut table.shift else { return };
    while table.desk.looming().is_empty() && !shift.is_over() {
        shift.step();
        table.desk.pass(0.0, shift, &mut Vec::new());
    }
}

/// A press on the aircraft that stands lowest in the list, and the pointer moved away from it.
fn drag(table: &mut Table) {
    let Some(shift) = &table.shift else { return };
    table.desk.draw(shift, &table.sheet);
    let Some(from) = shift.craft.last().and_then(|craft| table.desk.pixel_of(craft.id)) else { return };
    let from = [from[0] as i32, from[1] as i32];
    let mut wishes = Vec::new();
    table.desk.handle(&Event::MouseButton { button: 1, down: true, at: from }, shift, &mut wishes);
    table.desk.handle(&Event::MouseMove { x: 0.0, y: 0.0, at: [from[0] - 130, from[1] + 90] }, shift, &mut wishes);
}

/// Out of the tower after so many seconds, or as soon after that as there is an aircraft like that, which the binoculars then
/// follow, nearer by so many notches of the wheel.
fn outside(table: &mut Table, seconds: u64, is_wanted: fn(&Craft) -> bool, notches: f64) {
    run(table, 3, seconds, true);
    table.desk.look_outside(true);
    let mut controller = Controller::new();
    let Some(shift) = &mut table.shift else { return };
    if notches <= 0.0 {
        return;
    }
    while !shift.is_over() && !shift.craft.iter().any(is_wanted) {
        for (id, order) in controller.think(shift) {
            shift.instruct(id, order);
        }
        shift.step();
        table.desk.watch(shift);
    }
    let Some(craft) = shift.craft.iter().find(|craft| is_wanted(craft)) else { return };
    table.desk.choose(craft.id);
    table.desk.follow(shift);
    table.desk.handle(&Event::MouseWheel { x: 0.0, y: notches as f32 }, shift, &mut Vec::new());
    for _ in 0..100 {
        table.desk.pass(0.05, shift, &mut Vec::new());
    }
}

/// In the shift with the tower, as soon after so many seconds as somebody waits for this order, who is then chosen.
fn duty(table: &mut Table, seconds: u64, order: Order, is_outside: bool) {
    run(table, 4, seconds, true);
    let mut controller = Controller::new();
    let Some(shift) = &mut table.shift else { return };
    let mut waits = 0;
    while !shift.is_over() && waits < SECOND / 2 {
        for (id, order) in controller.think(shift) {
            shift.instruct(id, order);
        }
        shift.step();
        table.desk.watch(shift);
        table.desk.pass(0.0, shift, &mut Vec::new());
        waits += shift.craft.iter().any(|craft| craft.waits_for() == Some(order)) as u64;
    }
    let chosen = shift.craft.iter().find(|craft| craft.waits_for() == Some(order)).map(|craft| craft.id);
    table.desk.look_outside(is_outside);
    if is_outside {
        // Along the apron, or towards the beginning of the runway.
        look_at(table, if order == Order::Taxi { [3000, 100] } else { [-700, 0] }, 0.0);
    }
    if let Some(id) = chosen {
        table.desk.choose(id);
    }
}

/// Out of the tower in one of the shifts with weather, after so many seconds.
fn weather(table: &mut Table, number: usize, seconds: u64, by: [i32; 2], notches: f32) {
    run(table, number, seconds, true);
    table.desk.look_outside(true);
    look_at(table, by, notches);
}

/// Somebody lands on the wet runway at night, near by.
fn touchdown(table: &mut Table) {
    run(table, 5, 1500, true);
    table.desk.look_outside(true);
    let mut controller = Controller::new();
    let Some(shift) = &mut table.shift else { return };
    while !shift.is_over() && !shift.craft.iter().any(|craft| matches!(craft.flight.aircraft.phase, Phase::Flare(_))) {
        for (id, order) in controller.think(shift) {
            shift.instruct(id, order);
        }
        shift.step();
        table.desk.watch(shift);
    }
    let Some(craft) = shift.craft.iter().find(|craft| matches!(craft.flight.aircraft.phase, Phase::Flare(_))) else { return };
    table.desk.choose(craft.id);
    table.desk.follow(shift);
    table.desk.handle(&Event::MouseWheel { x: 0.0, y: 7.0 }, shift, &mut Vec::new());
    for _ in 0..100 {
        table.desk.pass(0.05, shift, &mut Vec::new());
    }
}

/// Drags the view by so many pixels, and turns the wheel.
fn look_at(table: &mut Table, by: [i32; 2], notches: f32) {
    let Some(shift) = &table.shift else { return };
    let (from, to) = ([700, 500], [700 - by[0], 500 - by[1]]);
    for event in [
        Event::MouseButton { button: 1, down: true, at: from },
        Event::MouseMove { x: 0.0, y: 0.0, at: to },
        Event::MouseButton { button: 1, down: false, at: to },
        Event::MouseWheel { x: 0.0, y: notches },
    ] {
        table.desk.handle(&event, shift, &mut Vec::new());
    }
}

/// Chooses the last departure of the list.
fn choose(table: &mut Table) {
    let Some(shift) = &table.shift else { return };
    let Some(craft) = shift.craft.iter().rev().find(|craft| craft.gate.is_some()) else { return };
    let text = format!("{}{} S250", craft.call.code, craft.call.number);
    write(table, &text);
}

/// Types a line, and sends it.
fn write(table: &mut Table, text: &str) {
    let Some(shift) = &table.shift else { return };
    let mut wishes = Vec::new();
    let enter = Event::Key { scancode: 40, down: true };
    table.desk.handle(&enter, shift, &mut wishes);
    for letter in text.chars() {
        table.desk.handle(&Event::Typed(letter), shift, &mut wishes);
    }
    table.desk.handle(&enter, shift, &mut wishes);
}

pub fn picture(shaders: &str, path: &str, what: &str) -> Result<(), String> {
    let (mut backend, mut table) = open(None, shaders, SIZE)?;
    match what {
        "start" | "parade" => {}
        "shift" => run(&mut table, 0, 700, true),
        "both" => {
            run(&mut table, 2, 1000, true);
            choose(&mut table);
        }
        "typing" => {
            run(&mut table, 1, 900, true);
            write(&mut table, "FLK999 L270 A40");
        }
        "drag" => {
            run(&mut table, 0, 480, true);
            drag(&mut table);
        }
        "final" => on_final(&mut table),
        "soon" => soon(&mut table),
        // Nobody says anything, so they meet over the airport.
        "close" => run(&mut table, 0, 7200, false),
        "paused" => {
            run(&mut table, 0, 480, true);
            table.show(pages::paused(&table.results));
        }
        "over" => {
            run(&mut table, 2, 7200, true);
            table.pass(0.0);
        }
        "tower" => outside(&mut table, 1500, |_| false, 0.0),
        "landing" => outside(&mut table, 1200, |craft| matches!(craft.flight.aircraft.phase, Phase::Flare(_)), 12.0),
        "apron" => {
            outside(&mut table, 2000, |_| false, 0.0);
            look_at(&mut table, [3000, 100], 1.0);
        }
        "near" => {
            let is_light = |craft: &Craft| craft.flight.performance.wake == WakeCategory::Light && matches!(craft.flight.aircraft.phase, Phase::Flare(_));
            outside(&mut table, 600, is_light, 18.0);
        }
        "hills" => {
            outside(&mut table, 900, |_| false, 0.0);
            look_at(&mut table, [950, -60], 0.0);
        }
        "ground" => duty(&mut table, 1200, Order::Taxi, true),
        "queue" => duty(&mut table, 1300, Order::TakeOff, true),
        "land" => duty(&mut table, 900, Order::Land, false),
        "dusk" => weather(&mut table, 5, 420, [0, 0], 0.0),
        "night" => weather(&mut table, 5, 1500, [-200, 0], 0.0),
        "rain" => weather(&mut table, 5, 2280, [3000, 100], 0.0),
        "fog" => weather(&mut table, 6, 1320, [-200, 0], 0.0),
        "dawn" => weather(&mut table, 6, 3000, [2800, 100], 0.0),
        "beam" => touchdown(&mut table),
        "report" => {
            run(&mut table, 2, 7200, false);
            table.pass(0.0);
        }
        _ => return Err(format!("there is no picture {what}")),
    }
    let (strokes, quads) = if what == "parade" { Default::default() } else { table.picture(SIZE) };
    let (camera, draws) = match what {
        "parade" => {
            let airport = shift::moorfeld().map_err(|error| format!("moorfeld.airport, {error}"))?;
            tower::parade(&airport, &table.meshes, SIZE)
        }
        _ => table.world(),
    };
    let mut rgba = vec![0; SIZE.0 as usize * SIZE.1 as usize * 4];
    backend
        .draw_offscreen(SIZE.0, SIZE.1, &scene(&camera, &draws, &strokes, &quads), &mut rgba)
        .map_err(|error| format!("can't draw: {error:?}"))?;
    let mut bytes = format!("P6\n{} {}\n255\n", SIZE.0, SIZE.1).into_bytes();
    for pixel in rgba.chunks(4) {
        bytes.extend_from_slice(&pixel[..3]);
    }
    std::fs::write(path, &bytes).map_err(|error| format!("{path}: {error}"))
}
