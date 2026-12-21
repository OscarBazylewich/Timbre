//! The numbers the automatic read draws to read the dB labels that the text reader misses (trace_digits.number,
//! which 1.7.17 drew with Qt), drawn with fontdue from Windows' own font files (spikes\S9-digits\DECISION.md, the
//! chosen look): the fonts are read only, from the folder the app is given (base's places' fonts place), once per run
//! of the app and only when the first number is needed; each number is drawn once per run.
//!
//! 1.7.17 draws the text in black on a white Grayscale8 picture `px × len + 8` wide and `2 × px` high, the baseline at
//! row `int(1.5 × px)`, the pen from x = 4, and keeps `1 − gray / 255` cut to the rows and columns holding a value
//! over 0.2. The same here: each glyph at the pen's whole pixel, the pen moved by whole-pixel advances and the font's
//! kerning pairs (as Qt's hinting font engine draws), each glyph darkening what is there, the gray kept as whole
//! levels.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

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

impl Digits {
    /// The number as trace_digits gives it: 1 − gray / 255 in float32 (gray = 255 − ink), rows top first.
    pub fn values(&self) -> Vec<f32> {
        self.ink.iter().map(|&i| 1.0f32 - f32::from(255 - i) / 255.0f32).collect()
    }
}

/// The numbers drawn so far, by text, font and size (None: nothing to draw).
type Drawn = HashMap<(String, String, u32), Option<Arc<Digits>>>;

/// The four fonts, read once, and the numbers drawn so far.
pub struct Drawer {
    fonts: Vec<(&'static str, fontdue::Font)>,
    drawn: Mutex<Drawn>,
}

impl Drawer {
    /// Each font of FONTS read from `folder`, Windows' font folder; a font that is missing or can't be read is left
    /// out (its name in the error only when none is left).
    pub fn from_folder(folder: &Path) -> Result<Drawer, String> {
        let mut fonts = Vec::new();
        let mut missing = Vec::new();
        for (name, file) in FONTS {
            let read = std::fs::read(folder.join(file)).map_err(|e| e.to_string()).and_then(|bytes| {
                fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default()).map_err(str::to_string)
            });
            match read {
                Ok(font) => fonts.push((name, font)),
                Err(e) => missing.push(format!("{name} ({file}: {e})")),
            }
        }
        if fonts.is_empty() {
            return Err(format!("no font to draw numbers with: {}", missing.join(", ")));
        }
        Ok(Drawer { fonts, drawn: Mutex::new(HashMap::new()) })
    }

    /// The fonts that were read, in FONTS' order.
    pub fn names(&self) -> Vec<&'static str> {
        self.fonts.iter().map(|(name, _)| *name).collect()
    }

    /// `text` drawn in `font` at `px` pixels (the em size, as QFont::setPixelSize), cut to its ink, drawn once per
    /// run; None for a font that wasn't read, a character the font lacks, or nothing over 0.2.
    pub fn number(&self, text: &str, font: &str, px: u32) -> Option<Arc<Digits>> {
        let key = (text.to_owned(), font.to_owned(), px);
        if let Some(d) = self.drawn.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
            return d.clone();
        }
        let d = self.draw(text, font, px, true).map(Arc::new);
        self.drawn.lock().unwrap_or_else(|e| e.into_inner()).insert(key, d.clone());
        d
    }

    /// The drawing itself, with or without the font's kerning pairs (the checks compare the two).
    pub fn draw(&self, text: &str, font: &str, px: u32, kerning: bool) -> Option<Digits> {
        let font = &self.fonts.iter().find(|(name, _)| *name == font)?.1;
        if px == 0 || text.is_empty() || text.chars().any(|c| !font.has_glyph(c)) {
            return None;
        }
        let n = text.chars().count();
        let (w, h) = (px as usize * n + 8, 2 * px as usize);
        let baseline = (1.5 * f64::from(px)) as i64;
        let size = px as f32;
        // (the paper left, 1 − ink: each glyph darkens what is there, as QPainter's "source over" does)
        let mut paper = vec![1.0f32; w * h];
        let mut pen = 4.0f32;
        let mut before: Option<char> = None;
        for c in text.chars() {
            if kerning {
                pen += before.and_then(|b| font.horizontal_kern(b, c, size)).unwrap_or(0.0);
            }
            let (m, cover) = font.rasterize(c, size);
            let left = pen.round() as i64 + m.xmin as i64;
            let top = baseline - (m.ymin as i64 + m.height as i64);
            for y in 0..m.height {
                for x in 0..m.width {
                    let c = f32::from(cover[y * m.width + x]) / 255.0;
                    let (gx, gy) = (left + x as i64, top + y as i64);
                    if c > 0.0 && (0..w as i64).contains(&gx) && (0..h as i64).contains(&gy) {
                        paper[gy as usize * w + gx as usize] *= 1.0 - c;
                    }
                }
            }
            pen += m.advance_width.round();
            before = Some(c);
        }
        // (the picture holds whole gray levels, as Qt's Grayscale8)
        let ink: Vec<u8> = paper.iter().map(|p| 255 - (p.clamp(0.0, 1.0) * 255.0).round() as u8).collect();
        cut(&ink, w, h)
    }
}

/// The part of a w × h picture that holds every value over 0.2, as trace_digits cuts it (in its float32 numbers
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

/// The drawn numbers for the app's run: the fonts folder it was given, its fonts read at the first number asked for
/// (most reads never ask), kept for the run. No folder, or no font read there: no drawn numbers, and the text
/// reader's labels stand.
pub struct DrawnNumbers {
    folder: Option<PathBuf>,
    drawer: OnceLock<Option<Drawer>>,
}

impl DrawnNumbers {
    pub fn new(folder: Option<PathBuf>) -> DrawnNumbers {
        DrawnNumbers { folder, drawer: OnceLock::new() }
    }

    /// The drawer, its fonts read at the first call.
    pub fn drawer(&self) -> Option<&Drawer> {
        self.drawer.get_or_init(|| self.folder.as_deref().and_then(|f| Drawer::from_folder(f).ok())).as_ref()
    }
}
