//! Make an EQ's own commands (plan 2.5): R25 builds them here (the graph's and the edit's for W4).

use crate::contract::{Command, Event};

pub const COMMANDS: &[Command] = &[
    Command::stub("eq_open"),
    Command::stub("eq_state"),
    Command::stub("eq_save_settings"),
    Command::stub("eq_curves"),
    Command::stub("eq_preview"),
    Command::stub("eq_numbers"),
    Command::stub("eq_edit"),
    Command::stub("eq_example_filters"),
];

pub const EVENTS: &[Event] = &[];
