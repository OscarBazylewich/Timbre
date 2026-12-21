//! The wait for a picture from a website (plan 2.8's wait_*): R26a builds them here, for W12.

use crate::contract::{Command, Event};

pub const COMMANDS: &[Command] =
    &[Command::stub("wait_start"), Command::stub("wait_paste"), Command::stub("wait_cancel")];

pub const EVENTS: &[Event] = &[Event::stub("wait")];
