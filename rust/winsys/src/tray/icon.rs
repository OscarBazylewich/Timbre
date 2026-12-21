//! The app's icon in the tray and on its balloons (SH-TR-01, SH-IC-01): three white sliders on a rounded square, blue
//! while the playing device has an EQ on, grey otherwise. The pictures are 1.7.17's own, recorded once from
//! python-final's icons.app_icon by G5 (rust\app\icons, blue and grey at 16 to 256 px). The program builds them in
//! (the installed app has no such folder; the app's own crate may, winsys may not) and gives them as `Assets`; the
//! tray refuses to start without them, and hands Windows the size it asks for.

use windows::Win32::UI::WindowsAndMessaging::{CreateIconFromResourceEx, HICON, LR_DEFAULTCOLOR};

/// The sizes recorded (px): Windows' small icon at 100 % to 300 % scaling, and the large ones.
pub const SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];

/// What the tray draws with: the icon's PNG pictures, given by the program, and the menu's fonts.
#[derive(Clone, Debug, Default)]
pub struct Assets {
    /// (size in px, on: blue, the PNG file's bytes).
    pub icons: Vec<(u32, bool, Vec<u8>)>,
    /// The menu's fonts, .woff2 files: Poppins Regular and SemiBold, built in (`new`); none: Segoe UI.
    pub fonts: Vec<&'static [u8]>,
}

impl Assets {
    /// The icon's pictures the program gives (G5's files: "blue-20.png" is (20, true, its bytes)), with the built-in
    /// Poppins for the menu.
    pub fn new(icons: Vec<(u32, bool, Vec<u8>)>) -> Assets {
        Assets { icons, fonts: super::font::POPPINS.to_vec() }
    }

    /// Whether there is a picture of each colour: the tray starts only then.
    pub fn has_icons(&self) -> bool {
        [true, false].iter().all(|on| self.icons.iter().any(|(_, o, _)| o == on))
    }

    /// The picture for a place `size` px wide: that size, else the next larger one (Windows makes it smaller), else
    /// the largest.
    pub fn picture(&self, size: u32, on: bool) -> Option<(u32, &[u8])> {
        let mut mine: Vec<(u32, &[u8])> =
            self.icons.iter().filter(|(_, o, _)| *o == on).map(|(s, _, b)| (*s, b.as_slice())).collect();
        mine.sort_by_key(|(s, _)| *s);
        mine.iter().find(|(s, _)| *s >= size).or(mine.last()).copied()
    }

    pub fn font_files(&self) -> Vec<&[u8]> {
        self.fonts.clone()
    }
}

/// An icon Windows draws, `size` px square, from the picture for that size (a PNG: Windows has read PNG icons since
/// Vista). None when there is no picture or Windows refuses it.
pub fn hicon(assets: &Assets, size: u32, on: bool) -> Option<HICON> {
    let (_, png) = assets.picture(size, on)?;
    // SAFETY: Windows reads `png` during the call only. (0x30000: the version of icon data Windows asks for)
    unsafe { CreateIconFromResourceEx(png, true, 0x0003_0000, size as i32, size as i32, LR_DEFAULTCOLOR) }.ok()
}
