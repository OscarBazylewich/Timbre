//! AutoEQ Studio's own files of Make an EQ. It replaces app\eq\inputs.py, history.py, listening.py, bring_over.py,
//! rigs.py's record of where files came from (sources(), record_source, forget_source) and exports.clean_filters,
//! and the History key the page made (ui\eq_page_history.py's filters_fingerprint):
//!
//! - `inputs`: your targets and measurements (the Targets and Measurements folders): the lists, the one in use, the
//!   device's name read from the files' names, files added under names Windows accepts (a different file of a name
//!   is never replaced: the new set is numbered as one device), removed (tried again while a file is in use for a
//!   moment) and moved between the two folders.
//! - `history`: past EQs in data\eq\history.json: cleaned, added (the same EQ again updates its entry), at most 1,000
//!   (the oldest unsaved go first), removed, put back by Undo; its key from the run and the filters.
//! - `listening`: your EQs to compare in data\eq\listen.json: one list per IEM or headphone, 12 EQs each, 300 lists.
//! - `sources`: data\eq\sources.json, which database each of your files came from (for its rig).
//! - `bring_over`: AutoEQ Local's files brought over once, at Make an EQ's first opening.
//! - `filters`: a filter as the page or a file sends it, checked (the words of each refusal).
//!
//! Every file is written through base in 1.7.17's exact bytes (Python-style JSON; CRLF line ends where Python's text
//! files had them), so 1.7.17 reads what this app writes and the other way round. What 1.7.17 keeps as a Python dict
//! (an entry of History, an EQ to compare, a record) is a base::pyjson Value here, its keys in 1.7.17's order and its
//! numbers as they came (20 stays 20, 20.0 stays 20.0).

pub mod bring_over;
pub mod filters;
pub mod history;
pub mod inputs;
pub mod listening;
mod locks;
mod py;
pub mod sources;

use std::fmt;
use std::io;
use std::sync::Arc;

use base::clock::Clock;
use base::places::Places;

pub use history::History;
pub use inputs::{Inputs, Kind};
pub use listening::Listening;
pub use sources::Sources;

/// Why something of yours couldn't be done.
#[derive(Debug)]
pub enum StoreError {
    /// The app's own words, as 1.7.17 says them ("EQ has no name", "Filter 2: Q (0) must be between 0.03 and 27").
    Words(String),
    /// A number of a hand-edited file too large for any float (what Python raised as OverflowError, with its words).
    TooLarge,
    /// A file that couldn't be read or written (another program has it open, the disk refused), in Python's words, the
    /// file named, as 1.7.17 said it: "[WinError 5] Access is denied: 'C:\\…\\history.json'" (base::words::worded).
    Io(io::Error),
}

/// Python's words for an integer too large for a float.
pub const TOO_LARGE: &str = "int too large to convert to float";

impl StoreError {
    pub(crate) fn words(w: impl Into<String>) -> StoreError {
        StoreError::Words(w.into())
    }
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Words(w) => f.write_str(w),
            StoreError::TooLarge => f.write_str(TOO_LARGE),
            StoreError::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for StoreError {}

impl From<io::Error> for StoreError {
    fn from(e: io::Error) -> StoreError {
        StoreError::Io(e)
    }
}

/// Every file of this part, at the places worked out at start.
pub struct Store {
    pub inputs: Inputs,
    pub history: History,
    pub listening: Listening,
    pub sources: Sources,
}

impl Store {
    pub fn new(places: &Places, clock: Arc<dyn Clock>) -> Store {
        Store {
            inputs: Inputs::of(places),
            history: History::of(places, clock.clone()),
            listening: Listening::of(places, clock),
            sources: Sources::of(places),
        }
    }
}
