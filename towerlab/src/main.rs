//! The simulation without a window: it flies aircraft and checks them against what physics and the rules say.
//!
//!     towerlab checks        each physical check with its value and limit
//!     towerlab speed         how long a step takes
//!     towerlab hashes        the state's hash along a fixed scenario, to compare two compilers
//!     towerlab shift [N SEED]  the first shift, played by the scripted controller, with all that is said, or shift N of
//!                            those that come after it
//!     towerlab shifts        each of those with 20 seeds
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

const USAGE: &str = "usage: towerlab checks|speed|hashes|shift [N SEED]|shifts|track FILE";

fn main() -> ExitCode {
    let words: Vec<String> = std::env::args().collect();
    let is_passed = match words.len() {
        2 if words[1] == "checks" => checks::run(),
        2 if words[1] == "speed" => speed::run(),
        2 if words[1] == "hashes" => scenario::print_hashes(),
        2 if words[1] == "shift" => told(shifts::run(None)),
        4 if words[1] == "shift" => match (words[2].parse(), words[3].parse()) {
            (Ok(number), Ok(seed)) => told(shifts::run(Some((number, seed)))),
            _ => {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
        },
        2 if words[1] == "shifts" => told(shifts::run_all()),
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

/// Whether all passed, and why not if it couldn't even start.
fn told(result: Result<bool, String>) -> bool {
    result.unwrap_or_else(|error| {
        eprintln!("{error}");
        false
    })
}
