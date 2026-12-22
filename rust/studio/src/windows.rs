//! The windows and the shell's own commands (plan 2.7's app_*, win_*, open_url, notices_take, session_*, and 2.10's
//! calls between windows): the window plumbing is rust\app's (windows.rs: G5); the shell's state and its commands are
//! settings.rs's and devices.rs's; the session snapshot and set-aside are the Studio's own (eq.rs).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::contract::{Command, Event, NoArgs, Stub};

/// The app's windows, by the label Rust makes each with (plan 1.4); every window loads the same page, which picks its
/// screen by this label (web\src\router.ts).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum WindowLabel {
    Main,
    Find,
    Sources,
    Others,
    Results,
    History,
    Adjust,
    Wait,
    Help,
    Tracer,
}

impl WindowLabel {
    pub const ALL: [WindowLabel; 10] = [
        WindowLabel::Main,
        WindowLabel::Find,
        WindowLabel::Sources,
        WindowLabel::Others,
        WindowLabel::Results,
        WindowLabel::History,
        WindowLabel::Adjust,
        WindowLabel::Wait,
        WindowLabel::Help,
        WindowLabel::Tracer,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            WindowLabel::Main => "main",
            WindowLabel::Find => "find",
            WindowLabel::Sources => "sources",
            WindowLabel::Others => "others",
            WindowLabel::Results => "results",
            WindowLabel::History => "history",
            WindowLabel::Adjust => "adjust",
            WindowLabel::Wait => "wait",
            WindowLabel::Help => "help",
            WindowLabel::Tracer => "tracer",
        }
    }

    pub fn of(label: &str) -> Option<WindowLabel> {
        WindowLabel::ALL.into_iter().find(|w| w.as_str() == label)
    }
}

/// win_open's argument: the window, and what it starts with (Find: the kind, the previews shown, each measurement's
/// files and ticks; All results: the shown run's rows…: plan 2.10). It opens over the window that asks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct WinOpen {
    pub label: WindowLabel,
    #[serde(default)]
    #[ts(optional)]
    pub args: Option<Stub>,
}

/// What a request for a window did: made it, found it being made (it shows once its page is ready), or brought it to
/// the front.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub enum Opened {
    #[serde(rename = "made")]
    Made,
    #[serde(rename = "being made")]
    BeingMade,
    #[serde(rename = "in front")]
    InFront,
}

/// win_close's argument: the window to close (none: the window that asks), as its Esc, Cancel or title bar's ✕ do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WinClose {
    #[serde(default)]
    #[ts(optional)]
    pub label: Option<WindowLabel>,
}

/// The main window's caption buttons (its page draws them: SH-TB-05).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Caption {
    Minimize,
    Maximize,
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct WinCaption {
    pub action: Caption,
}

/// Where the main window's Maximize button is, in the page's CSS pixels from the window's top-left: Rust puts the
/// window over it that Windows asks for Snap layouts (SH-TB-08). A size of 0 takes it away.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct MaxRect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Where a window lies over the main window's page, in its CSS pixels from the page's top-left.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct OverPage {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// win_bars' argument: how high the bars over the main window's screens (the banner, the compare bar) are at the
/// window's smallest width, in the page's CSS pixels (0: none). The window's smallest height grows by it (SH-WN-01).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct WinBars {
    pub h: f64,
}

/// What the window over Maximize tells the page, so its button looks pointed at or pressed while Windows has the
/// pointer (SH-TB-08).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum MaxButton {
    Over,
    Out,
    Down,
}

/// win_tell's argument: a message for another window (plan 2.10); dropped when that window isn't open.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct WinTell {
    pub to: WindowLabel,
    pub message: Message,
}

/// The `told` event: a message from another window.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Told {
    pub from: WindowLabel,
    pub message: Message,
}

/// The messages between windows (plan 2.10's table): the window that acted calls its command first, then tells the
/// main window what to show. The parts' units give the answers their own types.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
pub enum Message {
    /// Find, Other measurements: files_use or cmp_average's answer, and the message with Undo.
    FileUsed {
        answer: Stub,
        say: String,
    },
    /// Find's Move or Delete: Undo moves it back.
    FileMoved {
        kind: String,
        name: String,
        before: Stub,
        say: String,
    },
    /// Find's app rows and ticks, after eq_save_settings: its answer.
    UseTarget {
        answer: Stub,
    },
    UseDevice {
        answer: Stub,
    },
    FilesTicked {
        answer: Stub,
    },
    /// Find's Preview and Hide.
    PreviewAdd {
        key: String,
        name: String,
        kind: String,
        vals: Vec<f64>,
        body: Stub,
    },
    PreviewRemove {
        key: String,
    },
    /// All results: show that result of the run with this number.
    ShowResult {
        run: u64,
        id: u64,
    },
    /// History's Show: the entry as a run on Your result.
    ShowHistoryEntry {
        entry: Stub,
    },
    /// History's Keep to compare: this EQ into the device's EQs to compare. The main window's page adds it, in its turn
    /// with that list's other changes: it saves the list whole, and would write over an EQ that another window saved.
    KeepToCompare {
        device: String,
        name: String,
        note: String,
        filters: Stub,
        /// "graphic": the filters are a graphic EQ's bands
        engine: Option<String>,
    },
    /// EQs went out of History, or are back in it: its line under Measurement.
    HistoryChanged,
    /// Sources, History's keeps, Adjust the target: the settings changed.
    SettingsChanged,
    /// The tracer added a file.
    InputsChanged,
}

/// The main window's screens, by the names settings.json's "page" keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Screen {
    Eq,
    Devices,
    Profiles,
    Settings,
}

/// The `nav` event: the main window goes to a screen, on a device (the tray's "Add a profile") or a profile (Edit in
/// Make an EQ). For a window still being made it comes as `nav` in win_args.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Nav {
    pub screen: Screen,
    pub device: Option<String>,
    pub profile: Option<String>,
}

/// The `pointer-pressed` event: a mouse press in a window of the app (its page tells the others, `from` naming the
/// page), or on a title bar (Rust tells every page, with nothing): every page forgets that the keys were in use
/// (spikes\S2-webview2\DECISION.md, the focus ring).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PointerPressed {
    pub from: String,
}

/// The `page-fault` event, from a page to Rust: a fault of the page, for the app's log (SH-WN-10).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PageFault {
    /// The window whose page it is, by its label.
    pub window: String,
    /// What went wrong, in words: "Couldn't open Make an EQ".
    pub what: String,
    /// The error with its stack.
    pub error: String,
}

pub const COMMANDS: &[Command] = &[
    crate::settings::APP_STATE,
    crate::settings::APP_SET_UI,
    crate::settings::APP_SET_OFFLINE,
    Command::new::<NoArgs, u64>("app_idle_ms"),
    crate::settings::OPEN_URL,
    crate::settings::NOTICES_TAKE,
    // (the page's own snapshot: Rust keeps it as it is; null from session_load: none since the app started)
    Command::new::<Stub, ()>("session_save"),
    Command::new::<NoArgs, Option<Stub>>("session_load"),
    crate::devices::SW_COMPARE_TOGGLE,
    Command::new::<WinOpen, Opened>("win_open"),
    Command::new::<NoArgs, ()>("win_ready"),
    Command::new::<NoArgs, Stub>("win_args"),
    Command::new::<WinClose, ()>("win_close"),
    Command::new::<WinCaption, ()>("win_caption"),
    Command::new::<MaxRect, ()>("win_max_rect"),
    Command::new::<WinBars, ()>("win_bars"),
    Command::new::<WinTell, ()>("win_tell"),
];

pub const EVENTS: &[Event] = &[
    crate::settings::OFFLINE,
    Event::new::<crate::eq::SetAside>("set-aside"),
    Event::new::<Told>("told"),
    Event::new::<Nav>("nav"),
    Event::new::<()>("window-hiding"),
    Event::new::<()>("quitting"),
    Event::new::<()>("saves-done"),
    Event::new::<Option<PointerPressed>>("pointer-pressed"),
    Event::new::<MaxButton>("max-button"),
    Event::new::<Option<OverPage>>("adjust-place"),
    Event::new::<PageFault>("page-fault"),
];
