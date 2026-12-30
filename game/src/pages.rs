//! The pages of the menu.

use desk::trouble;
use menu::{Item, Page, Place};
use results::{Result as Outcome, Results, MOST};
use shift::{plan, Incident, Kind, Shift, SECOND, SHIFTS};

pub const QUIT: u32 = 1;
pub const GO_ON: u32 = 2;
/// The same shift from its beginning.
pub const AGAIN: u32 = 3;
/// The page to choose one.
pub const OTHERS: u32 = 4;
pub const SOUND: u32 = 5;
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

/// The shifts' names, from the first one on.
pub fn names() -> Vec<String> {
    let mut names = vec![String::from("First shift")];
    // One that can't be read still has its place.
    names.extend(SHIFTS.iter().map(|text| plan(text).map_or(String::new(), |plan| plan.name)));
    names
}

fn best(results: &Results, name: &str) -> String {
    results.best(name).map_or(String::new(), |best| format!("{} of {MOST}", best.rating))
}

fn sound(results: &Results) -> Item {
    Item::button(SOUND, "Sound").with_state(if results.has_sound { "On" } else { "Off" }).quiet()
}

pub fn start(results: &Results) -> Page {
    let first = Item::button(SHIFT, "First shift").with_help("Eight arrivals, and no wind.");
    let mut items = vec![first.with_state(&best(results, "First shift"))];
    for (i, text) in SHIFTS.iter().enumerate() {
        // The game's own files are right, which a test sees to.
        if let Ok(plan) = plan(text) {
            items.push(Item::button(SHIFT + 1 + i as u32, &plan.name).with_help(&plan.text).with_state(&best(results, &plan.name)));
        }
    }
    items.push(sound(results));
    items.push(Item::button(QUIT, "Quit").quiet());
    Page {
        subtitle: String::from("Air traffic control"),
        text: String::from("Keep all aircraft 3 NM or 1,000 ft apart, and further behind a heavy one."),
        place: Place::Side,
        darkness: 0.0,
        ..page("Wakegap", items)
    }
}

pub fn paused(results: &Results) -> Page {
    let items = vec![
        Item::button(GO_ON, "Go on").large(),
        Item::heading("Controls"),
        Item::fact("Heading", "Drag from an aircraft"),
        Item::fact("Height", "Wheel over an aircraft"),
        Item::fact("Clear for the ILS", "I"),
        Item::fact("Clear for take-off", "T"),
        Item::fact("Clear to land, go around", "L and A"),
        Item::fact("Line up and wait", "U"),
        Item::fact("Taxi, hold", "G and H"),
        Item::fact("Next one that waits for you", "N"),
        Item::fact("Type orders", "Enter, then MWE308 L270 A40 S180 ILS"),
        Item::fact("Tower or radar", "V"),
        Item::fact("Speed of time", "1 to 4"),
        Item::fact("Pause", "Space"),
        Item::fact("Sound on or off", "M"),
        Item::fact("Full screen", "F11"),
        sound(results),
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

/// What went wrong and how much delay there was, beside the same shift as the scripted controller played it. `is_best` if no result so far was better.
pub fn over(shift: &Shift, scripted: &Shift, is_best: bool) -> Page {
    let departures = shift.planned_departures();
    let outcome = Outcome::of(shift, scripted);
    let rating = format!("{} of {MOST}{}", outcome.rating, if is_best { ", your best so far" } else { "" });
    let mut items = vec![Item::fact("Rating", &rating), Item::fact("Landed", &format!("{} of {}", shift.landed, shift.planned() - departures))];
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
        ("Runway given twice", count(shift, Kind::Runway)),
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
    let text = match outcome.rating {
        0 => "For 1 of 3, nobody may leave the wrong way.",
        1 => "For 2 of 3, nothing may go wrong and nobody go around.",
        2 => "Nothing went wrong. For 3 of 3, be as quick as the computer.",
        _ => "Nothing went wrong, and you were as quick as the computer.",
    };
    // The player may still be clicking on the radar.
    Page { text: String::from(text), is_sudden: true, ..page("The shift is over", items) }
}
