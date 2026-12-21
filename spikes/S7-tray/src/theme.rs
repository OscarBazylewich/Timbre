//! The tray menu's colours: the page's own (web\src\theme\tokens.css and controls.css's menu rules, demo J's tray
//! menu), light or dark as Windows' app mode, and Windows' own colours in a contrast theme (as the page's
//! forced-colors block). The see-through tokens are laid over the menu's colour here, as the page draws them:
//! --menu is color-mix(in oklab, #fafafa 92%, black) in light and color-mix(in oklab, #0a0a0b 92%, white) in dark;
//! --line (black 9 %, white 7 %) and --subtle-hover (8 %) over it. Worked out by script with CSS Color 4's oklab
//! (2026-12-20); Edge may round a channel by one.

use windows::Win32::Graphics::Gdi::{
    COLOR_HIGHLIGHT, COLOR_HIGHLIGHTTEXT, COLOR_HOTLIGHT, COLOR_WINDOW, COLOR_WINDOWTEXT, GetSysColor, SYS_COLOR_INDEX,
};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETHIGHCONTRAST, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows::core::w;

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

    fn of_colorref(c: u32) -> Rgb {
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

/// Windows' choice now: a contrast theme, else the app mode (Settings › Personalization › Colors, "Choose your app
/// mode": AppsUseLightTheme, read only), as the page follows it through Tauri and 1.7.17's theme.py does.
pub fn windows_mode() -> Mode {
    let mut hc = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    let read = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            Some((&mut hc as *mut HIGHCONTRASTW).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    if read.is_ok() && hc.dwFlags.contains(HCF_HIGHCONTRASTON) {
        return Mode::Contrast;
    }
    let mut light = 1u32;
    let mut size = 4u32;
    let got = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut light as *mut u32).cast()),
            Some(&mut size),
        )
    };
    if got.is_ok() && light == 0 { Mode::Dark } else { Mode::Light }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// WCAG's contrast ratio of two colours.
    fn ratio(a: Rgb, b: Rgb) -> f64 {
        let lum = |c: Rgb| {
            let ch = |v: u8| {
                let v = v as f64 / 255.0;
                if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * ch(c.0) + 0.7152 * ch(c.1) + 0.0722 * ch(c.2)
        };
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    #[test]
    fn every_word_of_the_menu_keeps_4_5_to_1_on_its_row_in_light_and_dark() {
        for (name, c) in [("light", LIGHT), ("dark", DARK)] {
            for (what, ink) in [("ink", c.ink), ("ink2", c.ink2), ("chosen", c.chosen)] {
                for (on, bg) in [("menu", c.menu), ("hover", c.hover)] {
                    let r = ratio(ink, bg);
                    assert!(r >= 4.5, "{name}: {what} on {on} is {r:.2}:1");
                }
            }
        }
    }

    #[test]
    fn colorref_is_windows_order() {
        assert_eq!(Rgb(0x12, 0x34, 0x56).colorref(), 0x0056_3412);
        assert_eq!(Rgb::of_colorref(0x0056_3412), Rgb(0x12, 0x34, 0x56));
    }
}
