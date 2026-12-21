//! The app's icon in the tray and on its balloons (SH-TR-01, SH-IC-01): three white sliders on a rounded square, blue
//! while the playing device has an EQ on, grey otherwise. The pictures are 1.7.17's own, recorded once from
//! python-final's icons.app_icon by G5 (rust\app\icons, blue and grey at 16 to 256 px): the tray takes them as
//! `Assets` from the program, with the menu's fonts, and hands Windows the size it asks for.

use std::io;
use std::path::Path;

use windows::Win32::UI::WindowsAndMessaging::{CreateIconFromResourceEx, HICON, LR_DEFAULTCOLOR};

/// The sizes recorded (px): Windows' small icon at 100 % to 300 % scaling, and the large ones.
pub const SIZES: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];

/// What the tray draws with, given by the program: the icon's PNG pictures and Poppins' .woff2 files.
#[derive(Clone, Debug, Default)]
pub struct Assets {
    /// (size in px, on: blue, the PNG file's bytes).
    pub icons: Vec<(u32, bool, Vec<u8>)>,
    /// Poppins Regular and SemiBold (web\src\theme\fonts); none: the menu is drawn in Segoe UI.
    pub fonts: Vec<Vec<u8>>,
}

impl Assets {
    /// The pictures read from a folder of G5's files ("blue-20.png", "grey-20.png", …) and the two fonts from the
    /// page's fonts folder. A missing picture or font is left out.
    pub fn from_folders(icons: &Path, fonts: &Path) -> io::Result<Assets> {
        let mut out = Assets::default();
        for size in SIZES {
            for (on, colour) in [(true, "blue"), (false, "grey")] {
                if let Ok(bytes) = std::fs::read(icons.join(format!("{colour}-{size}.png"))) {
                    out.icons.push((size, on, bytes));
                }
            }
        }
        for name in ["Poppins-Regular.woff2", "Poppins-SemiBold.woff2"] {
            if let Ok(bytes) = std::fs::read(fonts.join(name)) {
                out.fonts.push(bytes);
            }
        }
        if out.icons.is_empty() {
            return Err(io::Error::new(io::ErrorKind::NotFound, format!("no icon pictures in {}", icons.display())));
        }
        Ok(out)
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
        self.fonts.iter().map(Vec::as_slice).collect()
    }
}

/// An icon Windows draws, `size` px square, from the picture for that size (a PNG: Windows has read PNG icons since
/// Vista). None when there is no picture or Windows refuses it.
pub fn hicon(assets: &Assets, size: u32, on: bool) -> Option<HICON> {
    let (_, png) = assets.picture(size, on)?;
    // SAFETY: Windows reads `png` during the call only. (0x30000: the version of icon data Windows asks for)
    unsafe { CreateIconFromResourceEx(png, true, 0x0003_0000, size as i32, size as i32, LR_DEFAULTCOLOR) }.ok()
}
