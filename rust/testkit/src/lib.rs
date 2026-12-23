//! Timbre's test kit (what tests\conftest.py and tests\helpers did for the Python app), for the tests of every
//! crate (a dev-dependency only):
//!
//! - `session()`: one temporary folder per test binary, %TEMP%\aeq-rust-tests-…, with a stand-in home (Documents,
//!   Downloads, AppData), a stand-in Equalizer APO folder with the self-test's three files byte for byte, EQ
//!   Switcher's stand-in settings place, and on first ask the studio (the samples, the sample target and device,
//!   the small database lists). Its folders reach code as values (`Session::env`, `Session::places`), never as the
//!   process's own variables: tests run side by side in threads. Making it turns the write guard on; until then
//!   base refuses every write, so a test that writes starts with `checks()` or `session()`. A test process that
//!   another test starts gets the folders its parent names in AUTOEQSTUDIO_TEST_ROOTS (inside a session's folder).
//! - `checks()`: plain-words checks; a failed one doesn't stop its test, which fails at its end listing every failed
//!   check and anything the write guard refused (in a thread it started too). A test without checks has no end to
//!   fail at: a write of it that the guard refuses stops it there and then, and a refusal no test said makes the
//!   test binary fail at its end.
//! - `power_cut` and `saved_under_cut`: a save made to fail just before its rename (base::files::fault).
//! - `time_factor`, `seconds`, `max_workers`: AUTOEQSTUDIO_TIME_FACTOR (a timed check's limits multiplied, 3 with
//!   several agents, 4 on GitHub; a value that can't be one stops the test, saying what to set) and
//!   AUTOEQSTUDIO_MAX_WORKERS (thread pools' size, 2 by default).
//! - `fixture`: a crate's recorded fixtures, read once per test binary.
//! - `clock_at`: a fixed clock; `TruthReader`: a stand-in text reader that knows a picture's true words.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use base::clock::{FixedClock, Moment};
use base::pyjson::{self, Value};
use base::text_reader::{ReadError, TextReader, Word};

mod checks;
mod cut;
mod session;

pub use checks::{Checks, checks, short};
pub use cut::{Cut, other_drive, power_cut, saved_under_cut, snapshot};
pub use session::{
    KEEP_VAR, KEPT, NO_OWNER_AFTER, PREFIX, Session, StandIns, mark_kept, owner_line, session, sweep_stale,
};

/// The stand-in Equalizer APO folder's files, byte for byte as tests\helpers\apo.py has them.
pub mod apo {
    /// An EQ file: a pre-amp and three filters, one of them off (CRLF, as Notepad saves).
    pub const EARPODS: &[u8] = b"Preamp: -26.7 dB\r\nFilter 1: ON LSC Fc 105 Hz Gain 9.0 dB Q 0.70\r\nFilter 2: ON PK Fc 2000 Hz Gain -2 dB Q 1\r\nFilter 3: OFF PK Fc 5000 Hz Gain 1 dB Q 2\r\n";
    /// config.txt (UTF-8 with a byte-order mark, CRLF): Samson.txt's Include turned off, EarPods.txt's on.
    pub const CONFIG: &[u8] = b"\xef\xbb\xbf# Include: Samson.txt\r\nInclude: EarPods.txt\r\n";

    /// An EQ file saved as Notepad's "Unicode" (UTF-16 with its mark) with a decimal comma.
    pub fn samson() -> Vec<u8> {
        let mut out = vec![0xFF, 0xFE];
        for unit in "Preamp: -3,3 dB\nFilter: ON PK Fc 60 Hz Gain 3 dB Q 0.7\n".encode_utf16() {
            out.extend_from_slice(&unit.to_le_bytes());
        }
        out
    }
}

/// The project's own folder (the one holding rust\), in the worktree the tests run from.
pub fn project() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..")
}

/// The samples shipped with the app.
pub fn samples() -> PathBuf {
    project().join("samples")
}

/// The sample target and device the EQ tests use, by name (never "whatever is in Measurements").
pub const SAMPLE_TARGET: &str = "Diffuse field 5128 -1dB per octave (AutoEq).csv";
pub const SAMPLE_DEVICE: &str = "Truthear GATe - B&K 5128, 10 seatings";

/// The variable that multiplies every timed check's limit.
pub const TIME_FACTOR_VAR: &str = "AUTOEQSTUDIO_TIME_FACTOR";
/// The largest time factor taken: a larger one makes a limit no limit at all, and seconds() can't count a time that
/// large.
pub const TIME_FACTOR_MAX: f64 = 1000.0;

/// AUTOEQSTUDIO_TIME_FACTOR: what a timed check's limit is multiplied by (1 alone; more on a busy PC or GitHub). A value
/// that can't be one stops the test with words saying what to set (`factor_of`).
pub fn time_factor() -> f64 {
    match std::env::var(TIME_FACTOR_VAR) {
        Ok(value) => factor_of(&value).unwrap_or_else(|words| panic!("{words}")),
        Err(_) => 1.0,
    }
}

/// The time factor a value of AUTOEQSTUDIO_TIME_FACTOR gives: 1 for an empty one, the number for one from 1 to 1000, 1
/// for one between 0 and 1. Anything else (inf, nan, 0, a negative number, past 1000, words) can't multiply a time
/// limit: Err with words saying what to set instead.
pub fn factor_of(value: &str) -> Result<f64, String> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(1.0);
    }
    match value.parse::<f64>() {
        Ok(f) if f > 0.0 && f <= TIME_FACTOR_MAX => Ok(f.max(1.0)),
        _ => Err(format!(
            "{TIME_FACTOR_VAR} is \"{value}\", which can't multiply a time limit: set it to a number from 1 to 1000 \
             (3 with several agents at once, 4 as on GitHub), or leave it out for 1"
        )),
    }
}

/// A timed check's limit: these seconds times the time factor.
pub fn seconds(s: f64) -> Duration {
    Duration::from_secs_f64(s * time_factor())
}

/// AUTOEQSTUDIO_MAX_WORKERS: the size of a thread pool in tests (2 unless set), so test threads times pool threads
/// don't flood the PC.
pub fn max_workers() -> usize {
    std::env::var("AUTOEQSTUDIO_MAX_WORKERS")
        .ok()
        .and_then(|v| v.trim().parse::<usize>().ok())
        .filter(|n| *n >= 1)
        .unwrap_or(2)
}

/// A clock fixed at this local date and time, for what a test stores (its seconds since 1970 counted as if the
/// time were UTC: tests compare the stamps, never the time zone).
pub fn clock_at(year: i32, month: u32, day: u32, hour: u32, minute: u32, second: u32) -> Arc<FixedClock> {
    // (days from 1970-01-01 to the date, by the proleptic Gregorian calendar's rule)
    let (y, m) = if month <= 2 { (i64::from(year) - 1, month + 9) } else { (i64::from(year), month - 3) };
    let era = y.div_euclid(400);
    let year_of_era = y - era * 400;
    let day_of_year = (153 * i64::from(m) + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    let days = era * 146_097 + day_of_era - 719_468;
    let unix = days * 86_400 + i64::from(hour * 3600 + minute * 60 + second);
    Arc::new(FixedClock(Moment { unix: unix as f64, year, month, day, hour, minute, second }))
}

/// A stand-in for Windows' text reader that knows the true words of a picture (the look-alikes' truth): it answers
/// them for any picture, or "unavailable" when it has none (as a PC without a text reader language).
pub struct TruthReader(pub Option<Vec<Word>>);

impl TextReader for TruthReader {
    fn words(&self, _rgb: &[u8], _width: u32, _height: u32) -> Result<Vec<Word>, ReadError> {
        self.0.clone().ok_or_else(|| ReadError::Unavailable("Windows OCR unavailable (a stand-in)".to_owned()))
    }
}

/// The app's name in what 1.7.17 recorded ("AutoEQ Studio") as the app is called now, in its words and in its folders'
/// and files' names (in any case). A backup's own id keeps the old name (backup::BACKUP_OF), and so does an EQ
/// file's text in the recorded backups.
pub fn renamed(recorded: &str) -> String {
    const ID: [&str; 3] = ["# made in AutoEQ Studio", r#""app":"AutoEQ Studio""#, r#"\"app\": \"AutoEQ Studio\""#];
    let kept = |t: String, from: &str, to: &str| {
        ID.iter().fold(t, |t, id| t.replace(&id.replace("AutoEQ Studio", from), &id.replace("AutoEQ Studio", to)))
    };
    let text = kept(recorded.to_owned(), "AutoEQ Studio", "\u{0}")
        .replace("an AutoEQ Studio", "a Timbre")
        .replace("AutoEQ Studio", "Timbre")
        .replace("autoeq studio", "timbre")
        .replace("AUTOEQ STUDIO", "TIMBRE");
    kept(text, "\u{0}", "AutoEQ Studio")
}

/// A recorded fixture file (JSON as the recorders write it) under the app's new name, read once per test binary and
/// kept.
pub fn fixture(path: &Path) -> &'static Value {
    read_once(path, true)
}

/// The same under the name that 1.7.17 had, for a recording with the name in a hash or in a file's encoded bytes.
pub fn fixture_as_recorded(path: &Path) -> &'static Value {
    read_once(path, false)
}

fn read_once(path: &Path, rename: bool) -> &'static Value {
    static READ: OnceLock<Mutex<HashMap<(PathBuf, bool), &'static Value>>> = OnceLock::new();
    let mut read = READ.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    if let Some(v) = read.get(&(path.to_path_buf(), rename)) {
        return v;
    }
    let text = base::files::read(path).unwrap_or_else(|e| panic!("the fixture {}: {e}", path.display()));
    let value = pyjson::loads(&if rename { renamed(&text) } else { text })
        .unwrap_or_else(|e| panic!("the fixture {}: {e}", path.display()));
    let kept: &'static Value = Box::leak(Box::new(value));
    read.insert((path.to_path_buf(), rename), kept);
    kept
}
