//! Settings (plan 2.7): notifications, Start with Windows, the hotkeys, both Match loudness ticks, your files' folder,
//! and Features: R26b builds them here, for W3.

use crate::contract::{Command, Event};

pub const COMMANDS: &[Command] = &[
    Command::stub("app_set_notify"),
    Command::stub("app_set_autostart"),
    Command::stub("app_set_hotkey"),
    Command::stub("sw_set_matched"),
    Command::stub("files_folder_check"),
    Command::stub("files_folder_count"),
    Command::stub("files_folder_change"),
    Command::stub("files_open_folder"),
    Command::stub("features_set"),
];

pub const EVENTS: &[Event] = &[Event::stub("hotkey-note")];
