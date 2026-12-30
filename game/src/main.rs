//! Wakegap: opens the window, and runs the menu and the shift in it.
//!
//!   game SHADERS [OPTION]...             the window
//!       --shift N                        begin right in this shift, without the start page. 0 is the first one.
//!       --seed N                         the timetable of that shift. Without it, the clock chooses.
//!       --after SECONDS                  the computer plays that shift up to there. It counts for no rating then.
//!       --tower                          look out of the tower at first
//!       --fullscreen                     cover the screen
//!       --name TITLE                     the window's title
//!       --data FOLDER                    keep results and settings there, instead of in the user's own folder for data
//!       --voices FILE                    the pilots' voices. Without it, `pilots.voices` beside the folder SHADERS.
//!       --frames N                       end after N images with a line of numbers, for tests. Keeps nothing without --data.
//!   game SHADERS --picture FILE [WHAT]   one image as a PPM file, without a window. WHAT is `start`, `shift`, `both`,
//!                                        `typing`, `drag`, `final`, `soon`, `close`, `paused`, `over`, `report`, `tower`,
//!                                        `landing`, `apron`, `hills`, `near`, `ground`, `queue`, `land`, `parade`,
//!                                        `dusk`, `night`, `rain`, `beam`, `fog` or `dawn`

mod pages;
mod pictures;
mod play;
mod saves;
mod sound;

use play::Options;
use std::io::Write;
use std::process::ExitCode;

const USAGE: &str = "usage: game SHADERS [--shift N] [--seed N] [--after SECONDS] [--tower] [--fullscreen] [--name TITLE] [--data FOLDER] [--voices FILE] [--frames N], or game SHADERS --picture FILE [WHAT]";

fn read(words: &[&str]) -> Result<Options, String> {
    let mut options = Options { title: String::from("Wakegap"), shift: None, seed: None, after: 0, is_outside: false, is_fullscreen: false, data: None, voices: None, count: None };
    let mut rest = words;
    loop {
        rest = match rest {
            [] => return Ok(options),
            ["--shift", number, rest @ ..] => {
                options.shift = Some(number.parse::<usize>().map_err(|_| format!("{number} isn't the number of a shift"))?);
                rest
            }
            ["--seed", seed, rest @ ..] => {
                options.seed = Some(seed.parse::<u64>().map_err(|_| format!("{seed} isn't a seed"))?);
                rest
            }
            ["--after", seconds, rest @ ..] => {
                options.after = seconds.parse::<u64>().map_err(|_| format!("{seconds} isn't a number of seconds"))?;
                rest
            }
            ["--tower", rest @ ..] => {
                options.is_outside = true;
                rest
            }
            ["--fullscreen", rest @ ..] => {
                options.is_fullscreen = true;
                rest
            }
            ["--name", title, rest @ ..] => {
                options.title = String::from(*title);
                rest
            }
            ["--data", folder, rest @ ..] => {
                options.data = Some(String::from(*folder));
                rest
            }
            ["--voices", file, rest @ ..] => {
                options.voices = Some(String::from(*file));
                rest
            }
            ["--frames", count, rest @ ..] => {
                options.count = Some(count.parse::<u64>().map_err(|_| format!("{count} isn't a number of images"))?);
                rest
            }
            _ => return Err(String::from(USAGE)),
        };
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let words: Vec<&str> = args.iter().skip(1).map(|word| word.as_str()).collect();
    let done = match words.as_slice() {
        [shaders, "--picture", path] => pictures::picture(shaders, path, "start"),
        [shaders, "--picture", path, what] => pictures::picture(shaders, path, what),
        [shaders, options @ ..] => read(options).and_then(|options| play::play(shaders, &options)),
        [] => Err(String::from(USAGE)),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            // Nobody may be reading, and that is no reason to panic.
            let _ = writeln!(std::io::stderr(), "wakegap: {message}");
            ExitCode::FAILURE
        }
    }
}
