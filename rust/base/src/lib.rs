//! AutoEQ Studio's base, the crate every other part builds on. It replaces app\paths.py, app\eq\paths.py,
//! app\textfile.py and start.py's log:
//!
//! - `places`: where every folder and file is (installed, run from its folder, the test build, the AUTOEQSTUDIO_*
//!   stand-ins), worked out once at start.
//! - `files`: reading text the way Windows programs write it, and every write of the app, in one step (a temporary
//!   file put on the disk, then renamed), so a crash or a power cut leaves the old file or the new one, never half.
//! - `pyjson`: JSON exactly as the app's Python wrote and read it, so 1.7.17 and this app read each other's files.
//! - `log`: app.log, each line with its time.
//! - `clock`: the local time, and a fixed one for tests.
//! - `words`: lengths, case folding, natural order and sentences as the Python app counted and joined them, a text
//!   as Python's repr() writes it, an OSError's words as Python said them, and Python's \s and \w for patterns.
//! - `ntpath`: Windows paths taken apart and joined as Python's ntpath did (drive and root, the last name, the folder,
//!   normpath, the extension, join).
//! - `guard`: the tests' write guard: a write outside the test folders is refused and fails its test. Every write is
//!   refused until the program says what it is: a program calls `guard::start()` first thing (the guard is then off,
//!   or on in a test copy), and testkit turns it on in each test binary.
//! - `text_reader`: what the tracer asks of Windows' text reader (winsys answers it).

pub mod clock;
pub mod files;
pub mod guard;
pub mod log;
pub mod ntpath;
pub mod places;
mod printable;
pub mod pyjson;
pub mod text_reader;
mod unicode;
pub mod words;
