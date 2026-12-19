//! AutoEQ Studio's Make an EQ settings, the EQ apps and the layouts. It replaces app\eq\settings.py, layouts.py and
//! eq_apps.py, and the rules of the settings boxes in app\ui\forms.py and eq_settings.py:
//!
//! - `settings`: the defaults, every setting's limits and choices, the from/to pairs, the automatic and the fixed
//!   settings; `with_auto` and `clamp`, which make any settings complete and valid (older files' keys dropped or
//!   moved to their entry); data\eq\settings.json read in any encoding (one another program holds tried for 2 s, a
//!   broken one kept aside as .bad) and saved in one step.
//! - `eq_apps`: Your EQ app's entries (data\eq_apps.json: each app's kind, file, limits, note and source).
//! - `layouts`: Best fit's layouts made from them: fixed bands, band counts, sliders, devices; Best fit's settings kept
//!   within a device's limits (`device_settings`); each layout's line.
//! - `forms`: the settings boxes' rules: a box's text read ("4-10", "4, 6, 8"), shown back, checked against its
//!   limits and its pair, moved to a limit when you leave it ("Adjusted to …"), stepped by ↑ ↓; the words around
//!   the boxes ("Adjusted: tilt −1 dB/oct", a fixed-band app's note, "Fit range 20 Hz–10 kHz").
//! - `py`: Python's rules for these values (==, order, truth, round, float(), format "g"), so every value is kept and
//!   written as 1.7.17 did.
//!
//! Settings are pyjson Values (base): a settings object keeps every key a file had, in its order, and is written
//! back as 1.7.17 wrote it.

pub mod eq_apps;
pub mod forms;
pub mod layouts;
pub mod py;
pub mod settings;
