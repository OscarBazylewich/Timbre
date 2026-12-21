//! The tray menu's colours: the page's own (web\src\theme\tokens.css and controls.css's menu rules, demo J's tray
//! menu), light or dark as Windows' app mode, and Windows' own colours in a contrast theme (as the page's
//! forced-colors block). The see-through tokens are laid over the menu's colour here, as the page draws them:
//! --menu is color-mix(in oklab, #fafafa 92%, black) in light and color-mix(in oklab, #0a0a0b 92%, white) in dark;
//! --line (black 9 %, white 7 %) and --subtle-hover (8 %) over it. Worked out by script with CSS Color 4's oklab
//! (2026-12-20); Edge may round a channel by one.

use windows::Win32::Graphics::Gdi::{
    COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_HOTLIGHT, COLOR_WINDOW, COLOR_WINDOWTEXT, GetSysColor, SYS_COLOR_INDEX,
};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};

use crate::registry::{Hive, Registry};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Light,
    Dark,
    Contrast,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Light => "light",
            Mode::Dark => "dark",
            Mode::Contrast => "contrast",
        }
    }

    pub fn from_name(name: &str) -> Option<Mode> {
        match name {
            "light" => Some(Mode::Light),
            "dark" => Some(Mode::Dark),
            "contrast" => Some(Mode::Contrast),
            _ => None,
        }
    }
}

/// An sRGB colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    const fn hex(v: u32) -> Rgb {
        Rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
    }

    /// Windows' COLORREF (0x00bbggrr).
    pub fn colorref(self) -> u32 {
        self.0 as u32 | (self.1 as u32) << 8 | (self.2 as u32) << 16
    }

    pub fn of_colorref(c: u32) -> Rgb {
        Rgb(c as u8, (c >> 8) as u8, (c >> 16) as u8)
    }
}

/// The colours one menu is drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colours {
    /// The menu's background (--menu).
    pub menu: Rgb,
    /// Its border and separators (--line over --menu).
    pub line: Rgb,
    /// An item's text (--ink).
    pub ink: Rgb,
    /// The heading, a note, the hotkey column (--ink2: controls.css takes it for a menu's gray words, 4.5:1).
    pub ink2: Rgb,
    /// The EQ in use and its tick (--accent-text).
    pub chosen: Rgb,
    /// The row under the pointer or the keys (--subtle-hover over --menu; Highlight in a contrast theme).
    pub hover: Rgb,
    /// An item's text on that row (--ink; HighlightText in a contrast theme).
    pub hover_ink: Rgb,
}

pub const LIGHT: Colours = Colours {
    menu: Rgb::hex(0xe0e0e0),
    line: Rgb::hex(0xcccccc),
    ink: Rgb::hex(0x17171a),
    ink2: Rgb::hex(0x56565e),
    chosen: Rgb::hex(0x5a31a8),
    hover: Rgb::hex(0xcecece),
    hover_ink: Rgb::hex(0x17171a),
};

pub const DARK: Colours = Colours {
    menu: Rgb::hex(0x19191a),
    line: Rgb::hex(0x29292a),
    ink: Rgb::hex(0xececef),
    ink2: Rgb::hex(0xa0a0a9),
    chosen: Rgb::hex(0xdcc4ff),
    hover: Rgb::hex(0x2b2b2c),
    hover_ink: Rgb::hex(0xececef),
};

fn system(index: SYS_COLOR_INDEX) -> Rgb {
    // SAFETY: plain call.
    Rgb::of_colorref(unsafe { GetSysColor(index) })
}

/// The colours of a contrast theme (the page's forced-colors block): Canvas, CanvasText, LinkText, Highlight and
/// HighlightText are Windows' COLOR_WINDOW, COLOR_WINDOWTEXT, COLOR_HOTLIGHT, COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT.
pub fn contrast() -> Colours {
    Colours {
        menu: system(COLOR_WINDOW),
        line: system(COLOR_WINDOWTEXT),
        ink: system(COLOR_WINDOWTEXT),
        ink2: system(COLOR_WINDOWTEXT),
        chosen: system(COLOR_HOTLIGHT),
        hover: system(COLOR_HIGHLIGHT),
        hover_ink: system(COLOR_HIGHLIGHTTEXT),
    }
}

pub fn colours(mode: Mode) -> Colours {
    match mode {
        Mode::Light => LIGHT,
        Mode::Dark => DARK,
        Mode::Contrast => contrast(),
    }
}

/// Where Windows keeps the app mode (Settings › Personalization › Colors, "Choose your app mode"), read only.
pub const APP_MODE_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
pub const APP_MODE_VALUE: &str = "AppsUseLightTheme";

/// Whether Windows has a contrast theme on now.
pub fn contrast_on() -> bool {
    let mut hc = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    // SAFETY: `hc` is the size the call is told.
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            Some((&mut hc as *mut HIGHCONTRASTW).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    read.is_ok() && hc.dwFlags.contains(HCF_HIGHCONTRASTON)
}

/// Windows' choice now: a contrast theme, else the app mode (AppsUseLightTheme: 0 is dark; light when missing), as
/// the page follows it through Tauri and 1.7.17's theme.py does.
pub fn windows_mode(registry: &dyn Registry) -> Mode {
    if contrast_on() {
        return Mode::Contrast;
    }
    match registry.value(Hive::CurrentUser, APP_MODE_KEY, APP_MODE_VALUE).and_then(|v| v.int()) {
        Some(0) => Mode::Dark,
        _ => Mode::Light,
    }
}
