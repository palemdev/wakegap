//! What is said, in words.

use pilot::{Order, Reason, Refusal, Word};
use shift::{CallSign, Incident, Kind, Looming, Said, Shift, Voice};

/// 4,000 rather than 4000.
pub fn thousands(number: u32) -> String {
    if number < 1000 { format!("{number}") } else { format!("{},{:03}", number / 1000, number % 1000) }
}

fn name(call: &CallSign) -> String {
    format!("{} {}", call.spoken, call.number)
}

/// One call as a sentence. `runway` is the runway's name.
pub fn phrase(said: &Said, runway: &str) -> String {
    let name = name(&said.call);
    match said.voice {
        Voice::Controller(order) => {
            let what = match order {
                Order::Heading { degrees, turn: flight::Turn::Left } => format!("turn left heading {degrees:03}"),
                Order::Heading { degrees, turn: flight::Turn::Right } => format!("turn right heading {degrees:03}"),
                Order::Heading { degrees, .. } => format!("fly heading {degrees:03}"),
                Order::Altitude { feet } if feet < said.feet => format!("descend to {} ft", thousands(feet)),
                Order::Altitude { feet } => format!("climb to {} ft", thousands(feet)),
                Order::Speed { knots } => format!("speed {knots} kt"),
                Order::Approach => format!("cleared ILS approach runway {runway}"),
                Order::TakeOff => format!("runway {runway}, cleared for take-off"),
            };
            format!("{name}, {what}.")
        }
        Voice::Pilot(word) => match word {
            Word::CheckIn { feet } => format!("Hello, {name} at {} ft.", thousands(feet)),
            Word::Does(Order::Heading { degrees, .. }) => format!("Heading {degrees:03}, {name}."),
            Word::Does(Order::Altitude { feet }) => format!("{} ft, {name}.", thousands(feet)),
            Word::Does(Order::Speed { knots }) => format!("Speed {knots}, {name}."),
            Word::Does(Order::Approach) => format!("Cleared ILS {runway}, {name}."),
            Word::Does(Order::TakeOff) => format!("Cleared for take-off {runway}, {name}."),
            Word::Ready => format!("{name}, ready at runway {runway}."),
            Word::Airborne { feet } => format!("{name}, airborne, climbing to {} ft.", thousands(feet)),
            Word::Refuses(_, refusal) => format!("Unable, {}, {name}.", why(refusal)),
            Word::Established => format!("{name}, established ILS {runway}."),
            Word::GoesAround(Reason::TooHigh) => format!("{name}, going around, we're too high."),
            Word::GoesAround(Reason::RunwayOccupied) => format!("{name}, going around, the runway is occupied."),
        },
    }
}

/// What went wrong, in a few words.
pub fn trouble(incident: &Incident) -> String {
    let (one, other) = incident.calls;
    match incident.kind {
        Kind::Near => format!("Too close: {}{} and {}{}", one.code, one.number, other.code, other.number),
        Kind::Wake => format!("In the wake: {}{} and {}{}", one.code, one.number, other.code, other.number),
        Kind::Ground => format!("Too low: {}{}", one.code, one.number),
    }
}

/// What will go wrong. `None` if one of them is gone by now.
pub fn warning(looming: &Looming, shift: &Shift) -> Option<String> {
    let (one, other) = (shift.find(looming.between.0)?.call, shift.find(looming.between.1)?.call);
    let (one, other) = (format!("{}{}", one.code, one.number), format!("{}{}", other.code, other.number));
    Some(match looming.kind {
        Kind::Near => format!("Too close in {} s: {one} and {other}", looming.seconds),
        Kind::Wake => format!("In the wake in {} s: {one} and {other}", looming.seconds),
        Kind::Ground => format!("Too low in {} s: {one}", looming.seconds),
    })
}

fn why(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::NoSuchHeading => "there is no such heading",
        Refusal::TooLow => "that is too low",
        Refusal::TooHigh => "that is too high",
        Refusal::TooSlow => "that is too slow for us",
        Refusal::TooFast => "that is too fast for us",
        Refusal::OnGlidePath => "we're on the glide path",
        Refusal::Landing => "we're landing",
        Refusal::NotFlying => "we're on the ground",
        Refusal::NotWaiting => "we're not waiting at the runway",
    }
}
