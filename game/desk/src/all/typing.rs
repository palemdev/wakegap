//! The line on which orders are typed: Enter opens it and sends it, and Escape closes it.

use super::{Desk, Wish, KEY_BACKSPACE, KEY_ENTER, KEY_ESCAPE, KEY_OTHER_ENTER};
use canvas::Align;
use pilot::{Called, Mistake, Order};
use scope::{Scope, CHOSEN, NOTE, WARNING};
use shift::Shift;

/// No order needs more letters.
const MOST: usize = 40;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub text: String,
    /// What was wrong with it when it was sent.
    pub mistake: Option<String>,
}

impl Desk {
    /// Whether letters go to the line, so that the program has to ask for them.
    pub fn is_typing(&self) -> bool {
        self.line.is_some()
    }

    pub(super) fn type_letter(&mut self, letter: char) {
        if let Some(line) = &mut self.line {
            if !letter.is_control() && line.text.chars().count() < MOST {
                line.text.push(letter.to_ascii_uppercase());
                line.mistake = None;
            }
        }
    }

    pub(super) fn typing_key(&mut self, scancode: u32, shift: &Shift, wishes: &mut Vec<Wish>) {
        match scancode {
            KEY_ESCAPE => self.line = None,
            KEY_BACKSPACE => {
                if let Some(line) = &mut self.line {
                    line.text.pop();
                    line.mistake = None;
                }
            }
            KEY_ENTER | KEY_OTHER_ENTER => self.send(shift, wishes),
            _ => {}
        }
    }

    /// Speaks all orders of the line, or says what is wrong and keeps it.
    fn send(&mut self, shift: &Shift, wishes: &mut Vec<Wish>) {
        let Some(line) = &self.line else { return };
        let typed = match pilot::read(&line.text) {
            Ok(typed) => typed,
            Err(Mistake::Nothing) => {
                self.line = None;
                return;
            }
            Err(Mistake::NoOrder) => return self.complain(String::from("There is no order after the call sign")),
            Err(Mistake::Unknown(word)) => return self.complain(format!("{word} is no order")),
        };
        let found = match &typed.call {
            Some(called) => shift.called(called),
            None => self.chosen,
        };
        let Some(id) = found else {
            return self.complain(match &typed.call {
                Some(Called { code, number }) => format!("Nobody is called {code}{number}"),
                None => String::from("Begin with a call sign, or choose an aircraft first"),
            });
        };
        self.chosen = Some(id);
        self.flush(wishes);
        for &order in &typed.orders {
            match order {
                Order::Heading { .. } => self.learnt.heading = true,
                Order::Altitude { .. } => self.learnt.height = true,
                Order::Approach => self.learnt.approach = true,
                Order::TakeOff => self.learnt.take_off = true,
                Order::Speed { .. } => {}
            }
            wishes.push(Wish::Say(id, order));
        }
        self.line = None;
    }

    fn complain(&mut self, mistake: String) {
        if let Some(line) = &mut self.line {
            line.mistake = Some(mistake);
        }
    }

    /// At the bottom left. Gives the height that it takes, in units of the design.
    pub(super) fn draw_line(&self, scope: &mut Scope<'_>) -> f64 {
        let Some(line) = &self.line else { return 0.0 };
        let view = *scope.view();
        let (scale, height) = (view.scale(), view.size()[1]);
        let below = match &line.mistake {
            Some(mistake) => (mistake.as_str(), WARNING),
            None => ("L270 or R270 or H270, A40 for 4,000 ft, S180, ILS, GO for take-off. Enter sends it.", NOTE),
        };
        let canvas = scope.canvas();
        let x = (18.0 * scale).round();
        canvas.text(x, (height - 22.0 * scale).round(), Align::Left, 11.0 * scale, below.0, below.1);
        canvas.text(x, (height - 46.0 * scale).round(), Align::Left, 16.0 * scale, &format!("> {}_", line.text), CHOSEN);
        58.0
    }
}
