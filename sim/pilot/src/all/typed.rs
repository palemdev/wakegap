//! Orders as text, such as `MWE308 L270 A40 ILS`.
//!
//! | Text | Order |
//! |---|---|
//! | `H270`, `L270`, `R270` | Heading 270, by the shorter way, to the left or to the right |
//! | `A40` or `A4000` | 4,000 ft. Up to three digits are hundreds of feet. `C` and `D` do the same. |
//! | `S180` | 180 kt |
//! | `ILS` | Cleared for the approach |
//! | `LAND` | Cleared to land |
//! | `AROUND` | Go around |
//! | `LINEUP` | Line up and wait |
//! | `GO` | Cleared for take-off |
//! | `TAXI` | Taxi, or push back |
//! | `HOLD` | Hold position |
//!
//! Who it is for comes first, as `MWE308`, `MWE 308` or `308`. Without it, it is for whoever is chosen.

use super::Order;
use flight::Turn;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Called {
    /// Empty if only the number was given.
    pub code: String,
    pub number: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Typed {
    pub call: Option<Called>,
    /// At least one.
    pub orders: Vec<Order>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Mistake {
    /// There was nothing but blanks.
    Nothing,
    /// A call sign alone.
    NoOrder,
    /// This word means nothing.
    Unknown(String),
}

/// Takes any text.
pub fn read(text: &str) -> Result<Typed, Mistake> {
    let words: Vec<String> = text.split_whitespace().map(|word| word.to_ascii_uppercase()).collect();
    if words.is_empty() {
        return Err(Mistake::Nothing);
    }
    let (call, first) = called(&words);
    let mut orders = Vec::new();
    for word in words.iter().skip(first) {
        match order(word) {
            Some(order) => orders.push(order),
            None => return Err(Mistake::Unknown(word.clone())),
        }
    }
    if orders.is_empty() { Err(Mistake::NoOrder) } else { Ok(Typed { call, orders }) }
}

/// The call sign at the beginning, and how many words it takes.
fn called(words: &[String]) -> (Option<Called>, usize) {
    let Some(first) = words.first() else { return (None, 0) };
    if order(first).is_some() {
        return (None, 0);
    }
    let code: String = first.chars().take_while(|letter| letter.is_ascii_alphabetic()).collect();
    let rest: String = first.chars().skip_while(|letter| letter.is_ascii_alphabetic()).collect();
    // One letter with a number is an order that has a mistake in it.
    if code.chars().count() == 1 {
        return (None, 0);
    }
    if let Some(number) = number(&rest) {
        return (Some(Called { code, number }), 1);
    }
    match words.get(1).and_then(|second| number(second)) {
        Some(number) if rest.is_empty() => (Some(Called { code, number }), 2),
        _ => (None, 0),
    }
}

/// Digits alone, without a sign.
fn number(text: &str) -> Option<u32> {
    if text.is_empty() || !text.chars().all(|digit| digit.is_ascii_digit()) {
        return None;
    }
    text.parse::<u32>().ok()
}

fn order(word: &str) -> Option<Order> {
    match word {
        "ILS" => return Some(Order::Approach),
        "GO" => return Some(Order::TakeOff),
        "LAND" => return Some(Order::Land),
        "AROUND" => return Some(Order::GoAround),
        "LINEUP" => return Some(Order::LineUp),
        "TAXI" => return Some(Order::Taxi),
        "HOLD" => return Some(Order::Hold),
        _ => {}
    }
    let mut letters = word.chars();
    let kind = letters.next()?;
    let rest: String = letters.collect();
    let value = number(&rest)?;
    match kind {
        'H' => Some(Order::Heading { degrees: value, turn: Turn::Shortest }),
        'L' => Some(Order::Heading { degrees: value, turn: Turn::Left }),
        'R' => Some(Order::Heading { degrees: value, turn: Turn::Right }),
        'A' | 'C' | 'D' => Some(Order::Altitude { feet: if rest.chars().count() <= 3 { value * 100 } else { value } }),
        'S' => Some(Order::Speed { knots: value }),
        _ => None,
    }
}
