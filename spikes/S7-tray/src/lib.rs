//! Spike S7: the tray without a web view (plan 3.3). The parts R17 takes into winsys: the tray thread (tray.rs),
//! its menu's model (menu.rs) and drawing (draw.rs, font.rs, theme.rs), the icon (icon.rs, a stand-in for G5's
//! recorded one), the words and Windows' room for them (words.rs); and what the checks use: test hotkeys
//! (hotkey.rs), the guard (guard.rs), memory numbers (mem.rs). DECISION.md says what was found.

pub mod draw;
pub mod font;
pub mod frame;
pub mod guard;
pub mod hotkey;
pub mod icon;
pub mod mem;
pub mod menu;
pub mod png;
pub mod theme;
pub mod tray;
pub mod words;
