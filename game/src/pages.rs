//! The pages of the menu.

use desk::trouble;
use menu::{Item, Page, Place};
use shift::{plan, Incident, Kind, Shift, SECOND, SHIFTS};

pub const QUIT: u32 = 1;
pub const GO_ON: u32 = 2;
/// The same shift from its beginning.
pub const AGAIN: u32 = 3;
/// The page to choose one.
pub const OTHERS: u32 = 4;
/// The first shift, and after it those of `SHIFTS`.
pub const SHIFT: u32 = 100;

/// So many mistakes fit on the report.
const MOST_MISTAKES: usize = 6;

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
    let mut items = vec![Item::button(SHIFT, "First shift").with_help("Eight arrivals, and no wind.")];
    for (i, text) in SHIFTS.iter().enumerate() {
        // The game's own files are right, which a test sees to.
        if let Ok(plan) = plan(text) {
            items.push(Item::button(SHIFT + 1 + i as u32, &plan.name).with_help(&plan.text));
        }
    }
    items.push(Item::button(QUIT, "Quit").quiet());
    Page {
        subtitle: String::from("Air traffic control"),
        text: String::from("Keep all aircraft 3 NM or 1,000 ft apart, and further behind a heavy one."),
        place: Place::Side,
        darkness: 0.0,
        ..page("Wakegap", items)
    }
}

pub fn paused() -> Page {
    let items = vec![
        Item::button(GO_ON, "Go on").large(),
        Item::heading("Controls"),
        Item::fact("Heading", "Drag from an aircraft"),
        Item::fact("Height", "Wheel over an aircraft"),
        Item::fact("Clear for the ILS", "I"),
        Item::fact("Clear for take-off", "T"),
        Item::fact("Type orders", "Enter, then MWE308 L270 A40 S180 ILS"),
        Item::fact("Speed of time", "1 to 4"),
        Item::fact("Pause", "Space"),
        Item::fact("Full screen", "F11"),
        Item::button(AGAIN, "Start again").quiet(),
        Item::button(OTHERS, "Another shift").quiet(),
        Item::button(QUIT, "Quit").quiet(),
    ];
    Page { back: Some(String::from("Go on")), ..page("Paused", items) }
}

pub fn failed(message: &str) -> Page {
    Page { text: String::from(message), ..page("That shift can't start", vec![Item::button(OTHERS, "Another shift"), Item::button(QUIT, "Quit").quiet()]) }
}

fn clock(ticks: u64) -> String {
    let seconds = ticks / SECOND;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

fn count(shift: &Shift, kind: Kind) -> usize {
    shift.incidents.iter().filter(|incident| incident.kind == kind).count()
}

fn mistake(incident: &Incident, end: u64) -> Item {
    let lasted = incident.to.unwrap_or(end).saturating_sub(incident.from);
    let when = if lasted == 0 { clock(incident.from) } else { format!("{} for {} s", clock(incident.from), lasted / SECOND) };
    Item::fact(&trouble(incident), &when)
}

/// What went wrong and how much delay there was, beside the same shift as the scripted controller played it.
pub fn over(shift: &Shift, scripted: &Shift) -> Page {
    let departures = shift.planned_departures();
    let is_perfect = shift.incidents.is_empty() && shift.lost == 0;
    let mut items = vec![Item::fact("Landed", &format!("{} of {}", shift.landed, shift.planned() - departures))];
    if departures > 0 {
        items.push(Item::fact("Out by their gates", &format!("{} of {departures}", shift.departed)));
    }
    // Whoever sends all of them away must not beat the computer with that.
    let delay = if shift.lost > 0 { String::from("not counted") } else { clock(shift.mean_delay() * SECOND) };
    items.push(Item::fact("Mean delay", &format!("{delay} (the computer: {})", clock(scripted.mean_delay() * SECOND))));
    let numbers = [
        ("Too close", count(shift, Kind::Near)),
        ("In a wake", count(shift, Kind::Wake)),
        ("Too low", count(shift, Kind::Ground)),
        ("Gone around", shift.gone_around as usize),
        ("Left the wrong way", shift.lost as usize),
    ];
    for (name, number) in numbers {
        if number > 0 {
            items.push(Item::fact(name, &format!("{number}")));
        }
    }
    items.push(Item::fact("Time", &clock(shift.tick)));
    if !shift.incidents.is_empty() {
        items.push(Item::heading("What went wrong"));
        for incident in shift.incidents.iter().take(MOST_MISTAKES) {
            items.push(mistake(incident, shift.tick));
        }
        if shift.incidents.len() > MOST_MISTAKES {
            items.push(Item::text(&format!("And {} more.", shift.incidents.len() - MOST_MISTAKES)));
        }
    }
    items.push(Item::button(AGAIN, "The same shift again").large());
    items.push(Item::button(OTHERS, "Another shift"));
    items.push(Item::button(QUIT, "Quit").quiet());
    let text = if is_perfect { "Nothing went wrong." } else { "" };
    // The player may still be clicking on the radar.
    Page { text: String::from(text), is_sudden: true, ..page("The shift is over", items) }
}
