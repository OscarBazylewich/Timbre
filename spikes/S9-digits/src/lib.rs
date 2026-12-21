//! Spike S9: the numbers 1.7.17's automatic read draws to read the dB labels that the text reader misses
//! (app\ui\trace_digits.py's `number`, called by trace_auto.drawn_labels), drawn here with fontdue from Windows' own
//! font files, which are only read (never copied into the project).
//!
//! 1.7.17 draws `text` with QPainter in black on a white Grayscale8 picture `px * len + 8` wide and `2 * px` high,
//! the baseline at row `int(1.5 * px)`, the pen starting at x = 4, then keeps `1 - gray / 255` cut to the rows and
//! columns that hold a value over 0.2. `number` gives the same: `ink` is `255 - gray`, so `ink / 255` is 1.7.17's
//! array.

use std::path::{Path, PathBuf};

/// trace_auto.DRAWN_FONTS, each with the file Windows keeps its regular weight in.
pub const FONTS: [(&str, &str); 4] =
    [("Arial", "arial.ttf"), ("Segoe UI", "segoeui.ttf"), ("Verdana", "verdana.ttf"), ("Tahoma", "tahoma.ttf")];

/// A drawn number, cut to its ink: `height` rows of `width` values, 0 (paper) to 255 (ink).
#[derive(Clone, Debug, PartialEq)]
pub struct Digits {
    pub height: usize,
    pub width: usize,
    pub ink: Vec<u8>,
}

/// Where each glyph after the first starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pen {
    /// The pen moves by the font's exact advances; each glyph is drawn at the whole pixel nearest the pen.
    Nearest,
    /// Each advance rounded to whole pixels first, as a hinting font engine does.
    Whole,
    /// The exact advances, and each glyph moved by the pen's fraction of a pixel (linear interpolation).
    Exact,
}

/// How a number is drawn: the measured choice is `Look::CHOSEN` (DECISION.md).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub pen: Pen,
    /// The font's kerning pairs (fontdue reads the `kern` table only).
    pub kerning: bool,
    /// Coverage c (0 to 1) becomes c^(1 / gamma): above 1 the edges get darker.
    pub gamma: f32,
}

impl Look {
    /// Whole-pixel advances and the kerning pairs, as Qt's hinting font engine draws: of the looks tried, the most
    /// like 1.7.17's numbers.
    pub const CHOSEN: Look = Look { pen: Pen::Whole, kerning: true, gamma: 1.0 };
}

/// The four fonts, read once.
pub struct Drawer {
    fonts: Vec<(&'static str, fontdue::Font)>,
}

/// Windows' font folder: %WINDIR%\Fonts.
pub fn windows_fonts() -> PathBuf {
    let windir = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
    Path::new(&windir).join("Fonts")
}

impl Drawer {
    /// Each font of FONTS read from `folder`; a font that is missing or can't be read is left out (its name in the
    /// error only when none is left).
    pub fn from_folder(folder: &Path) -> Result<Drawer, String> {
        Drawer::prepared_for(folder, fontdue::FontSettings::default().scale)
    }

    /// The same, with fontdue's outlines prepared for `scale` px (fontdue: larger glyphs "look worse").
    pub fn prepared_for(folder: &Path, scale: f32) -> Result<Drawer, String> {
        let settings = fontdue::FontSettings { scale, ..fontdue::FontSettings::default() };
        let mut fonts = Vec::new();
        let mut missing = Vec::new();
        for (name, file) in FONTS {
            let read = std::fs::read(folder.join(file))
                .map_err(|e| e.to_string())
                .and_then(|bytes| fontdue::Font::from_bytes(bytes, settings).map_err(str::to_string));
            match read {
                Ok(font) => fonts.push((name, font)),
                Err(e) => missing.push(format!("{name} ({file}: {e})")),
            }
        }
        if fonts.is_empty() {
            return Err(format!("no font to draw numbers with: {}", missing.join(", ")));
        }
        Ok(Drawer { fonts })
    }

    /// The fonts that were read, in FONTS' order.
    pub fn names(&self) -> Vec<&'static str> {
        self.fonts.iter().map(|(name, _)| *name).collect()
    }

    /// `text` drawn in `font` at `px` pixels (the em size, as QFont::setPixelSize), cut to its ink; None for a font
    /// that wasn't read, a character the font lacks, or nothing over 0.2.
    pub fn number(&self, text: &str, font: &str, px: u32, look: Look) -> Option<Digits> {
        let font = &self.fonts.iter().find(|(name, _)| *name == font)?.1;
        if px == 0 || text.is_empty() || text.chars().any(|c| !font.has_glyph(c)) {
            return None;
        }
        let n = text.chars().count();
        let (w, h) = (px as usize * n + 8, 2 * px as usize);
        let baseline = (1.5 * px as f64) as i64;
        let size = px as f32;
        // (paper left: 1 - ink, so each glyph darkens what is there, as QPainter's "source over" does)
        let mut paper = vec![1.0f32; w * h];
        let mut pen = 4.0f32;
        let mut before: Option<char> = None;
        for c in text.chars() {
            if look.kerning {
                pen += before.and_then(|b| font.horizontal_kern(b, c, size)).unwrap_or(0.0);
            }
            let (m, cover) = font.rasterize(c, size);
            let (start, frac) = match look.pen {
                Pen::Nearest | Pen::Whole => (pen.round(), 0.0),
                Pen::Exact => (pen.floor(), pen - pen.floor()),
            };
            let left = start as i64 + m.xmin as i64;
            let top = baseline - (m.ymin as i64 + m.height as i64);
            // (with a fraction, a glyph spreads over one more column: each column takes 1 - frac of its own value
            // and frac of the one to its left)
            let cols = m.width + usize::from(frac > 0.0);
            for y in 0..m.height {
                for x in 0..cols {
                    let own = if x < m.width { cover[y * m.width + x] as f32 / 255.0 } else { 0.0 };
                    let prev = if x > 0 { cover[y * m.width + x - 1] as f32 / 255.0 } else { 0.0 };
                    let c = (own * (1.0 - frac) + prev * frac).powf(1.0 / look.gamma);
                    let (gx, gy) = (left + x as i64, top + y as i64);
                    if c > 0.0 && (0..w as i64).contains(&gx) && (0..h as i64).contains(&gy) {
                        paper[gy as usize * w + gx as usize] *= 1.0 - c;
                    }
                }
            }
            pen += match look.pen {
                Pen::Whole => m.advance_width.round(),
                Pen::Nearest | Pen::Exact => m.advance_width,
            };
            before = Some(c);
        }
        // (the picture holds whole gray levels, as Qt's Grayscale8)
        let ink: Vec<u8> = paper.iter().map(|p| 255 - (p.clamp(0.0, 1.0) * 255.0).round() as u8).collect();
        cut(&ink, w, h)
    }
}

/// The part of a w x h picture that holds every value over 0.2, as trace_digits cuts it (in its float32 numbers
/// 51 / 255 is not over 0.2, 52 / 255 is).
fn cut(ink: &[u8], w: usize, h: usize) -> Option<Digits> {
    let dark = |x: usize, y: usize| ink[y * w + x] > 51;
    let rows: Vec<usize> = (0..h).filter(|&y| (0..w).any(|x| dark(x, y))).collect();
    let cols: Vec<usize> = (0..w).filter(|&x| (0..h).any(|y| dark(x, y))).collect();
    let (&y0, &y1, &x0, &x1) = (rows.first()?, rows.last()?, cols.first()?, cols.last()?);
    let (height, width) = (y1 - y0 + 1, x1 - x0 + 1);
    let mut out = Vec::with_capacity(height * width);
    for y in y0..=y1 {
        out.extend_from_slice(&ink[y * w + x0..y * w + x1 + 1]);
    }
    Some(Digits { height, width, ink: out })
}
