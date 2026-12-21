//! The channel's and the mutex's names, the words said on the channel, and the guard on the names.
//!
//! 1.7.17 (start.py) listens on Qt's local server "AutoEQStudio-<USERNAME>", which Qt makes as the named pipe
//! `\\.\pipe\AutoEQStudio-<USERNAME>`, and holds the mutex "AutoEQStudioRunning" while it runs; the new app keeps both
//! (plan 5.3). base::places gives the names: a test copy's channel ends "-test" and 8 hex digits, the test build holds
//! "AutoEQStudioRunning-test". Every call here that reaches Windows takes a `Channel` or a `MutexName`, and while the
//! tests' guard is on, or in a build made for working on the app, only test names can be one: a test copy's, the test
//! build's, or a test's own ("-test-" and 8 or more letters or digits). So nothing a test starts can reach the copy you
//! run, whatever it asks.

use std::hash::{BuildHasher, Hasher, RandomState};
use std::io;

use base::places::Places;

/// The start of every channel of AutoEQ Studio (start.py's SERVER) and of EQ Switcher, before the user's name.
pub const CHANNEL_START: &str = "AutoEQStudio-";
pub const EQ_SWITCHER_START: &str = "EQSwitcher-";
/// The running mutex of AutoEQ Studio, and of its test build.
pub const MUTEX: &str = "AutoEQStudioRunning";
pub const TEST_BUILD_MUTEX: &str = "AutoEQStudioRunning-test";

const OWN_TEST_MARK: &str = "-test-";
const RANDOM_AT_LEAST: usize = 8;

/// The Windows user's name as the channels take it (USERNAME, else "user", as start.py and base::places).
pub fn user() -> String {
    std::env::var("USERNAME").unwrap_or_else(|_| "user".to_owned())
}

/// A one-copy channel's name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Channel(String);

impl Channel {
    /// A channel to listen on or to ask. While real names may not be reached (win::real_allowed), only a test name can
    /// be one; the copy you run's is refused (the guard records it).
    pub fn new(name: &str) -> io::Result<Channel> {
        if name.is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "a channel needs a name"));
        }
        if crate::win::real_allowed() || test_channel(name, &user()) {
            return Ok(Channel(name.to_owned()));
        }
        Err(crate::win::refused(&format!("the one-copy channel of the copy you run, or no test's ({name})")))
    }

    /// The channel of these places (base::places: "AutoEQStudio-<user>", "-test<crc32>" for a test copy).
    pub fn of(places: &Places) -> io::Result<Channel> {
        Channel::new(&places.channel)
    }

    /// EQ Switcher's channel ("EQSwitcher-<USERNAME>"), which Set up asks to quit.
    pub fn eq_switcher() -> io::Result<Channel> {
        Channel::new(&format!("{EQ_SWITCHER_START}{}", user()))
    }

    /// A new channel of a test's own: this user's, with 16 random hex digits.
    pub fn random() -> Channel {
        Channel(format!("{CHANNEL_START}{}{OWN_TEST_MARK}{}", user(), random_hex()))
    }

    /// The same for EQ Switcher's channel.
    pub fn random_eq_switcher() -> Channel {
        Channel(format!("{EQ_SWITCHER_START}{}{OWN_TEST_MARK}{}", user(), random_hex()))
    }

    pub fn name(&self) -> &str {
        &self.0
    }

    /// The pipe Qt makes for a local server's name on Windows ("\\.\pipe\" before the name), with its ending zero.
    pub(crate) fn pipe_path(&self) -> Vec<u16> {
        crate::win::wide(&format!(r"\\.\pipe\{}", self.0))
    }
}

/// Whether `name` is a test channel of `user`: a test copy's ("AutoEQStudio-<user>-test" and 8 hex digits in lower case,
/// as base::places makes it) or a test's own ("AutoEQStudio-<user>-test-" or "EQSwitcher-<user>-test-" and 8 or more
/// letters or digits).
pub fn test_channel(name: &str, user: &str) -> bool {
    let copy = format!("{CHANNEL_START}{user}-test");
    if let Some(hex) = name.strip_prefix(&copy)
        && hex.len() == 8
        && hex.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return true;
    }
    [CHANNEL_START, EQ_SWITCHER_START].iter().any(|start| own_test(name, &format!("{start}{user}{OWN_TEST_MARK}")))
}

/// `prefix` and then 8 or more ASCII letters or digits (so no "\", "Local\" or "Global\" either).
fn own_test(name: &str, prefix: &str) -> bool {
    name.strip_prefix(prefix)
        .is_some_and(|rest| rest.len() >= RANDOM_AT_LEAST && rest.bytes().all(|b| b.is_ascii_alphanumeric()))
}

/// A running mutex's name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MutexName(String);

impl MutexName {
    /// A mutex to hold or ask for. While real names may not be reached, only the test build's or a test's own.
    pub fn new(name: &str) -> io::Result<MutexName> {
        if name.is_empty() {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "a mutex needs a name"));
        }
        if crate::win::real_allowed() || test_mutex(name) {
            return Ok(MutexName(name.to_owned()));
        }
        Err(crate::win::refused(&format!("the running mutex of the copy you run, or no test's ({name})")))
    }

    /// The mutex of these places: none for a test copy.
    pub fn of(places: &Places) -> io::Result<Option<MutexName>> {
        places.mutex.as_deref().map(MutexName::new).transpose()
    }

    /// A new mutex of a test's own.
    pub fn random() -> MutexName {
        MutexName(format!("{TEST_BUILD_MUTEX}-{}", random_hex()))
    }

    pub fn name(&self) -> &str {
        &self.0
    }
}

/// Whether `name` is the test build's mutex or a test's own ("AutoEQStudioRunning-test-" and 8 or more letters or
/// digits). Windows compares mutex names in their case: "AutoEQStudioRunning" is refused, and so is any other case of
/// it.
pub fn test_mutex(name: &str) -> bool {
    name == TEST_BUILD_MUTEX || own_test(name, &format!("{TEST_BUILD_MUTEX}-"))
}

fn random_hex() -> String {
    // (RandomState is seeded at random for each process and differs at each call)
    let mut h = RandomState::new().build_hasher();
    h.write_u32(std::process::id());
    format!("{:016x}", h.finish())
}

/// The two words the channel carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Word {
    /// Another start: show the window in front.
    Show,
    /// The installer (and the restart): quit.
    Quit,
}

impl Word {
    /// What a client sends: the bare word in one write, no line end (start.py: `sock.write(b"show")`).
    pub fn bytes(self) -> &'static [u8] {
        match self {
            Word::Show => b"show",
            Word::Quit => b"quit",
        }
    }
}

/// The most of a message 1.7.17's server reads (start.py's said: `sock.read(16)`).
pub const READ_AT_MOST: usize = 16;

/// What 1.7.17's server makes of a message (start.py's said): its first 16 bytes with white space taken off both
/// ends as Python's bytes.strip() does, then only the whole word "show" or "quit"; anything else is nothing (SH-ST-02).
pub fn heard(message: &[u8]) -> Option<Word> {
    match strip(&message[..message.len().min(READ_AT_MOST)]) {
        b"show" => Some(Word::Show),
        b"quit" => Some(Word::Quit),
        _ => None,
    }
}

/// Python's bytes.strip(): space, \t, \n, \r, \x0b and \x0c (Rust's is_ascii_whitespace leaves \x0b out).
fn strip(b: &[u8]) -> &[u8] {
    let white = |c: &u8| matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c);
    let start = b.iter().position(|c| !white(c)).unwrap_or(b.len());
    let end = b.iter().rposition(|c| !white(c)).map_or(start, |i| i + 1);
    &b[start..end]
}
