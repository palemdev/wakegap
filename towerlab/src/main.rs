//! The simulation without a window: it flies aircraft and checks them against what physics and the rules say.
//!
//!     towerlab checks        each physical check with its value and limit
//!     towerlab speed         how long a step takes
//!     towerlab hashes        the state's hash along a fixed scenario, to compare two compilers
//!     towerlab shift         the first shift, played by the scripted controller, with all that is said
//!     towerlab track FILE    a few flights as CSV, for plotting
//!
//! It exits with 1 if a check fails, and with 2 if it can't start.

mod approaches;
mod checks;
mod random;
mod report;
mod scenario;
mod shifts;
mod speed;
mod track;
mod units;

use std::process::ExitCode;

const USAGE: &str = "usage: towerlab checks|speed|hashes|shift|track FILE";

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().collect();
    let is_passed = match words.len() {
        2 if words[1] == "checks" => checks::run(),
        2 if words[1] == "speed" => speed::run(),
        2 if words[1] == "hashes" => scenario::print_hashes(),
        2 if words[1] == "shift" => shifts::run(),
        3 if words[1] == "track" => match track::write(&words[2]) {
            Ok(()) => true,
            Err(error) => {
                eprintln!("{}: {error}", words[2]);
                false
            }
        },
        _ => {
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    if is_passed { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
