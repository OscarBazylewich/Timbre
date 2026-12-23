//! The two hotkeys that work in every program (ui\winsys.py's to_windows and Hotkey, ui\app.py's _set_key and poll):
//! "Next EQ of the active device" and "EQ off and on, to compare". Each is kept in settings.json as Qt's key text
//! (qt.rs) and registered with Windows (RegisterHotKey, no repeat while held) on the tray's hidden window, ids 1 and 2
//! (spike S7: R17's window; tests register on their own thread).
//!
//! A hotkey belongs to the whole Windows session, not to a desktop (S7, measured): a key registered by any copy is
//! taken from every program, the copy you run included. So while the tests' guard is on, only keys of F13 to F24
//! (which no usual keyboard has) are registered, and any other is refused by the guard; a build made for working on the
//! app registers no other key either (it says it took it, so no warning shows); a test copy started with
//! AUTOEQSTUDIO_NO_HOTKEYS=1 registers none at all.

pub mod names;
pub mod qt;

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyboardLayoutNameW, HOT_KEY_MODIFIERS, MAPVK_VK_TO_CHAR, MapVirtualKeyW, RegisterHotKey, UnregisterHotKey,
    VkKeyScanW,
};

use qt::{ALT, CTRL, Combo, KEY_F1, META, SHIFT};

/// Windows' modifier flags of a hotkey (RegisterHotKey's), and "no repeat while held".
pub const MOD_ALT: u32 = 0x1;
pub const MOD_CONTROL: u32 = 0x2;
pub const MOD_SHIFT: u32 = 0x4;
pub const MOD_WIN: u32 = 0x8;
pub const MOD_NOREPEAT: u32 = 0x4000;

/// Windows' F13 and F24 (virtual keys): the only keys tests register.
pub const VK_F13: u32 = 0x7C;
pub const VK_F24: u32 = 0x87;

/// Qt's codes of the keys that aren't a character or an F-key, with Windows' virtual key (ui\winsys.py's _SPECIAL).
const SPECIAL: &[(u32, u32)] = &[
    (0x20, 0x20),        // Space
    (0x0100_0016, 0x21), // PgUp
    (0x0100_0017, 0x22), // PgDown
    (0x0100_0011, 0x23), // End
    (0x0100_0010, 0x24), // Home
    (0x0100_0012, 0x25), // Left
    (0x0100_0013, 0x26), // Up
    (0x0100_0014, 0x27), // Right
    (0x0100_0015, 0x28), // Down
    (0x0100_0006, 0x2D), // Ins
    (0x0100_0007, 0x2E), // Del
    (0x0100_0008, 0x13), // Pause
    (0x0100_0026, 0x91), // ScrollLock
    (0x0100_0071, 0xAD), // Volume Mute
    (0x0100_0083, 0xB0), // Media Next
    (0x0100_0082, 0xB1), // Media Previous
    (0x0100_0080, 0xB3), // Media Play
];

/// Keys that may be a hotkey on their own: F1 to F24, Volume Mute, Media Next, Previous and Play, Pause, ScrollLock.
fn alone_ok(key: u32) -> bool {
    (KEY_F1..KEY_F1 + 24).contains(&key)
        || [0x0100_0071, 0x0100_0083, 0x0100_0082, 0x0100_0080, 0x0100_0008, 0x0100_0026].contains(&key)
}

/// The key this keyboard layout types a character with (VkKeyScanW: its low byte), or None when no key types it.
fn layout_key(c: u32) -> Option<u32> {
    let c = u16::try_from(c).ok()?;
    // SAFETY: plain call.
    let scan = unsafe { VkKeyScanW(c) };
    (scan != -1).then_some((scan as u16 & 0xFF) as u32)
}

/// (modifiers, virtual key) for a key text like "Ctrl+Alt+E", or None when Windows can't take it as a hotkey: no key,
/// a key without a Windows code here or on this keyboard, or a typing key without Ctrl, Alt or Win (it would be taken
/// from every program). F-keys, media keys, Pause and Scroll Lock can be one on their own. Punctuation keys are found
/// through this PC's keyboard layout, as 1.7.17 found them.
pub fn to_windows(text: &str) -> Option<(u32, u32)> {
    let Combo { key, mods } = *qt::keys(text).first()?;
    let vk = if (0x41..=0x5A).contains(&key) || (0x30..=0x39).contains(&key) {
        Some(key)
    } else if (KEY_F1..KEY_F1 + 24).contains(&key) {
        Some(0x70 + key - KEY_F1)
    } else if (0x21..=0x7E).contains(&key) {
        layout_key(key)
    } else {
        SPECIAL.iter().find(|(k, _)| *k == key).map(|(_, vk)| *vk)
    }?;
    let mut m = MOD_NOREPEAT;
    for (qt, win) in [(CTRL, MOD_CONTROL), (ALT, MOD_ALT), (SHIFT, MOD_SHIFT), (META, MOD_WIN)] {
        if mods & qt != 0 {
            m |= win;
        }
    }
    if !alone_ok(key) && m & (MOD_CONTROL | MOD_ALT | MOD_WIN) == 0 {
        return None;
    }
    Some((m, vk))
}

/// What Settings says under a hotkey's box when Windows refused it (ui\app.py's _set_key), with the text as given.
pub fn refusal(text: &str) -> String {
    if to_windows(text).is_none() && to_windows(&format!("Ctrl+{text}")).is_some() {
        format!("Add Ctrl, Alt, or Win to {text}. Using {text} alone blocks it in other apps.")
    } else {
        format!("Windows rejected {text}. Another app or hotkey may already use it. Try a different combination.")
    }
}

/// The note of a new key that is Ctrl with only a letter or a digit (Copy, Paste, a browser's tabs): Windows takes it,
/// and then no program gets it. `to_windows` lets it pass, so a key saved before this check still works.
pub fn blocks_a_shortcut(text: &str) -> Option<String> {
    let Combo { key, mods } = *qt::keys(text).first()?;
    let plain = (0x41..=0x5A).contains(&key) || (0x30..=0x39).contains(&key);
    (plain && mods & (CTRL | ALT | SHIFT | META) == CTRL)
        .then(|| format!("Add Alt, Shift, or Win to {text}. Using {text} alone blocks it in other apps."))
}

/// Windows' virtual keys that aren't a letter, a digit, an F-key or punctuation, with the Qt key each is (the key box
/// writes a pressed key as Qt did). Windows' play/pause key is "Media Play", as 1.7.17's table had it.
const VK_KEYS: &[(u32, u32)] = &[
    (0x08, 0x0100_0003), // Backspace
    (0x09, 0x0100_0001), // Tab
    (0x0C, 0x0100_000b), // Clear
    (0x0D, 0x0100_0004), // Return
    (0x13, 0x0100_0008), // Pause
    (0x14, 0x0100_0024), // CapsLock
    (0x1B, 0x0100_0000), // Esc
    (0x20, 0x20),        // Space
    (0x21, 0x0100_0016), // PgUp
    (0x22, 0x0100_0017), // PgDown
    (0x23, 0x0100_0011), // End
    (0x24, 0x0100_0010), // Home
    (0x25, 0x0100_0012), // Left
    (0x26, 0x0100_0013), // Up
    (0x27, 0x0100_0014), // Right
    (0x28, 0x0100_0015), // Down
    (0x29, 0x0101_0000), // Select
    (0x2A, 0x0102_0002), // Printer
    (0x2B, 0x0102_0003), // Execute
    (0x2C, 0x0100_0009), // Print
    (0x2D, 0x0100_0006), // Ins
    (0x2E, 0x0100_0007), // Del
    (0x2F, 0x0100_0058), // Help
    (0x5D, 0x0100_0055), // Menu
    (0x5F, 0x0102_0004), // Sleep
    (0x90, 0x0100_0025), // NumLock
    (0x91, 0x0100_0026), // ScrollLock
    (0xA6, 0x0100_0061), // Back
    (0xA7, 0x0100_0062), // Forward
    (0xA8, 0x0100_0064), // Refresh
    (0xA9, 0x0100_0063), // Stop
    (0xAA, 0x0100_0092), // Search
    (0xAB, 0x0100_0091), // Favorites
    (0xAC, 0x0100_0090), // Home Page
    (0xAD, 0x0100_0071), // Volume Mute
    (0xAE, 0x0100_0070), // Volume Down
    (0xAF, 0x0100_0072), // Volume Up
    (0xB0, 0x0100_0083), // Media Next
    (0xB1, 0x0100_0082), // Media Previous
    (0xB2, 0x0100_0081), // Media Stop
    (0xB3, 0x0100_0080), // Media Play
    (0xB4, 0x0100_00a0), // Launch Mail
    (0xB5, 0x0100_00a1), // Launch Media
    (0xB6, 0x0100_00a2), // Launch (0)
    (0xB7, 0x0100_00a3), // Launch (1)
    (0xFA, 0x0102_0005), // Play
    (0xFB, 0x0102_0006), // Zoom
];

/// Windows' punctuation keys (VK_OEM_1 to VK_OEM_102): each types a character of its own on each keyboard layout.
fn punctuation_vk(vk: u32) -> bool {
    (0xBA..=0xC0).contains(&vk) || (0xDB..=0xDF).contains(&vk) || vk == 0xE2
}

/// A pressed key (Windows' virtual key, as a page's key event gives it) with its modifiers, as Qt's key text: what a
/// hotkey box saves. None for a modifier alone or a key Qt names otherwise (the number pad's: no hotkey of 1.7.17's
/// could be one, as it registered the main row's key for them).
pub fn text_of_key(vk: u32, ctrl: bool, alt: bool, shift: bool, win: bool) -> Option<String> {
    let key = if (0x41..=0x5A).contains(&vk) || (0x30..=0x39).contains(&vk) {
        vk
    } else if (0x70..=0x87).contains(&vk) {
        KEY_F1 + vk - 0x70
    } else if punctuation_vk(vk) {
        // SAFETY: plain call. (The character this layout types with the key unshifted; a dead key has its top bit set.)
        let c = unsafe { MapVirtualKeyW(vk, MAPVK_VK_TO_CHAR) } & 0x7FFF;
        let c = char::from_u32(c).filter(|c| *c != '\0')?;
        qt::keys(&c.to_string()).first().map(|k| k.key).filter(|&k| k != qt::KEY_UNKNOWN)?
    } else {
        VK_KEYS.iter().find(|(v, _)| *v == vk).map(|(_, k)| *k)?
    };
    let mods = [(ctrl, CTRL), (alt, ALT), (shift, SHIFT), (win, META)]
        .iter()
        .filter(|(on, _)| *on)
        .fold(0, |m, (_, bit)| m | bit);
    Some(qt::text_of(Combo { key, mods }))
}

/// This thread's keyboard layout as Windows names it ("00000409": US English).
pub fn layout_name() -> String {
    let mut buf = [0u16; 9];
    // SAFETY: plain call into a buffer of the size Windows asks for (KL_NAMELENGTH).
    match unsafe { GetKeyboardLayoutNameW(&mut buf) } {
        Ok(()) => String::from_utf16_lossy(&buf[..buf.iter().position(|&c| c == 0).unwrap_or(buf.len())]),
        Err(_) => String::new(),
    }
}

/// The two hotkeys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    /// "Next EQ of the active device".
    Next,
    /// "EQ off and on, to compare".
    OnOff,
}

impl Which {
    pub const BOTH: [Which; 2] = [Which::Next, Which::OnOff];

    /// The id each is registered with on the tray's window (WM_HOTKEY's wParam).
    pub fn id(self) -> i32 {
        match self {
            Which::Next => 1,
            Which::OnOff => 2,
        }
    }

    pub fn of_id(id: usize) -> Option<Which> {
        Which::BOTH.into_iter().find(|w| w.id() as usize == id)
    }

    /// Its key in settings.json.
    pub fn setting(self) -> &'static str {
        match self {
            Which::Next => "hotkey",
            Which::OnOff => "onoff_hotkey",
        }
    }

    fn slot(self) -> usize {
        match self {
            Which::Next => 0,
            Which::OnOff => 1,
        }
    }
}

/// Where hotkeys are registered with Windows: a window (the tray's, from its own thread) or the calling thread.
pub trait Registrar {
    /// The key registered under this id, or Windows' error number (1409: another program holds it).
    fn register(&mut self, id: i32, mods: u32, vk: u32) -> Result<(), u32>;
    fn unregister(&mut self, id: i32);
}

/// Hotkeys on a window: WM_HOTKEY goes to it. Used from the thread that made the window.
pub struct OnWindow(pub HWND);

/// Hotkeys of the calling thread (no window): WM_HOTKEY goes to the thread's message queue.
pub struct OnThread;

fn register_on(hwnd: Option<HWND>, id: i32, mods: u32, vk: u32) -> Result<(), u32> {
    // SAFETY: plain call.
    unsafe { RegisterHotKey(hwnd, id, HOT_KEY_MODIFIERS(mods), vk) }.map_err(|e| crate::win::code(&e).0)
}

impl Registrar for OnWindow {
    fn register(&mut self, id: i32, mods: u32, vk: u32) -> Result<(), u32> {
        register_on(Some(self.0), id, mods, vk)
    }
    fn unregister(&mut self, id: i32) {
        // SAFETY: plain call.
        let _ = unsafe { UnregisterHotKey(Some(self.0), id) };
    }
}

impl Registrar for OnThread {
    fn register(&mut self, id: i32, mods: u32, vk: u32) -> Result<(), u32> {
        register_on(None, id, mods, vk)
    }
    fn unregister(&mut self, id: i32) {
        // SAFETY: plain call.
        let _ = unsafe { UnregisterHotKey(None, id) };
    }
}

/// A key's guard: Ok when it may be registered; Err when the tests' guard refuses it (recorded, so the test that tried
/// fails at its end). Only F13 to F24 may be registered while the guard is on.
pub fn guard_check(text: &str, vk: u32) -> std::io::Result<()> {
    if !base::guard::is_on() || (VK_F13..=VK_F24).contains(&vk) {
        return Ok(());
    }
    Err(base::guard::refuse(&format!("a hotkey other than F13 to F24 ({text}): it would be taken from every program")))
}

/// The two hotkeys as the app keeps them: what is registered, and each one's note in Settings.
pub struct Hotkeys<R: Registrar> {
    registrar: R,
    current: [Option<String>; 2],
    /// Whether Windows has the current key (a key held back is current, not registered).
    registered: [bool; 2],
    problem: [String; 2],
    none_at_all: bool,
}

impl<R: Registrar> Hotkeys<R> {
    pub fn new(registrar: R) -> Hotkeys<R> {
        let none_at_all = std::env::var("AUTOEQSTUDIO_NO_HOTKEYS").is_ok_and(|v| v == "1");
        Hotkeys {
            registrar,
            current: [None, None],
            registered: [false, false],
            problem: [String::new(), String::new()],
            none_at_all,
        }
    }

    /// The key `text` in place of the one registered ("" for none). False when Windows refused it (another program
    /// has it, or it can't be a hotkey); the one before is let go either way (ui\winsys.py's Hotkey.set).
    pub fn set(&mut self, which: Which, text: &str) -> bool {
        let slot = which.slot();
        self.current[slot] = None;
        if std::mem::take(&mut self.registered[slot]) {
            self.registrar.unregister(which.id());
        }
        if text.is_empty() {
            return true;
        }
        let Some((mods, vk)) = to_windows(text) else { return false };
        // (a key that would be taken from every program, the copy you run included: see the module's words)
        let held_back =
            self.none_at_all || (cfg!(debug_assertions) && !base::guard::is_on() && !(VK_F13..=VK_F24).contains(&vk));
        if !held_back {
            if guard_check(text, vk).is_err() || self.registrar.register(which.id(), mods, vk).is_err() {
                return false;
            }
            self.registered[slot] = true;
        }
        self.current[slot] = Some(text.to_owned());
        true
    }

    /// At start: the saved key registered, without saving anything; a refusal is noted for Settings (ui\app.py's
    /// set_hotkey with save false).
    pub fn start(&mut self, which: Which, saved: &str) {
        let ok = self.set(which, saved);
        self.problem[which.slot()] = if ok { String::new() } else { refusal(saved) };
    }

    /// A new key from Settings (_set_key with save): registered, or noted as refused and the saved key registered
    /// again. Gives what to save: the new key, or the saved one when the new was refused.
    pub fn change(&mut self, which: Which, text: &str, saved: &str) -> String {
        let blocks = blocks_a_shortcut(text);
        let ok = blocks.is_none() && self.set(which, text);
        self.problem[which.slot()] = if ok { String::new() } else { blocks.unwrap_or_else(|| refusal(text)) };
        if ok {
            text.to_owned()
        } else {
            self.set(which, saved);
            saved.to_owned()
        }
    }

    /// The poll: a saved key that Windows refused (EQ Switcher still running holds Ctrl+Alt+E, say) is tried again
    /// until it is free. True when it was taken now and its note went.
    pub fn retry(&mut self, which: Which, saved: &str) -> bool {
        let slot = which.slot();
        if self.problem[slot].is_empty() || saved.is_empty() || self.current[slot].as_deref() == Some(saved) {
            return false;
        }
        if self.set(which, saved) {
            self.problem[slot].clear();
            return true;
        }
        false
    }

    /// The note under the key's box in Settings ("" when none).
    pub fn problem(&self, which: Which) -> &str {
        &self.problem[which.slot()]
    }

    /// The key registered now.
    pub fn current(&self, which: Which) -> Option<&str> {
        self.current[which.slot()].as_deref()
    }

    /// Both let go (at quit).
    pub fn release(&mut self) {
        for which in Which::BOTH {
            self.set(which, "");
        }
    }
}

impl<R: Registrar> Drop for Hotkeys<R> {
    fn drop(&mut self) {
        self.release();
    }
}
