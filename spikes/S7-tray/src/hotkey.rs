//! Test hotkeys only. The spike registers keys on the tray's hidden window as the app will (RegisterHotKey with
//! MOD_NOREPEAT, WM_HOTKEY to the window), but takes only combinations of F13 to F24, keys a usual keyboard doesn't
//! have, so nothing it registers can take a key from anyone. The owner's 1.7.17 holds Ctrl+Alt+E and Ctrl+Alt+Space:
//! refused by name too. Qt's key text both ways (VkKeyScanW, the refusal words) is R16's (TS-D17).

use windows::Win32::UI::Input::KeyboardAndMouse::{
    HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, VK_F13,
};

/// (modifiers, virtual key) of a test combination like "Ctrl+Alt+Shift+F23", or why it is refused.
pub fn test_key(text: &str) -> Result<(HOT_KEY_MODIFIERS, u32), String> {
    let lower = text.to_ascii_lowercase().replace(' ', "");
    if lower == "ctrl+alt+e" || lower == "ctrl+alt+space" {
        return Err(format!("{text}: the owner's 1.7.17 holds it: refused"));
    }
    let mut mods = MOD_NOREPEAT;
    let mut key = None;
    for part in text.split('+').map(str::trim) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" => mods |= MOD_CONTROL,
            "alt" => mods |= MOD_ALT,
            "shift" => mods |= MOD_SHIFT,
            "win" | "meta" => mods |= MOD_WIN,
            f if f.len() > 1 && f.starts_with('f') => {
                let n: u32 = f[1..].parse().map_err(|_| format!("{text}: no key {part}"))?;
                if !(13..=24).contains(&n) {
                    return Err(format!("{text}: only F13 to F24 are test keys: refused"));
                }
                key = Some(VK_F13.0 as u32 + n - 13);
            }
            _ => return Err(format!("{text}: only F13 to F24 with Ctrl, Alt, Shift or Win: refused")),
        }
    }
    key.map(|k| (mods, k)).ok_or_else(|| format!("{text}: no key"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_f13_to_f24_pass_and_the_owners_keys_never() {
        let (mods, vk) = test_key("Ctrl+Alt+Shift+F23").expect("a test key");
        assert_eq!(mods, MOD_NOREPEAT | MOD_CONTROL | MOD_ALT | MOD_SHIFT);
        assert_eq!(vk, 0x86, "VK_F23");
        assert!(test_key("Ctrl+Alt+E").is_err());
        assert!(test_key("ctrl + alt + space").is_err());
        assert!(test_key("Ctrl+Alt+F12").is_err(), "F12 is a real key");
        assert!(test_key("Ctrl+Alt+A").is_err());
        assert!(test_key("Ctrl+Alt").is_err());
    }
}
