//! Listen (plan 2.6): the lists of EQs to compare and the sound: R26a builds them here, for W8.

use crate::contract::{Command, Event};

pub const COMMANDS: &[Command] = &[
    Command::stub("listen_list"),
    Command::stub("listen_save"),
    Command::stub("audio_play"),
    Command::stub("audio_set"),
    Command::stub("audio_stop"),
    Command::stub("audio_open_file"),
    Command::stub("audio_device_eq"),
];

pub const EVENTS: &[Event] = &[Event::stub("audio-marker"), Event::stub("audio-state")];
