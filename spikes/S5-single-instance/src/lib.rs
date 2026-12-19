//! Spike S5 (plan 3.3, 5.3): one running copy of AutoEQ Studio per Windows user, over 1.7.17's own channel and mutex,
//! so the new app and 1.7.17 find each other: a second start of either shows the one that runs, and either app's
//! `--quit` closes either. DECISION.md says what was tried, the numbers and the rules for R16 and G5.
//!
//! - `names`: the channel's pipe, the words "show" and "quit", and the spike's guard (test names only: the owner's
//!   1.7.17 runs on this PC and listens on the real channel).
//! - `server`: what the running copy listens on (start.py's QLocalServer with UserAccessOption).
//! - `client`: a second start's "show", the installer's `--quit` (it waits for the copy's process), the restart's
//!   wait for the old copy's channel.
//! - `user`: the same-user check (start.py's _server_pid and _same_user).
//! - `mutex`: "AutoEQStudioRunning", held while the app runs; Setup asks for it by name.

pub mod client;
pub mod mutex;
pub mod names;
pub mod server;
pub mod user;
mod win;

pub use client::{Asked, ask_running, ask_running_as, channel_gone, describe};
pub use names::{Channel, MutexName, Word, heard};
pub use server::{Heard, Server, listen, listen_with};
