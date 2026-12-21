//! One running copy per Windows user, over 1.7.17's own channel and mutex (spike S5, plan 5.3), so the new app and
//! 1.7.17 find each other: a second start of either shows the one that runs, and either app's `--quit` closes either.
//!
//! - `names`: the channel's pipe, the words "show" and "quit", and the guard on the names (only test names while the
//!   tests' guard is on, or in a build made for working on the app).
//! - `server`: what the running copy listens on (start.py's QLocalServer with UserAccessOption).
//! - `client`: a second start's "show", the installer's `--quit` (it waits for the copy's process), the restart's wait
//!   for the old copy's channel; EQ Switcher's channel for Set up.
//! - `user`: the same-user check (start.py's _server_pid and _same_user).
//! - `mutex`: "AutoEQStudioRunning", held while the app runs; Setup asks for it by name.

pub mod client;
pub mod mutex;
pub mod names;
pub mod server;
pub mod user;

pub use client::{
    Asked, PipeFacts, ask_running, ask_running_as, channel_gone, describe, eq_switcher_quit, eq_switcher_running,
    send_raw,
};
pub use names::{Channel, MutexName, Word, heard};
pub use server::{Heard, Server, listen, listen_with};
