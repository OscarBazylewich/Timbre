//! Save a backup and Load a backup (plan 2.7's backup_*): R26b builds them here, for W3.

use crate::contract::{Command, Event};

pub const COMMANDS: &[Command] =
    &[Command::stub("backup_save"), Command::stub("backup_read"), Command::stub("backup_restore")];

pub const EVENTS: &[Event] = &[];
