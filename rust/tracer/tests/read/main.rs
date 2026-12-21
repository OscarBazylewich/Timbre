//! The whole automatic read's checks in one test program, so each look-alike is read once for all of them: against
//! python-final read by read (`recorded`), the Python tests of the whole read ported with their checks' names
//! (`target_only`, `target_rules`, `website`, `real_page`, `band_rules`, `steep_end`), and what the window shows after
//! a read (`window`). Fixtures: rust\tools\record_read_fixtures.py.

#[path = "../auto_kit/mod.rs"]
mod auto_kit;
#[path = "../band_kit/mod.rs"]
mod band_kit;
#[path = "../common/mod.rs"]
mod common;
#[path = "../read_kit/mod.rs"]
mod read_kit;

mod band_rules;
mod real_page;
mod recorded;
mod steep_end;
mod target_only;
mod target_rules;
mod website;
mod window;
