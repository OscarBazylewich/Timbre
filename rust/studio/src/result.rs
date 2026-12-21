//! Your result (plan 2.5): Save filters, Copy, the Saved EQs folder, Use on device with Update a profile, and Undo
//! changes of an applied EQ: R25 and R26b build them here, for W7.

use crate::contract::{Command, Event};

pub const COMMANDS: &[Command] = &[
    Command::stub("eq_copy"),
    Command::stub("eq_export"),
    Command::stub("eq_open_folder"),
    Command::stub("eq_use_menu"),
    Command::stub("eq_use_on_device"),
    Command::stub("eq_update_profile"),
    Command::stub("eq_restore_profile"),
    Command::stub("eq_live_undo"),
];

pub const EVENTS: &[Event] = &[];
