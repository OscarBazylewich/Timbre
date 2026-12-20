//! Qt 6.11's pixel maths as 1.7.17's `rgb_of` runs it: QPainter, with SmoothPixmapTransform, draws the picture
//! (a QImage in the format Qt's reader chose) onto a white Format_RGB888 picture, scaled when it has more than
//! MAX_PIXELS pixels. The formulas follow Qt's qdrawhelper and qrgba64; each was checked against what Qt drew
//! (tests\against_qt.rs). Pixels here are ARGB in a u32, alpha in the top byte.

/// How Qt fetches a format's pixels while it scales. Format_RGB32 and Format_ARGB32_Premultiplied have sampling
/// code of their own (fetchTransformedBilinearARGB32PM); every other format goes through the generic fetch. Down to
/// half the two give the same numbers (measured); past half the first has a routine of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fetch {
    Argb32Pm,
    Generic,
}

/// x / 255 for x a product of two 8-bit values, rounded as Qt's qt_div_255 does (qPremultiply, BYTE_MUL): the
/// nearest for most x, one less for some (239 x 247 gives 231, not 232).
pub fn div255(x: u32) -> u32 {
    (x + (x >> 8) + 0x80) >> 8
}

/// An ARGB pixel, not premultiplied, premultiplied as qPremultiply does.
pub fn premultiply(argb: u32) -> u32 {
    let a = argb >> 24;
    let r = div255(((argb >> 16) & 0xff) * a);
    let g = div255(((argb >> 8) & 0xff) * a);
    let b = div255((argb & 0xff) * a);
    (a << 24) | (r << 16) | (g << 8) | b
}

/// A 16-bit channel as 8 bits: QRgba64::toArgb32's rounding, which is x / 257 rounded.
pub fn to8(x: u16) -> u32 {
    let x = u32::from(x) + 0x80;
    (x - (x >> 8)) >> 8
}

/// x / 65535 for x a product of two 16-bit values, rounded as QRgba64::premultiplied does.
fn div65535(x: u64) -> u64 {
    (x + (x >> 16) + 0x8000) >> 16
}

/// A 16-bit RGBA pixel (Format_RGBA64, not premultiplied) as Qt's 8-bit premultiplied ARGB: premultiplied in 16
/// bits first, then each channel to 8 bits.
pub fn rgba64_to_pm(r: u16, g: u16, b: u16, a: u16) -> u32 {
    let (r, g, b) = if a == 0xffff {
        (r, g, b)
    } else if a == 0 {
        (0, 0, 0)
    } else {
        let a = u64::from(a);
        (div65535(u64::from(r) * a) as u16, div65535(u64::from(g) * a) as u16, div65535(u64::from(b) * a) as u16)
    };
    (to8(a) << 24) | (to8(r) << 16) | (to8(g) << 8) | to8(b)
}

/// A premultiplied pixel drawn over white (SourceOver onto the white RGB888 picture): each channel plus what the
/// pixel lets through of white, 255 - alpha.
pub fn over_white(pm: u32) -> [u8; 3] {
    let through = 255 - (pm >> 24);
    [(((pm >> 16) & 0xff) + through) as u8, (((pm >> 8) & 0xff) + through) as u8, ((pm & 0xff) + through) as u8]
}

const FIXED: i32 = 1 << 16;
const HALF: i32 = 1 << 15;
/// Qt's span buffer: a row of the drawing is fetched in pieces of this many pixels, each piece's first position
/// worked out again from floating point (qdrawhelper_p.h's BufferSize).
pub const BUFFER: usize = 2048;

/// The inverse of the scale that `QPainter::drawImage(QRectF(0, 0, dw, dh), image)` makes, as
/// QSpanData::setupMatrix keeps it: Qt moves the picture by 1/65536 pixel first ("make sure we round off
/// correctly"), and the inverse is QTransform::inverted's, so the positions below are Qt's to the last bit.
struct Inverse {
    m11: f64,
    m22: f64,
    dx: f64,
    dy: f64,
}

impl Inverse {
    fn new(w: usize, h: usize, dw: usize, dh: usize) -> Self {
        let (sx, sy) = (dw as f64 / w as f64, dh as f64 / h as f64);
        let (m11, m22) = (1.0 / sx, 1.0 / sy);
        let shift = 1.0 / 65536.0;
        Self { m11, m22, dx: -(shift * sx) * m11, dy: -(shift * sy) * m22 }
    }

    /// Qt's fixed-point start (fx, fy) and step fdx for the piece of row y that starts at column x0.
    fn start(&self, x0: usize, y: usize) -> (i32, i32, i32) {
        let (cx, cy) = (x0 as f64 + 0.5, y as f64 + 0.5);
        let fdx = (self.m11 * f64::from(FIXED)) as i32;
        let fx = ((0.0 * cy + self.m11 * cx + self.dx) * f64::from(FIXED)) as i32 - HALF;
        let fy = ((self.m22 * cy + 0.0 * cx + self.dy) * f64::from(FIXED)) as i32 - HALF;
        (fx, fy, fdx)
    }
}

/// Qt's clamp of a sample position to the picture (fetchTransformedBilinear_pixelBounds): the two neighbours to
/// blend, the same one at an edge.
fn bounds(v: i32, len: usize) -> (usize, usize) {
    let last = len as i32 - 1;
    if v < 0 {
        (0, 0)
    } else if v >= last {
        (last as usize, last as usize)
    } else {
        (v as usize, v as usize + 1)
    }
}

/// Each channel of two pixels blended with weights out of 256, rounded down (INTERPOLATE_PIXEL_256).
fn mix256(x: u32, a: u32, y: u32, b: u32) -> u32 {
    let rb = (((x & 0xff00ff) * a + (y & 0xff00ff) * b) >> 8) & 0xff00ff;
    let ag = ((((x >> 8) & 0xff00ff) * a + ((y >> 8) & 0xff00ff) * b) >> 8) & 0xff00ff;
    (ag << 8) | rb
}

/// Four pixels blended with 4-bit weights (0 to 16), rounded down once: interpolate_4_pixels_16, which Qt's AVX2
/// code uses for 8 pixels at a time when it scales down past half.
fn mix4_16(tl: u32, tr: u32, bl: u32, br: u32, dx: u32, dy: u32) -> u32 {
    let (idxidy, dxidy, idxdy, dxdy) = ((16 - dx) * (16 - dy), dx * (16 - dy), (16 - dx) * dy, dx * dy);
    let rb =
        ((tl & 0xff00ff) * idxidy + (tr & 0xff00ff) * dxidy + (bl & 0xff00ff) * idxdy + (br & 0xff00ff) * dxdy) >> 8;
    let ag = ((tl >> 8) & 0xff00ff) * idxidy
        + ((tr >> 8) & 0xff00ff) * dxidy
        + ((bl >> 8) & 0xff00ff) * idxdy
        + ((br >> 8) & 0xff00ff) * dxdy;
    (rb & 0xff00ff) | (ag & 0xff00ff00)
}

/// The scaled picture (dw x dh premultiplied pixels) that Qt's smooth drawing makes of `src` (w x h, premultiplied,
/// rows top first). `fetch` is the source format's path. Only scaling down is handled (rgb_of never enlarges).
///
/// Every sample is two source rows blended down, then two columns of that blended across, each with 8-bit weights
/// and rounded down (Qt's simple-scale helper for RGB32, interpolate_4_pixels for the generic fetch: the same
/// numbers, measured). Past half, RGB32 and ARGB32_Premultiplied go through Qt's AVX2 downscale helper instead.
pub fn smooth_scale(src: &[u32], w: usize, h: usize, dw: usize, dh: usize, fetch: Fetch) -> Vec<u32> {
    assert!(dw <= w && dh <= h && src.len() == w * h);
    let inv = Inverse::new(w, h, dw, dh);
    let mut out = vec![0u32; dw * dh];
    // (rows don't depend on each other: a large picture's rows go to several threads, the same pixels)
    let threads =
        if dw * dh < 1 << 20 { 1 } else { std::thread::available_parallelism().map_or(1, |n| n.get().min(8)) };
    let rows_each = dh.div_ceil(threads);
    std::thread::scope(|scope| {
        for (part, rows) in out.chunks_mut(rows_each * dw).enumerate() {
            let inv = &inv;
            scope.spawn(move || {
                let mut down = vec![0u32; w];
                for (k, row) in rows.chunks_exact_mut(dw).enumerate() {
                    scale_row(row, part * rows_each + k, src, h, inv, fetch, &mut down);
                }
            });
        }
    });
    out
}

/// Row y of the scaled picture.
fn scale_row(row: &mut [u32], y: usize, src: &[u32], h: usize, inv: &Inverse, fetch: Fetch, down: &mut [u32]) {
    let w = down.len();
    // (the source rows and their weight are the same for every piece of a row: the transform has no shear)
    let (_, fy, fdx) = inv.start(0, y);
    let (y1, y2) = bounds(fy >> 16, h);
    let (top, bot) = (&src[y1 * w..(y1 + 1) * w], &src[y2 * w..(y2 + 1) * w]);
    let dy = ((fy & 0xffff) >> 8) as u32;
    for (d, (&t, &b)) in down.iter_mut().zip(top.iter().zip(bot)) {
        *d = mix256(t, 256 - dy, b, dy);
    }
    for (k, piece) in row.chunks_mut(BUFFER).enumerate() {
        let (fx, _, _) = inv.start(k * BUFFER, y);
        if fetch == Fetch::Argb32Pm && fdx > 2 * FIXED {
            downscale(piece, (top, bot), down, fx, fdx, dy);
        } else {
            across(piece, down, fx, fdx);
        }
    }
}

/// Each sample of a piece: the two blended columns around its position, blended across.
fn across(out: &mut [u32], down: &[u32], mut fx: i32, fdx: i32) {
    for px in out.iter_mut() {
        let (c0, c1) = bounds(fx >> 16, down.len());
        let dx = ((fx & 0xffff) >> 8) as u32;
        *px = mix256(down[c0], 256 - dx, down[c1], dx);
        fx += fdx;
    }
}

/// fetchTransformedBilinearARGB32PM_downscale_helper_avx2 (RGB32 scaled down past half): the samples before the
/// first one between two columns, then 8 at a time from the four source pixels with 4-bit weights, then the rest
/// with 8-bit weights (measured: 8-bit weights in the groups of 8 put 40 to 50 % of the bytes 1 to 12 off).
fn downscale(out: &mut [u32], (top, bot): (&[u32], &[u32]), down: &[u32], mut fx: i32, fdx: i32, dy8: u32) {
    let w = down.len();
    let dy4 = (dy8 + 8) >> 4;
    let mut i = 0;
    while i < out.len() {
        let (x1, x2) = bounds(fx >> 16, w);
        if x1 != x2 {
            break;
        }
        out[i] = down[x1];
        fx += fdx;
        i += 1;
    }
    let max_fx = (w as i64 - 1) * i64::from(FIXED);
    let bounded = (out.len() as i64).min(i as i64 + (max_fx - i64::from(fx)) / i64::from(fdx));
    while (i as i64) < bounded - 7 {
        for k in 0..8 {
            let f = fx + k * fdx;
            let x = (f >> 16) as usize;
            let dx4 = ((((f & 0xffff) >> 8) + 8) >> 4) as u32;
            out[i + k as usize] = mix4_16(top[x], top[x + 1], bot[x], bot[x + 1], dx4, dy4);
        }
        fx += 8 * fdx;
        i += 8;
    }
    across(&mut out[i..], down, fx, fdx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qt_rounding_rules() {
        // (Qt's x / 255 is not always the nearest: 239 x 247 / 255 is 231.502, Qt gives 231, libtiff 232; the
        // white over it lets through 255 - alpha. toArgb32 rounds x / 257 to the nearest)
        assert_eq!((div255(239 * 247), div255(255 * 255), div255(0)), (231, 255, 0));
        assert!((0..=65535u32).all(|x| to8(x as u16) == (x * 2 + 257) / 514));
        assert_eq!(over_white(0), [255, 255, 255]);
        assert_eq!(over_white(premultiply(0x80ff0000)), [255, 127, 127]);
    }
}
