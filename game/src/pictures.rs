//! Pictures of the program at fixed moments, for a person or a test to look at. The scripted controller plays up to there.

use super::pages;
use super::play::{open, scene, Table};
use controller::Controller;
use pilot::Order;
use shift::SECOND;
use tb_types::{Camera, Event};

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
        "start" => {}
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
        "report" => {
            run(&mut table, 2, 7200, false);
            table.pass(0.0);
        }
        _ => return Err(format!("there is no picture {what}")),
    }
    let (strokes, quads) = table.picture(SIZE);
    let mut rgba = vec![0; SIZE.0 as usize * SIZE.1 as usize * 4];
    backend
        .draw_offscreen(SIZE.0, SIZE.1, &scene(&Camera::blank(scope::GROUND), &strokes, &quads), &mut rgba)
        .map_err(|error| format!("can't draw: {error:?}"))?;
    let mut bytes = format!("P6\n{} {}\n255\n", SIZE.0, SIZE.1).into_bytes();
    for pixel in rgba.chunks(4) {
        bytes.extend_from_slice(&pixel[..3]);
    }
    std::fs::write(path, &bytes).map_err(|error| format!("{path}: {error}"))
}
