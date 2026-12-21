//! The EQ method (plan 2.5): the analysis, Settings to try, Calculate and its progress, a manual EQ's reading, and the
//! settings boxes' rules (form_*, from G4b's notes): R25 builds them here, for W6.

use crate::contract::{Command, Event};

pub const COMMANDS: &[Command] = &[
    Command::stub("eq_analysis"),
    Command::stub("eq_auto"),
    Command::stub("run_start"),
    Command::stub("run_state"),
    Command::stub("run_cancel"),
    Command::stub("eq_read_filters"),
    Command::stub("eq_read_profile"),
    Command::stub("form_typed"),
    Command::stub("form_left"),
    Command::stub("form_step"),
];

pub const EVENTS: &[Event] = &[Event::stub("run-progress"), Event::stub("run-ended")];
