//! The file with the best results and the settings. The game goes on without it.

use results::Results;
use std::io::Write;
use std::time::{Duration, Instant};
use store::{Answer, Kind, Problem, Store};

const KIND: Kind = Kind { ending: ".txt", most_bytes: 65_536 };
const NAME: &str = "results";
/// For the disk. After that, the game begins without the file, and leaves it alone.
const LONGEST: Duration = Duration::from_secs(2);

pub struct Saves {
    store: Store,
    /// Whether what is there was read, so that a file that couldn't be isn't lost.
    may_write: std::cell::Cell<bool>,
}

/// Where programs keep the user's data. The standard says to ignore a path that isn't absolute.
fn own_folder() -> Option<String> {
    match std::env::var("XDG_DATA_HOME") {
        Ok(folder) if folder.starts_with('/') => Some(format!("{folder}/wakegap")),
        _ => std::env::var("HOME").ok().map(|home| format!("{home}/.local/share/wakegap")),
    }
}

fn complain(message: &str) {
    // Nobody may be reading, and that is no reason to panic.
    let _ = writeln!(std::io::stderr(), "wakegap: {message}");
}

impl Saves {
    /// In a folder that was given, or in the user's own one if that is allowed, or else nowhere.
    pub fn open(folder: Option<String>, may_be_own: bool) -> Saves {
        let folder = folder.or_else(|| if may_be_own { own_folder() } else { None });
        Saves { store: Store::new(folder), may_write: std::cell::Cell::new(false) }
    }

    pub fn read(&self, names: &[String]) -> Results {
        let mut text = String::new();
        if self.store.has_folder() {
            let (ticket, began) = (self.store.read(&KIND, NAME), Instant::now());
            let outcome = loop {
                if let Some(outcome) = ticket.take() {
                    break outcome;
                }
                if began.elapsed() > LONGEST {
                    break Err(Problem::Busy);
                }
                std::thread::sleep(Duration::from_millis(1));
            };
            match outcome {
                Ok(Answer::Bytes(bytes)) => match String::from_utf8(bytes) {
                    Ok(read) => {
                        text = read;
                        self.may_write.set(true);
                    }
                    Err(_) => complain("the file with the results isn't text, so nothing is saved"),
                },
                Err(Problem::Missing) => self.may_write.set(true),
                other => complain(&format!("can't read the results, so nothing is saved: {other:?}")),
            }
        }
        Results::read(&text, names)
    }

    pub fn write(&self, results: &Results) {
        if self.may_write.get() {
            self.store.write(&KIND, NAME, results.write().into_bytes());
        }
    }

    /// Waits for what is still being written.
    pub fn finish(self) {
        if self.store.has_folder() && !self.store.finish(LONGEST) {
            complain("the results may not be saved");
        }
    }
}
