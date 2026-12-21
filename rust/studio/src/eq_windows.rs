//! Make an EQ's windows from the page's JSON (R26a's parts: Find and Sources, Other measurements, Listen and the wait
//! for a picture), and what those parts start once in the app: the `lists` and `library` events, and Listen's Selected
//! EQ following each edit of the EQ shown.
//!
//! `call` runs any of these parts' commands as `eq::call` runs Make an EQ's (any other command goes on to it), so the
//! app and the tests of malformed requests reach every command of the two units through one function. A command's
//! arguments are read as 1.7.17's service read a body: a part of the wrong kind is treated as missing and said in plain
//! words, never a fault.
//!
//! Only lib_status and db_status read nothing but memory: the app runs the others off the window's thread. These can
//! take more than a moment, so each runs where it may wait (plan 2.1's spawn_blocking): find_rows, db_directory and
//! sources_view; cmp_query, cmp_search and cmp_average; audio_play, audio_set, audio_stop and audio_open_file (audio_set
//! waits for a Play that opens the card or makes the music); wait_start, wait_paste and wait_cancel (which waits for a
//! copied picture that is being read).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Once};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::contract::CmdError;
use crate::eq::{Studio, fault_words};

/// The commands `call` runs itself (the others go on to `eq::call`).
pub const CALLED: &[&str] = &[
    "find_rows",
    "lib_scan",
    "lib_status",
    "db_refresh",
    "db_status",
    "db_directory",
    "db_added",
    "db_entry",
    "sources_view",
    "cmp_query",
    "cmp_search",
    "cmp_average",
    "listen_list",
    "listen_save",
    "audio_play",
    "audio_set",
    "audio_stop",
    "audio_open_file",
    "audio_device_eq",
    "wait_start",
    "wait_paste",
    "wait_cancel",
];

/// Whether `wire` is done, kept in the Studio.
#[derive(Default)]
struct Wired(Once);

/// The events of the online lists and This PC's search (plan 2.9: only their counts and change numbers, so Find asks
/// for rows again only when they change), and Listen's Selected EQ following each edit (EW-L16). Once per Studio: the
/// app calls it at start, and `call` before any command (eq_open, the app's first, starts the lists' load).
pub fn wire(studio: &Studio) {
    studio.part(|_| Wired::default()).0.call_once(|| {
        let emit = studio.emit.clone();
        studio.lists.on_change(move |news| send(&*emit, "lists", news));
        let emit = studio.emit.clone();
        studio.library.on_change(move |news| send(&*emit, "library", news));
        studio.follow_edits(Arc::new(crate::listen::SelectedFollows));
    });
}

/// An event with its payload (one that can't be written as JSON isn't sent: none of these parts' can't).
pub(crate) fn send<P: Serialize + ?Sized>(emit: &dyn crate::eq::Emitter, event: &str, payload: &P) {
    if let Ok(p) = serde_json::to_value(payload) {
        emit.emit(event, p);
    }
}

/// A request's JSON as an argument: a body that isn't an object is read as an empty one (service.call), and a part
/// of the wrong kind is left for the command to say.
pub(crate) fn read<T: DeserializeOwned + Default>(args: serde_json::Value) -> T {
    let args = if args.is_object() { args } else { serde_json::Value::Object(serde_json::Map::new()) };
    serde_json::from_value(args).unwrap_or_default()
}

fn answer<T: Serialize>(r: Result<T, CmdError>) -> Result<serde_json::Value, CmdError> {
    r.and_then(|v| serde_json::to_value(v).map_err(|e| CmdError::Internal { words: e.to_string() }))
}

/// Any command of Make an EQ's windows (and through `eq::call`, any other of the Studio's), from the page's JSON to
/// its answer's. A fault of the code is an internal error with its words (logged), never a promise that never ends.
pub fn call(studio: &Studio, command: &str, args: serde_json::Value) -> Result<serde_json::Value, CmdError> {
    wire(studio);
    if !CALLED.contains(&command) {
        return crate::eq::call(studio, command, args);
    }
    let out = catch_unwind(AssertUnwindSafe(|| dispatch(studio, command, args))).unwrap_or_else(|fault| {
        let said = fault_words(&*fault);
        base::log::say(&format!("{command}: {said}"));
        Err(CmdError::Internal { words: format!("{said}. {}", studio.check_log()) })
    });
    studio.keep_set_aside();
    out
}

fn dispatch(s: &Studio, command: &str, a: serde_json::Value) -> Result<serde_json::Value, CmdError> {
    use crate::{compare as cm, find as fi, listen as li, wait as wa};
    match command {
        "find_rows" => answer(fi::find_rows(s, read(a))),
        "lib_scan" => answer(fi::lib_scan(s, read(a))),
        "lib_status" => answer(Ok(fi::lib_status(s))),
        "db_refresh" => answer(fi::db_refresh(s, read(a))),
        "db_status" => answer(Ok(fi::db_status(s))),
        "db_directory" => answer(Ok(fi::db_directory(s, read(a)))),
        "db_added" => answer(Ok(fi::db_added(s, read(a)))),
        "db_entry" => answer(fi::db_entry(s, read(a))),
        "sources_view" => answer(fi::sources_view(s, read(a))),
        "cmp_query" => answer(cm::cmp_query(s, read(a))),
        "cmp_search" => answer(cm::cmp_search(s, read(a))),
        "cmp_average" => answer(cm::cmp_average(s, read(a))),
        "listen_list" => answer(li::listen_list(s, read(a))),
        "listen_save" => answer(li::listen_save(s, read(a))),
        "audio_play" => answer(li::audio_play(s, read(a))),
        "audio_set" => answer(li::audio_set(s, read(a))),
        "audio_stop" => {
            li::audio_stop(s);
            answer(Ok(()))
        }
        "audio_open_file" => answer(li::audio_open_file(s, read(a))),
        "audio_device_eq" => answer(Ok(li::audio_device_eq(s))),
        "wait_start" => answer(wa::wait_start(s, read(a))),
        "wait_paste" => answer(wa::wait_paste(s)),
        "wait_cancel" => {
            wa::wait_cancel(s);
            answer(Ok(()))
        }
        _ => Err(crate::eq::words(format!("Unknown {command}"))),
    }
}
