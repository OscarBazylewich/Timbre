//! The tracer's session (studio's tracer_session.rs, tracer_state.rs and tracer.rs) through its commands, as the page
//! calls them: the checks of tests\tracer\test_trace_*.py and tests\eq_screen\test_picture_wait.py that are about what
//! the window knows and says, with their labels. What the page does with it (the focus, the keys, the layout) is in
//! web\tests\tracer.

#[path = "../common/mod.rs"]
mod common;
mod kit;
mod loads;
mod page_states;
mod requests;
mod save;
mod wait;
mod website;
