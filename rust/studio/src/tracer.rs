//! Trace a graph image (plan 2.8's trace_*): W11 builds the tracer's session here, over the tracer crate.

use crate::contract::{Command, Event};

pub const COMMANDS: &[Command] = &[
    Command::stub("trace_load"),
    Command::stub("trace_picture"),
    Command::stub("trace_state"),
    Command::stub("trace_set"),
    Command::stub("trace_line"),
    Command::stub("trace_tool"),
    Command::stub("trace_auto"),
    Command::stub("trace_curve"),
    Command::stub("trace_edit"),
    Command::stub("trace_detect"),
    Command::stub("trace_read_labels"),
    Command::stub("trace_auto_read"),
    Command::stub("trace_add"),
    Command::stub("trace_save_txt"),
    Command::stub("trace_remove_image"),
    Command::stub("trace_sample"),
    Command::stub("trace_keep"),
    Command::stub("trace_put_back"),
];

pub const EVENTS: &[Event] = &[];
