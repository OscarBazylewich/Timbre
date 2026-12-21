//! The shell's back end (plan 3.5's R26b), on stand-ins (kit.rs): the start, the poll, the quit and the hotkeys
//! (start.rs), Devices (devices.rs), Profiles, Settings, your files and Features (settings.rs), Set up and Equalizer
//! APO (setup.rs), the backups (backups.rs), Use on device and Update a profile (update.rs), the live edit
//! (live.rs). One program for all, so the shell's crates are linked once.

mod backups;
mod devices;
mod features;
mod kit;
mod live;
mod settings;
mod setup;
mod start;
mod update;
