//! The tracer's read_region (trace_core.py, R20's): a part of the picture enlarged, read, and its words put back in
//! the picture's pixels. Its enlargement is SciPy's ndimage.zoom(part, (k, k, 1), order=1) (scipy 1.18.1), made here
//! byte for byte: the same pixels go to the same reader, so the words are the same.

use crate::{ReadError, TextReader, Word};

/// The longest side given to Windows' reader (trace_core.OCR_SIDE). Windows refuses a side over 10,000 px
/// (OcrEngine.MaxImageDimension) with "Image dimensions are too large! …".
pub const OCR_SIDE: i64 = 9000;

/// A picture: RGB, 3 bytes a pixel, rows from the top.
#[derive(Clone, Copy)]
pub struct Picture<'a> {
    pub rgb: &'a [u8],
    pub width: usize,
    pub height: usize,
}

/// What read_region gives the reader for a part: the part (x0, y0, x1, y1 in whole pixels) and the enlarged
/// picture (None: a part under 8 px, not read).
pub struct Part {
    pub x0: i64,
    pub y0: i64,
    pub x1: i64,
    pub y1: i64,
    pub k: f64,
    pub big: Option<(Vec<u8>, usize, usize)>,
}

/// read_region's part of the picture and its enlargement, before the reader.
pub fn part(pic: Picture, x0: f64, y0: f64, x1: f64, y1: f64, scale: f64) -> Part {
    let (x0, y0) = ((x0.floor() as i64).max(0), (y0.floor() as i64).max(0));
    let (x1, y1) = ((x1.ceil() as i64).min(pic.width as i64), (y1.ceil() as i64).min(pic.height as i64));
    if x1 - x0 < 8 || y1 - y0 < 8 {
        return Part { x0, y0, x1, y1, k: 1.0, big: None };
    }
    let side = (x1 - x0).max(y1 - y0);
    let k = if side > OCR_SIDE { OCR_SIDE as f64 / side as f64 } else { 1f64.max(scale.min(4000.0 / side as f64)) };
    let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
    let mut cut = Vec::with_capacity(w * h * 3);
    for y in y0 as usize..y1 as usize {
        let row = (y * pic.width + x0 as usize) * 3;
        cut.extend_from_slice(&pic.rgb[row..row + w * 3]);
    }
    let big = if k != 1.0 { zoom(&cut, w, h, k) } else { (cut, w, h) };
    Part { x0, y0, x1, y1, k, big: Some(big) }
}

/// trace_core.Tracer.read_region: the words in a part of the picture, in the picture's pixels (enlarged first: small
/// labels read better).
pub fn read_region(
    reader: &dyn TextReader,
    pic: Picture,
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
    scale: f64,
) -> Result<Vec<Word>, ReadError> {
    let p = part(pic, x0, y0, x1, y1, scale);
    let Some((big, bw, bh)) = &p.big else {
        return Ok(Vec::new());
    };
    let (ky, kx) = (*bh as f64 / (p.y1 - p.y0) as f64, *bw as f64 / (p.x1 - p.x0) as f64);
    let (ox, oy) = (p.x0 as f64, p.y0 as f64);
    let words = reader.words(big, *bw as u32, *bh as u32)?;
    Ok(words
        .into_iter()
        .map(|w| Word { x0: ox + w.x0 / kx, x1: ox + w.x1 / kx, y0: oy + w.y0 / ky, y1: oy + w.y1 / ky, ..w })
        .collect())
}

/// Where each new pixel along one side takes its two old ones from, and their weights.
struct Tap {
    i0: usize,
    i1: usize,
    w0: f64,
    w1: f64,
    // (a place past the last old pixel by a rounding: SciPy's mode "constant" makes that pixel black)
    outside: bool,
}

fn taps(n_in: usize, n_out: usize) -> Vec<Tap> {
    // (SciPy: (old - 1) / (new - 1), and 1 when the new side is one pixel)
    let z = if n_out > 1 { (n_in - 1) as f64 / (n_out - 1) as f64 } else { 1.0 };
    (0..n_out)
        .map(|kk| {
            let cc = kk as f64 * z;
            if cc > (n_in - 1) as f64 {
                return Tap { i0: 0, i1: 0, w0: 0.0, w1: 0.0, outside: true };
            }
            let start = cc.floor();
            let w0 = 1.0 - (cc - start);
            let i0 = start as usize;
            // (the next old pixel; past the end SciPy takes a mirrored one, whose weight is 0 there)
            let i1 = if i0 + 1 < n_in { i0 + 1 } else { n_in.saturating_sub(2) };
            Tap { i0, i1, w0, w1: 1.0 - w0, outside: false }
        })
        .collect()
}

/// SciPy's ndimage.zoom(rgb, (k, k, 1), order=1) of an RGB picture of w x h pixels: each side becomes round(side x k)
/// (half to even, as Python's round), each new pixel the four old ones around its place i x (old - 1) / (new - 1),
/// weighted 1 - x and 1 - (1 - x), summed in SciPy's order and rounded half up. Checked against SciPy on 300 seeded
/// pictures and the sample graph's 3 parts (tests\against_python.rs): no byte differs.
pub fn zoom(rgb: &[u8], w: usize, h: usize, k: f64) -> (Vec<u8>, usize, usize) {
    let (ow, oh) = ((w as f64 * k).round_ties_even() as usize, (h as f64 * k).round_ties_even() as usize);
    let (ys, xs) = (taps(h, oh), taps(w, ow));
    let mut out = vec![0u8; ow * oh * 3];
    for (oy, ty) in ys.iter().enumerate() {
        if ty.outside {
            continue;
        }
        let (r0, r1) = (&rgb[ty.i0 * w * 3..][..w * 3], &rgb[ty.i1 * w * 3..][..w * 3]);
        let row = &mut out[oy * ow * 3..][..ow * 3];
        for (ox, tx) in xs.iter().enumerate() {
            if tx.outside {
                continue;
            }
            for c in 0..3 {
                let v = |r: &[u8], i: usize| f64::from(r[i * 3 + c]);
                let mut t = 0.0;
                t += v(r0, tx.i0) * ty.w0 * tx.w0;
                t += v(r0, tx.i1) * ty.w0 * tx.w1;
                t += v(r1, tx.i0) * ty.w1 * tx.w0;
                t += v(r1, tx.i1) * ty.w1 * tx.w1;
                row[ox * 3 + c] = if t > 0.0 { (t + 0.5).min(255.0) as u8 } else { 0 };
            }
        }
    }
    (out, ow, oh)
}
