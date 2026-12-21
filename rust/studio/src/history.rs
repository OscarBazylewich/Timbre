//! History (plan 2.5's hist_*): R25 builds them here, for W7 and W10.

use crate::contract::{Command, Event};

pub const COMMANDS: &[Command] = &[
    Command::stub("hist_list"),
    Command::stub("hist_add"),
    Command::stub("hist_remove"),
    Command::stub("hist_restore"),
];

pub const EVENTS: &[Event] = &[];
