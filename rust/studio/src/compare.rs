//! Other measurements of this model (plan 2.6's cmp_*): R26a builds them here, for W10.

use crate::contract::{Command, Event};

pub const COMMANDS: &[Command] =
    &[Command::stub("cmp_query"), Command::stub("cmp_search"), Command::stub("cmp_average")];

pub const EVENTS: &[Event] = &[];
