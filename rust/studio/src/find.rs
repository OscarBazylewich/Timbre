//! Find and Sources (plan 2.6): the rows, This PC's search, the online lists: R26a builds them here, for W9.

use crate::contract::{Command, Event};

pub const COMMANDS: &[Command] = &[
    Command::stub("find_rows"),
    Command::stub("lib_scan"),
    Command::stub("lib_status"),
    Command::stub("db_refresh"),
    Command::stub("db_status"),
    Command::stub("db_directory"),
    Command::stub("db_added"),
    Command::stub("db_entry"),
    Command::stub("sources_view"),
];

pub const EVENTS: &[Event] = &[Event::stub("lists"), Event::stub("library")];
