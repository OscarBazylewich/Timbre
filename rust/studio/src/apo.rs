//! Equalizer APO and Set up (plan 2.7's apo_*): R26b builds them here, for W3.

use crate::contract::{Command, Event};

pub const COMMANDS: &[Command] = &[
    Command::stub("apo_setup_info"),
    Command::stub("apo_add"),
    Command::stub("apo_remove"),
    Command::stub("apo_open"),
];

pub const EVENTS: &[Event] = &[];
