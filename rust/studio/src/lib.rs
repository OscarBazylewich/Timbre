//! AutoEQ Studio's service layer, without Tauri (plan 1.2): every command the page calls is a plain function over one
//! Studio state here, and rust\app's commands are thin wrappers over them, so `cargo test` tests the whole contract.
//!
//! - `contract`: what the page and Rust agree on (plan section 2): each command's argument and answer, each event's
//!   payload, a command's error, and the TypeScript files made from them (web\src\lib\api\*.gen.ts).
//! - One module per part of the app, each holding its part's table of commands and events (`COMMANDS`, `EVENTS`):
//!   until a part is built its commands are stubs (`Command::stub`), whose types say nothing yet. Each part's unit
//!   fills in its own module (plan 3.5 and 3.6): R25 eq, files, run, result, history; R26a find, compare, listen,
//!   wait; R26b devices, profiles, settings, apo, backup, live; W11 tracer. windows and help hold the window plumbing
//!   that rust\app's windows do (G5), for W1 and W13.

pub mod contract;

pub mod apo;
pub mod backup;
pub mod compare;
pub mod devices;
pub mod eq;
pub mod eq_windows;
pub mod files;
pub mod find;
pub mod help;
pub mod history;
pub mod listen;
pub mod live;
pub mod profiles;
pub mod result;
pub mod run;
pub mod settings;
pub mod shell;
pub mod tracer;
pub mod tracer_session;
pub mod tracer_state;
pub mod tracer_wait;
pub mod wait;
pub mod windows;
