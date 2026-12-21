//! A part of the picture given to the text reader by the automatic read (trace_auto.read_strip): cut in whole pixels,
//! enlarged k times with SciPy's cubic zoom in one of three treatments (its own colours; dark text on white, "gray";
//! its own colours with the edges made stronger, "sharp"), with 24 px of edge, and as several copies side by side when
//! asked (the text reader often reads no word of two digits alone, but reads a line of them); the words come back at
//! their place in the picture. The tests stand in for the whole of it (`Strips`), as the Python tests replace
//! read_strip; the app reads through `Reading`, which keeps the reader's words for each picture it was given, so the
//! up to 10 reads of one automatic read read each part once.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Mutex;

use base::text_reader::{ReadError, Word};

use super::ndimage::{f32_of, gaussian_3, median_f32, percentile_f32, zoom_cubic};
use crate::core_axes::{py_max, py_min};
use crate::labels::{Part, Reader};
use crate::picture::Rgb;

/// The edge around the enlarged part, in its pixels.
const PAD: usize = 24;
/// The longest side of the enlarged part (all copies together).
const BIG_SIDE: f64 = 6000.0;

/// How a part is given to the reader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Treatment {
    /// Its own colours, enlarged.
    Plain,
    /// Dark text on white: each pixel's distance from the part's median colour.
    Gray,
    /// Its own colours with the edges made stronger (the dB labels of a real page at 75 % size, 6 px high, were read
    /// so and in no other way).
    Sharp,
}

/// A part read by the automatic read: x0..x1, y0..y1 in the picture (cut to whole pixels), enlarged k times (at most
/// to 6,000 px), `copies` side by side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Strip {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    pub k: f64,
    pub how: Treatment,
    pub copies: usize,
}

/// A word read in a part, at its place in the picture, and the copy it was read in (0 with one copy).
#[derive(Clone, Debug, PartialEq)]
pub struct StripWord {
    pub word: Word,
    pub copy: usize,
}

/// What reads the parts of the automatic read: `Reading` in the app; a stand-in in the tests.
pub trait Strips: Sync {
    fn read(&self, rgb: &Rgb, strip: Strip) -> Result<Vec<StripWord>, ReadError>;
}

/// The app's reading of the parts: read_strip with a text reader, the reader's words kept for each picture it was
/// given (by its size and its bytes' hash, as auto_read keeps them).
pub struct Reading<'a> {
    reader: &'a dyn Reader,
    kept: Mutex<HashMap<(usize, usize, u64), Vec<Word>>>,
}

impl<'a> Reading<'a> {
    pub fn new(reader: &'a dyn Reader) -> Reading<'a> {
        Reading { reader, kept: Mutex::new(HashMap::new()) }
    }
}

impl Reader for Reading<'_> {
    fn words(&self, part: &Part, rgb: &[u8], width: usize, height: usize) -> Result<Vec<Word>, ReadError> {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        rgb.hash(&mut h);
        let key = (width, height, h.finish());
        if let Some(ws) = self.kept.lock().unwrap_or_else(|e| e.into_inner()).get(&key) {
            return Ok(ws.clone());
        }
        // (an error isn't kept: the next read asks again)
        let ws = self.reader.words(part, rgb, width, height)?;
        self.kept.lock().unwrap_or_else(|e| e.into_inner()).insert(key, ws.clone());
        Ok(ws)
    }
}

impl Strips for Reading<'_> {
    fn read(&self, rgb: &Rgb, strip: Strip) -> Result<Vec<StripWord>, ReadError> {
        read_strip(rgb, self, strip)
    }
}

/// The name a reader's stand-in finds a part's words by (with its place and enlargement).
fn treatment_name(how: Treatment, copies: usize) -> &'static str {
    match (how, copies > 1) {
        (Treatment::Plain, false) => "cubic",
        (Treatment::Gray, false) => "cubic gray",
        (Treatment::Sharp, false) => "cubic sharp",
        (Treatment::Plain, true) => "cubic copies",
        (Treatment::Gray, true) => "cubic gray copies",
        (Treatment::Sharp, true) => "cubic sharp copies",
    }
}

/// The part as the reader gets it: its RGB bytes, width and height, the part of the picture it was cut from (x0, y0,
/// x1, y1, whole pixels), the enlargement made (k), one copy's width and the distance from one copy to the next (in
/// its pixels).
pub struct Enlarged {
    pub rgb: Vec<u8>,
    pub width: usize,
    pub height: usize,
    pub part: (usize, usize, usize, usize),
    pub k: f64,
    pub copy_width: usize,
    pub step: usize,
}

/// The enlarged part read_strip gives the reader (also for the checks of its pixels against 1.7.17's); None for a
/// part under 8 × 4 px.
pub fn enlarge(rgb: &Rgb, s: Strip) -> Option<Enlarged> {
    let (w, h) = (rgb.width as i64, rgb.height as i64);
    let x0 = (s.x0 as i64).max(0);
    let y0 = (s.y0 as i64).max(0);
    let x1 = (s.x1.ceil() as i64).min(w);
    let y1 = (s.y1.ceil() as i64).min(h);
    if x1 - x0 < 8 || y1 - y0 < 4 {
        return None;
    }
    let (x0, y0, x1, y1) = (x0 as usize, y0 as usize, x1 as usize, y1 as usize);
    let (pw, ph) = (x1 - x0, y1 - y0);
    let copies = s.copies.max(1);
    let k = py_max(1.0, py_min(s.k, BIG_SIDE / pw.max(ph) as f64 / copies as f64));
    // the part's channels in float32, and its median colour
    let mut chans: Vec<Vec<f32>> = (0..3).map(|_| Vec::with_capacity(pw * ph)).collect();
    for y in y0..y1 {
        for x in x0..x1 {
            let p = rgb.at(x, y);
            for c in 0..3 {
                chans[c].push(f32::from(p[c]));
            }
        }
    }
    let bgc: Vec<f32> = chans.iter().map(|ch| median_f32(&mut ch.clone())).collect();
    let fill_of = |bgc: &[f32]| -> [u8; 3] { [0, 1, 2].map(|c| bgc[c].round_ties_even().clamp(0.0, 255.0) as u8) };
    let (big, bw, bh, fill): (Vec<u8>, usize, usize, [u8; 3]) = match s.how {
        Treatment::Gray => {
            let dd: Vec<f32> = (0..pw * ph)
                .map(|i| {
                    let (r, g, b) = (chans[0][i] - bgc[0], chans[1][i] - bgc[1], chans[2][i] - bgc[2]);
                    (r * r + g * g + b * b).sqrt()
                })
                .collect();
            let top = f32_of(py_max(40.0, f64::from(percentile_f32(&mut dd.clone(), 99.5))));
            let paper: Vec<f32> = dd.iter().map(|&d| 255.0f32 * (1.0f32 - (d / top).clamp(0.0, 1.0))).collect();
            let (z, bw, bh) = zoom_cubic(&paper, pw, ph, k);
            let mut out = Vec::with_capacity(z.len() * 3);
            for v in z {
                let g = v.clamp(0.0, 255.0) as u8;
                out.extend_from_slice(&[g, g, g]);
            }
            (out, bw, bh, [255, 255, 255])
        }
        Treatment::Plain | Treatment::Sharp => {
            let mut zoomed = Vec::with_capacity(3);
            let (mut bw, mut bh) = (0, 0);
            for ch in &chans {
                let (z, zw, zh) = zoom_cubic(ch, pw, ph, k);
                (bw, bh) = (zw, zh);
                zoomed.push(z);
            }
            if s.how == Treatment::Sharp {
                for z in &mut zoomed {
                    let soft = gaussian_3(z, bw, bh);
                    for (v, s) in z.iter_mut().zip(&soft) {
                        *v += 1.5f32 * (*v - s);
                    }
                }
            }
            let mut out = Vec::with_capacity(bw * bh * 3);
            for i in 0..bw * bh {
                for z in &zoomed {
                    out.push(z[i].clamp(0.0, 255.0) as u8);
                }
            }
            (out, bw, bh, fill_of(&bgc))
        }
    };
    if copies <= 1 {
        // (the edge: the enlarged part's own edge pixels repeated, as NumPy's pad "edge")
        let (ow, oh) = (bw + 2 * PAD, bh + 2 * PAD);
        let mut out = Vec::with_capacity(ow * oh * 3);
        for y in 0..oh {
            let sy = y.saturating_sub(PAD).min(bh.saturating_sub(1));
            for x in 0..ow {
                let sx = x.saturating_sub(PAD).min(bw.saturating_sub(1));
                let i = (sy * bw + sx) * 3;
                out.extend_from_slice(&big[i..i + 3]);
            }
        }
        return Some(Enlarged { rgb: out, width: ow, height: oh, part: (x0, y0, x1, y1), k, copy_width: bw, step: 0 });
    }
    let step = bw + 8.max(bh / 2);
    let (ow, oh) = (step * (copies - 1) + bw + 2 * PAD, bh + 2 * PAD);
    let mut out = fill.repeat(ow * oh);
    for i in 0..copies {
        for y in 0..bh {
            let at = ((PAD + y) * ow + PAD + i * step) * 3;
            out[at..at + bw * 3].copy_from_slice(&big[y * bw * 3..(y + 1) * bw * 3]);
        }
    }
    Some(Enlarged { rgb: out, width: ow, height: oh, part: (x0, y0, x1, y1), k, copy_width: bw, step })
}

/// The words in a part of the picture, in picture coordinates (trace_auto.read_strip). With copies, the words of
/// each copy come back at the part's own place, each with its copy; a word across two copies is left out.
pub fn read_strip(rgb: &Rgb, reader: &dyn Reader, s: Strip) -> Result<Vec<StripWord>, ReadError> {
    let Some(e) = enlarge(rgb, s) else { return Ok(Vec::new()) };
    let (x0, y0, x1, y1) = e.part;
    let part = Part { x0, y0, x1, y1, scale: s.k, k: e.k, treatment: treatment_name(s.how, s.copies) };
    let words = reader.words(&part, &e.rgb, e.width, e.height)?;
    let (k, pad) = (e.k, PAD as f64);
    let (fx, fy) = (x0 as f64, y0 as f64);
    if s.copies <= 1 {
        return Ok(words
            .into_iter()
            .map(|w| StripWord {
                word: Word {
                    x0: fx + (w.x0 - pad) / k,
                    x1: fx + (w.x1 - pad) / k,
                    y0: fy + (w.y0 - pad) / k,
                    y1: fy + (w.y1 - pad) / k,
                    text: w.text,
                },
                copy: 0,
            })
            .collect());
    }
    let (step, cw) = (e.step as f64, e.copy_width as f64);
    Ok(words
        .into_iter()
        .filter_map(|w| {
            let i = (((w.x0 + w.x1) / 2.0 - pad) / step).floor();
            let dx = pad + i * step;
            if !(0.0 <= i && i < s.copies as f64) || w.x0 < dx - 2.0 || w.x1 > dx + cw + 2.0 {
                return None;
            }
            Some(StripWord {
                word: Word {
                    x0: fx + (w.x0 - dx) / k,
                    x1: fx + (w.x1 - dx) / k,
                    y0: fy + (w.y0 - pad) / k,
                    y1: fy + (w.y1 - pad) / k,
                    text: w.text,
                },
                copy: i as usize,
            })
        })
        .collect())
}
