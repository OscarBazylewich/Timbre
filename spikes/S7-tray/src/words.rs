//! The tray's words (1.7.17's, inventory 3: SH-TR-02, 03, 08 to 15; SH-HK-04) and Windows' room for them:
//! NOTIFYICONDATAW keeps the tooltip in 128 UTF-16 units, a balloon's text in 256 and its title in 64, each ending
//! with a NUL, so 127, 255 and 63 units of words (plan 6.2, I3 q28).

/// Room for words, in UTF-16 units, NUL left out.
pub const TIP_UNITS: usize = 127;
pub const INFO_UNITS: usize = 255;
pub const TITLE_UNITS: usize = 63;

/// `text` in at most `units` UTF-16 units, cut at a code point's end: never half of a UTF-16 pair (most emoji are one
/// pair), which Windows would show as a box. Qt's cut (1.7.17) counts the same units but can split a pair. An emoji
/// made of several code points (a flag's two letters, a family joined by U+200D, a skin tone, a keycap) can still
/// be cut between them: keeping it whole needs grapheme clusters (DECISION.md, "Not tried, and limits").
pub fn cut(text: &str, units: usize) -> Vec<u16> {
    let mut out = Vec::with_capacity(units.min(text.len()));
    for c in text.chars() {
        let mut buf = [0u16; 2];
        let enc = c.encode_utf16(&mut buf);
        if out.len() + enc.len() > units {
            break;
        }
        out.extend_from_slice(enc);
    }
    out
}

/// A copy of `units` into a fixed field of Windows' (`field.len()` with its NUL), the rest zero.
pub fn fill(field: &mut [u16], units: &[u16]) {
    let n = units.len().min(field.len() - 1);
    field[..n].copy_from_slice(&units[..n]);
    field[n..].fill(0);
}

/// Whether the level match of "off" was made, skipped or not asked for (1.7.17's compare and off_level).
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

/// The EQ line of the tooltip and of a balloon (app.py eq_text): "EQ: <profile>", "EQ off" and "Compare: EQ off",
/// with the level match said.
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

/// The balloon of the first close to the tray (window.py closeEvent, SH-TR-15).
pub const RUNNING_IN_THE_TRAY: (&str, &str) =
    ("Running in the system tray", "Device EQs remain active. Right-click the tray icon to switch EQs or quit.");

/// Either hotkey on a device with no profiles (app.py NO_PROFILES), said even with notifications off.
pub const NO_PROFILES: &str = "No profiles for this device. Open Devices to add one.";

/// The on/off hotkey's balloon when the EQ goes back on (app.py compare_text).
pub fn eq_on(profile: Option<&str>) -> String {
    match profile {
        Some(name) => format!("EQ on: {name}"),
        None => "EQ on".to_owned(),
    }
}

/// The on/off hotkey's balloon when the EQ goes off to compare (app.py compare_text): how much lower "off" plays when
/// level-matched; no number when the EQ is louder than none.
pub fn eq_off_to_compare(hotkey: &str, matched: bool, db: f64, louder: bool, complete: bool) -> String {
    let key = if hotkey.is_empty() { "the on/off hotkey" } else { hotkey };
    let back = format!("Press {key} to turn back on.");
    if !matched {
        return format!("EQ off to compare. {back}");
    }
    let mut extra = String::new();
    if louder {
        extra.push_str(" Level match skipped to avoid clipping.");
    }
    if !complete {
        extra.push_str(" (Approximate level match: some filters couldn't be measured.)");
    }
    let lower = if louder { String::new() } else { format!(" ({:.1} dB lower)", db.abs()) };
    format!("EQ off to compare{lower}. {back}{extra}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_keeps_whole_code_points_within_the_room() {
        assert_eq!(cut("abc", 2), "ab".encode_utf16().collect::<Vec<_>>());
        assert_eq!(cut("abc", 10).len(), 3);
        // (an emoji of one code point is two units: with one unit of room left it goes whole or not at all)
        let text = format!("{}\u{1F3A7}", "a".repeat(126));
        let got = cut(&text, TIP_UNITS);
        assert_eq!(got.len(), 126, "the emoji that would be split is left out");
        assert!(String::from_utf16(&got).is_ok(), "no half of a pair");
        assert_eq!(cut(&format!("{}\u{1F3A7}", "a".repeat(125)), TIP_UNITS).len(), 127);
    }

    #[test]
    fn an_emoji_of_several_code_points_can_lose_its_end_at_the_cut() {
        let end = |text: String| -> Vec<u32> {
            let got = String::from_utf16(&cut(&text, TIP_UNITS)).expect("whole code points");
            got.chars().skip_while(|&c| c == 'a').map(u32::from).collect()
        };
        // (the French flag is two regional letters, U+1F1EB U+1F1F7: the first is kept alone)
        assert_eq!(end(format!("{}\u{1F1EB}\u{1F1F7}", "a".repeat(124))), [0x1F1EB]);
        // (man, U+200D, woman, U+200D, girl: the man and the joiner, or the man alone)
        let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
        assert_eq!(end(format!("{}{family}", "a".repeat(123))), [0x1F468, 0x200D]);
        assert_eq!(end(format!("{}{family}", "a".repeat(125))), [0x1F468]);
    }

    #[test]
    fn a_field_gets_its_nul() {
        let mut field = [7u16; 4];
        fill(&mut field, &[1, 2, 3, 4, 5]);
        assert_eq!(field, [1, 2, 3, 0]);
    }

    #[test]
    fn the_tray_says_1717s_words() {
        assert_eq!(
            eq_line(Some("Truthear GATe (Diffuse field)"), None, Level::None),
            "EQ: Truthear GATe (Diffuse field)"
        );
        assert_eq!(eq_line(None, None, Level::Same), "EQ off (same level)");
        assert_eq!(eq_line(None, None, Level::Skipped), "EQ off (level match skipped)");
        assert_eq!(eq_line(Some("x"), Some(Level::Same), Level::None), "Compare: EQ off (same level)");
        assert_eq!(eq_line(Some("x"), Some(Level::None), Level::None), "Compare: EQ off");
        assert_eq!(
            tooltip("AutoEQ Studio", Some(("Headset (EarPods)", "Compare: EQ off (same level)"))),
            "AutoEQ Studio\nHeadset (EarPods)\nCompare: EQ off (same level)"
        );
        assert_eq!(tooltip("AutoEQ Studio", None), "AutoEQ Studio\nNo active device");
        assert_eq!(eq_on(None), "EQ on");
        assert_eq!(
            eq_off_to_compare("Ctrl+Alt+Space", true, -2.04, false, true),
            "EQ off to compare (2.0 dB lower). Press Ctrl+Alt+Space to turn back on."
        );
        assert_eq!(
            eq_off_to_compare("", true, 0.0, true, false),
            "EQ off to compare. Press the on/off hotkey to turn back on. Level match skipped to avoid clipping. \
             (Approximate level match: some filters couldn't be measured.)"
        );
    }
}
