//! Your files in Make an EQ (plan 2.5's files_*, target_save, and the move from older places): R25 builds them here.

use crate::contract::{Command, Event};

pub const COMMANDS: &[Command] = &[
    Command::stub("files_add"),
    Command::stub("files_remove"),
    Command::stub("files_move"),
    Command::stub("files_use"),
    Command::stub("target_save"),
    Command::stub("files_old_places"),
    Command::stub("files_move_old"),
];

pub const EVENTS: &[Event] = &[];
