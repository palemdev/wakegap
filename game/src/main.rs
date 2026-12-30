//! Wakegap: opens the window, and runs the menu and the shift in it.
//!
//!   game SHADERS [OPTION]...             the window
//!       --go                             begin right in the shift, without the start page
//!       --fullscreen                     cover the screen
//!       --name TITLE                     the window's title
//!       --frames N                       end after N images with a line of numbers, for tests
//!   game SHADERS --picture FILE [WHAT]   one image as a PPM file, without a window. WHAT is `start`, `shift`, `drag`,
//!                                        `close`, `paused` or `over`

mod pages;
mod pictures;
mod play;

use play::Options;
use std::io::Write;
use std::process::ExitCode;

const USAGE: &str = "usage: game SHADERS [--go] [--fullscreen] [--name TITLE] [--frames N], or game SHADERS --picture FILE [WHAT]";

fn read(words: &[&str]) -> Result<Options, String> {
    let mut options = Options { title: String::from("Wakegap"), is_shift: false, is_fullscreen: false, count: None };
    let mut rest = words;
    loop {
        rest = match rest {
            [] => return Ok(options),
            ["--go", rest @ ..] => {
                options.is_shift = true;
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
