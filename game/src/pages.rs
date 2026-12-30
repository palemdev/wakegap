//! The pages of the menu.

use menu::{Item, Page, Place};
use shift::{Shift, SECOND};

pub const START: u32 = 1;
pub const QUIT: u32 = 2;
pub const GO_ON: u32 = 3;

fn page(title: &str, items: Vec<Item>) -> Page {
    Page {
        title: String::from(title),
        subtitle: String::new(),
        text: String::new(),
        tabs: Vec::new(),
        tab: 0,
        items,
        place: Place::Centre,
        darkness: 0.6,
        is_sudden: false,
        back: None,
        card: Vec::new(),
        has_sign: false,
    }
}

pub fn start() -> Page {
    let shift = Item::button(START, "Start a shift").large();
    Page {
        subtitle: String::from("Air traffic control"),
        text: String::from("Eight aircraft want to land at Moorfeld. Keep them 3 NM or 1,000 ft apart."),
        place: Place::Side,
        darkness: 0.0,
        ..page("Wakegap", vec![shift, Item::button(QUIT, "Quit").quiet()])
    }
}

pub fn paused() -> Page {
    let items = vec![
        Item::button(GO_ON, "Go on").large(),
        Item::heading("Controls"),
        Item::fact("Heading", "Drag from an aircraft"),
        Item::fact("Height", "Wheel over an aircraft"),
        Item::fact("Clear for the ILS", "I"),
        Item::fact("Speed of time", "1 to 4"),
        Item::fact("Pause", "Space"),
        Item::fact("Full screen", "F11"),
        Item::button(START, "Start again").quiet(),
        Item::button(QUIT, "Quit").quiet(),
    ];
    Page { back: Some(String::from("Go on")), ..page("Paused", items) }
}

pub fn over(shift: &Shift) -> Page {
    let is_perfect = shift.landed as usize == shift.planned() && shift.incidents.is_empty();
    let seconds = shift.tick / SECOND;
    let items = vec![
        Item::fact("Landed", &format!("{} of {}", shift.landed, shift.planned())),
        Item::fact("Too close", &format!("{}", shift.incidents.len())),
        Item::fact("Gone around", &format!("{}", shift.gone_around)),
        Item::fact("Left the airspace", &format!("{}", shift.lost)),
        Item::fact("Time", &format!("{}:{:02}", seconds / 60, seconds % 60)),
        Item::button(START, "Play again").large(),
        Item::button(QUIT, "Quit").quiet(),
    ];
    let text = if is_perfect { "All are down, and nobody came too close." } else { "" };
    // The player may still be clicking on the radar.
    Page { text: String::from(text), is_sudden: true, ..page("The shift is over", items) }
}
