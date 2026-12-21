//! Help's commands (plan 2.7's help_open, and S6's help_hover): the window plumbing is rust\app's (G5); Help's page is
//! W13's.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::contract::{Command, Event};
use crate::windows::Opened;

/// help_open's argument: Help at an entry (none: at the page it shows), asked from the window that asks (F1 there,
/// or a Help button). The setting under the pointer in another window that takes input comes first (GH-F01).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HelpOpen {
    #[serde(default)]
    #[ts(optional)]
    pub entry: Option<String>,
}

/// help_hover's argument: the setting under the pointer in the asking window's page changed: its Help entry, or none
/// (no setting there, or the pointer left the page).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct HelpHover {
    #[serde(default)]
    #[ts(optional)]
    pub entry: Option<String>,
}

pub const COMMANDS: &[Command] =
    &[Command::new::<HelpOpen, Opened>("help_open"), Command::new::<HelpHover, ()>("help_hover")];

/// help-entry: the entry Help shows next (F1, or a link elsewhere), or none.
pub const EVENTS: &[Event] = &[Event::new::<Option<String>>("help-entry")];
