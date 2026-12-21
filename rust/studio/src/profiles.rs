//! Profiles (plan 2.7's sw_* of the profiles table): R26b builds them here, for W2.

use crate::contract::{Command, Event};

pub const COMMANDS: &[Command] = &[
    Command::stub("sw_profiles"),
    Command::stub("sw_import_profiles"),
    Command::stub("sw_rename_profile"),
    Command::stub("sw_delete_profile"),
];

pub const EVENTS: &[Event] = &[];
