//! The channel's and the mutex's names, the words said on the channel, and the spike's guard.
//!
//! 1.7.17 (start.py) listens on Qt's local server "AutoEQStudio-<USERNAME>", which Qt makes as the named pipe
//! `\\.\pipe\AutoEQStudio-<USERNAME>`, and holds the mutex "AutoEQStudioRunning" while it runs. Its test copies add
//! "-test" and 8 hex digits to the channel and hold no mutex; its test build holds "AutoEQStudioRunning-test".
//! The owner's 1.7.17 runs on this PC, so this spike reaches Windows only through a `Channel` or a `MutexName`, and
//! those are made only from test names: "AutoEQStudio-<USERNAME>-test-<8 or more letters or digits>" and
//! "AutoEQStudioRunning-test-<8 or more letters or digits>". No name of 1.7.17's has that form (its test suffix has no
//! dash after "test"), so nothing here can reach the owner's copy, whatever a test or a command line asks.

use std::hash::{BuildHasher, Hasher, RandomState};
use std::io;

const TEST_MARK: &str = "-test-";
const RANDOM_AT_LEAST: usize = 8;
/// The mutex of 1.7.17 and of its test build: never held or asked for by this spike.
pub const REAL_MUTEXES: [&str; 2] = ["AutoEQStudioRunning", "AutoEQStudioRunning-test"];

/// The Windows user's name as 1.7.17 takes it for the channel (start.py: USERNAME, else "user").
pub fn user() -> String {
    std::env::var("USERNAME").unwrap_or_else(|_| "user".to_owned())
}

/// 1.7.17's channel for this user (start.py's SERVER of the installed copy): only ever refused here.
pub fn real_channel() -> String {
    format!("AutoEQStudio-{}", user())
}

/// A one-copy channel's name; only a test name can be one (see above).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Channel(String);

impl Channel {
    pub fn new(name: &str) -> io::Result<Self> {
        let real = real_channel();
        test_name(name, &format!("{real}{TEST_MARK}"), &[real.as_str()]).map(|()| Self(name.to_owned()))
    }

    /// A new test channel: this user's, with 16 random hex digits.
    pub fn random() -> Self {
        Self(format!("{}{TEST_MARK}{}", real_channel(), random_hex()))
    }

    pub fn name(&self) -> &str {
        &self.0
    }

    /// The pipe Qt makes for a local server's name on Windows ("\\.\pipe\" before the name), with its ending zero.
    pub fn pipe_path(&self) -> Vec<u16> {
        crate::win::wide(&format!(r"\\.\pipe\{}", self.0))
    }
}

/// A running mutex's name; only a test name can be one (see above).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MutexName(String);

impl MutexName {
    pub fn new(name: &str) -> io::Result<Self> {
        test_name(name, &format!("{}{TEST_MARK}", REAL_MUTEXES[0]), &REAL_MUTEXES).map(|()| Self(name.to_owned()))
    }

    pub fn random() -> Self {
        Self(format!("{}{TEST_MARK}{}", REAL_MUTEXES[0], random_hex()))
    }

    pub fn name(&self) -> &str {
        &self.0
    }
}

/// Refused unless `name` is `prefix` and then 8 or more ASCII letters or digits (so no "Local\", "Global\" or pipe
/// path either), and never one of `never` in any case (Windows compares pipe names without case, mutex names with
/// it: measured).
fn test_name(name: &str, prefix: &str, never: &[&str]) -> io::Result<()> {
    let rest = name.strip_prefix(prefix).unwrap_or("");
    let ok = rest.len() >= RANDOM_AT_LEAST
        && rest.bytes().all(|b| b.is_ascii_alphanumeric())
        && !never.iter().any(|n| n.eq_ignore_ascii_case(name));
    if ok {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("S5 spike: \"{name}\" is not a test name ({prefix}<8 or more letters or digits>): refused"),
        ))
    }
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
    /// The installer (and Exit's restart): quit.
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

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "show" => Some(Word::Show),
            "quit" => Some(Word::Quit),
            _ => None,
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
