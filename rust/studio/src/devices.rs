//! Devices (plan 2.7's sw_* of the device list and card, and the switcher's event): R26b builds them here, for W2.

use crate::contract::{Command, Event};

pub const COMMANDS: &[Command] = &[
    Command::stub("sw_devices"),
    Command::stub("sw_set_active"),
    Command::stub("sw_rename_device"),
    Command::stub("sw_remove_device"),
    Command::stub("sw_restore_device"),
    Command::stub("sw_add_to_device"),
    Command::stub("sw_remove_from_device"),
    Command::stub("sw_check"),
];

pub const EVENTS: &[Event] = &[Event::stub("switcher")];
