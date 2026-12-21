//! The tray's words (1.7.17's, inventory 3: SH-TR-02, 03, 15) and Windows' room for them: NOTIFYICONDATAW keeps the
//! tooltip in 128 UTF-16 units, a balloon's text in 256 and its title in 64, each ending with a NUL, so 127, 255 and
//! 63 units of words (measured, spike S7).

use unicode_segmentation::UnicodeSegmentation;

/// Room for words, in UTF-16 units, NUL left out.
pub const TIP_UNITS: usize = 127;
pub const INFO_UNITS: usize = 255;
pub const TITLE_UNITS: usize = 63;

/// `text` in at most `units` UTF-16 units, cut at the end of a grapheme cluster (Unicode's UAX #29: what you see as
/// one letter or one emoji, a flag, a family joined by U+200D, a skin tone, a keycap), so no emoji is ever split.
/// 1.7.17's Qt cut UTF-16 units and could leave half an emoji, which Windows shows as a box (measured, spike S7).
pub fn cut(text: &str, units: usize) -> Vec<u16> {
    let mut out = Vec::with_capacity(units.min(text.len()));
    for cluster in text.graphemes(true) {
        let n = cluster.encode_utf16().count();
        if out.len() + n > units {
            break;
        }
        out.extend(cluster.encode_utf16());
    }
    out
}

/// A copy of `units` into a fixed field of Windows' (`field.len()` with its NUL), the rest zero.
pub fn fill(field: &mut [u16], units: &[u16]) {
    let n = units.len().min(field.len().saturating_sub(1));
    field[..n].copy_from_slice(&units[..n]);
    field[n..].fill(0);
}

/// How "off" plays next to the EQ: the level match made, skipped (an EQ louder than none: "off" is never turned up),
/// or not asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    None,
    Same,
    Skipped,
}

fn level_words(level: Level) -> &'static str {
    match level {
        Level::None => "",
        Level::Same => " (same level)",
        Level::Skipped => " (level match skipped)",
    }
}

/// A device's EQ line (app.py eq_text): the tooltip's last line and a balloon's words. "EQ: <profile>", "EQ off"
/// and "Compare: EQ off", each with how "off" plays.
pub fn eq_line(profile: Option<&str>, comparing: Option<Level>, off_level: Level) -> String {
    if let Some(level) = comparing {
        return format!("Compare: EQ off{}", level_words(level));
    }
    match profile {
        Some(name) => format!("EQ: {name}"),
        None => format!("EQ off{}", level_words(off_level)),
    }
}

/// The tooltip (app.py update_tray_icon): the app's name, then the playing device and its EQ line on lines of
/// their own, or "No active device".
pub fn tooltip(app_name: &str, playing: Option<(&str, &str)>) -> String {
    match playing {
        Some((device, eq)) => format!("{app_name}\n{device}\n{eq}"),
        None => format!("{app_name}\nNo active device"),
    }
}

/// The balloon of the window's first close to the tray, once ever (window.py closeEvent, the setting told_tray).
pub const RUNNING_IN_THE_TRAY: (&str, &str) =
    ("Running in the system tray", "Device EQs remain active. Right-click the tray icon to switch EQs or quit.");

/// The balloon when a picture from a website arrives while you are in another program (eq_page_files.py
/// _tracer_to_front): its title, and its words with the entry's name (shortened by the wait's short_words first).
pub const PICTURE_CAPTURED: &str = "Graph screenshot captured";

pub fn ready_in_the_tracer(short_name: &str) -> String {
    format!("\u{201c}{short_name}\u{201d} is ready in the tracer")
}
