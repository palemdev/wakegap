//! Pictures of the program at fixed moments, for a person or a test to look at. The scripted controller plays up to there.

use super::pages;
use super::play::{open, scene, Table};
use controller::Controller;
use shift::SECOND;
use tb_types::{Camera, Event};

const SIZE: (u32, u32) = (1920, 1080);

/// The shift after so many seconds, or at its end.
fn run(table: &mut Table, seconds: u64, is_guided: bool) {
    table.begin();
    let mut controller = Controller::new();
    let Some(shift) = &mut table.shift else { return };
    // Without a controller, it ends as soon as two are too close, and 8 s later the radar shows it.
    let mut until = seconds * SECOND;
    while shift.tick < until && !shift.is_over() {
        if !is_guided && !shift.incidents.is_empty() {
            until = until.min(shift.incidents[0].from + 8 * SECOND);
        }
        if is_guided {
            for (id, order) in controller.think(shift) {
                shift.instruct(id, order);
            }
        }
        shift.step();
        // The radar has to see all of it for its trails.
        let mut wishes = Vec::new();
        table.desk.pass(0.0, shift, &mut wishes);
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

pub fn picture(shaders: &str, path: &str, what: &str) -> Result<(), String> {
    let (mut backend, mut table) = open(None, shaders, SIZE)?;
    match what {
        "start" => {}
        "shift" => run(&mut table, 700, true),
        "drag" => {
            run(&mut table, 480, true);
            drag(&mut table);
        }
        // Nobody says anything, so they meet over the airport.
        "close" => run(&mut table, 7200, false),
        "paused" => {
            run(&mut table, 480, true);
            table.show(pages::paused());
        }
        "over" => {
            run(&mut table, 7200, true);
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
