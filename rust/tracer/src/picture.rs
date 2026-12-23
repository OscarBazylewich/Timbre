//! A picture file read as 1.7.17's tracer reads it (ui\trace_window.py): `QImage(path)` (a null picture gives the box
//! titled "Trace", "Can't read this image file. Supported formats: PNG, JPG, WebP, BMP, GIF, TIFF."), then `rgb_of`:
//! the picture on white, scaled down smoothly to MAX_PIXELS (16 MP) at most. Decoding is the image crate's; what Qt
//! does around it (which kinds and sizes it takes, the format it holds the pixels in, how that format meets white and
//! how it scales, and where its readers differ from image's) is copied here, as spike S8 measured it
//! (spikes\S8-pictures\DECISION.md, its 13 rules).
//!
//! Qt's pixel maths are qdrawhelper's and qrgba64's, as 1.7.17's `rgb_of` runs them: QPainter, with
//! SmoothPixmapTransform, draws the picture (in the format Qt's reader chose) onto a white Format_RGB888 picture,
//! scaled when it has more than MAX_PIXELS pixels. Pixels are ARGB in a u32 here, alpha in the top byte.
//! What follows Qt's own code here is under Qt's license, the LGPL 3 (THIRD-PARTY-LICENSES.txt), not under Timbre's.

use std::borrow::Cow;
use std::collections::HashMap;
use std::io::Cursor;
use std::ops::Range;

use image::{DynamicImage, ImageFormat, ImageReader};
use rayon::prelude::*;

/// Qt 6.11's QImageReader::allocationLimit: a picture whose header asks for more bytes is refused before its pixels
/// are read ("QImageIOHandler: Rejecting image as it exceeds the current allocation limit of 256 megabytes").
pub const LIMIT: u64 = 256 << 20;
/// trace_core.MAX_PIXELS: a larger picture is scaled down to this many pixels.
pub const MAX_PIXELS: f64 = 16e6;
/// trace_window.SYNC_PIXELS: a picture of more pixels loads off the window's thread, the status line saying
/// "Opening image…" (its load stopped 1.7.17's window for 286 ms at 3840 x 2160; a smaller one loads at once).
pub const SYNC_PIXELS: usize = 1_000_000;
/// The words of the box titled "Trace" for every picture that isn't read (trace_window.open_file, TR-203).
pub const CANT_READ: &str = "Can't read this image file. Supported formats: PNG, JPG, WebP, BMP, GIF, TIFF.";

/// A picture as the tracer holds it: RGB, 3 bytes a pixel, rows top first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rgb {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

impl Rgb {
    /// A picture of these pixels (`data`: width × height × 3 bytes).
    pub fn new(width: usize, height: usize, data: Vec<u8>) -> Rgb {
        assert_eq!(data.len(), width * height * 3, "an RGB picture of {width} x {height} needs 3 bytes a pixel");
        Rgb { width, height, data }
    }

    /// A picture of one colour.
    pub fn filled(width: usize, height: usize, colour: [u8; 3]) -> Rgb {
        Rgb { width, height, data: colour.repeat(width * height) }
    }

    /// The pixel at column x, row y.
    pub fn at(&self, x: usize, y: usize) -> [u8; 3] {
        let i = (y * self.width + x) * 3;
        [self.data[i], self.data[i + 1], self.data[i + 2]]
    }

    /// The same-picture mark (trace_window.picture_mark, TR-308): the size and two checksums of all the RGB bytes,
    /// CRC-32 and Adler-32, as Python's zlib gives them. 0.004 s at 16 MP.
    pub fn mark(&self) -> Mark {
        let mut adler = adler2::Adler32::new();
        adler.write_slice(&self.data);
        Mark { width: self.width, height: self.height, crc32: crc32fast::hash(&self.data), adler32: adler.checksum() }
    }

    /// Whether a load of this picture goes off the window's thread, with "Opening image…" (TR-301).
    pub fn loads_in_a_thread(&self) -> bool {
        self.width * self.height > SYNC_PIXELS
    }
}

/// The mark that is the same only for the same picture (trace_window.picture_mark).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    pub width: usize,
    pub height: usize,
    pub crc32: u32,
    pub adler32: u32,
}

/// The QImage format Qt's reader gives a picture: it decides how the picture meets white and how it scales.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QtFormat {
    Mono,
    Indexed8,
    Grayscale8,
    Grayscale16,
    Rgb32,
    Argb32,
    Argb32Premultiplied,
    Rgbx64,
    Rgba64,
    Rgba64Premultiplied,
    Cmyk8888,
    Rgbx16Fpx4,
    Rgba16Fpx4,
    Rgbx32Fpx4,
    Rgba32Fpx4,
}

impl QtFormat {
    /// The name Qt gives the format (QImage.Format's), as the records have it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Mono => "Format_Mono",
            Self::Indexed8 => "Format_Indexed8",
            Self::Grayscale8 => "Format_Grayscale8",
            Self::Grayscale16 => "Format_Grayscale16",
            Self::Rgb32 => "Format_RGB32",
            Self::Argb32 => "Format_ARGB32",
            Self::Argb32Premultiplied => "Format_ARGB32_Premultiplied",
            Self::Rgbx64 => "Format_RGBX64",
            Self::Rgba64 => "Format_RGBA64",
            Self::Rgba64Premultiplied => "Format_RGBA64_Premultiplied",
            Self::Cmyk8888 => "Format_CMYK8888",
            Self::Rgbx16Fpx4 => "Format_RGBX16FPx4",
            Self::Rgba16Fpx4 => "Format_RGBA16FPx4",
            Self::Rgbx32Fpx4 => "Format_RGBX32FPx4",
            Self::Rgba32Fpx4 => "Format_RGBA32FPx4",
        }
    }

    fn fetch(self) -> Fetch {
        match self {
            Self::Rgb32 | Self::Argb32Premultiplied => Fetch::Argb32Pm,
            _ => Fetch::Generic,
        }
    }

    /// The format has no alpha, so any alpha the decoder reports is dropped (but see `Header::alpha`).
    fn opaque(self) -> bool {
        matches!(
            self,
            Self::Mono
                | Self::Grayscale8
                | Self::Grayscale16
                | Self::Rgb32
                | Self::Rgbx64
                | Self::Cmyk8888
                | Self::Rgbx16Fpx4
                | Self::Rgbx32Fpx4
        )
    }

    /// Qt holds the picture in 16 bits a channel: it meets white through Qt's 16-bit maths.
    fn sixteen(self) -> bool {
        matches!(self, Self::Grayscale16 | Self::Rgbx64 | Self::Rgba64 | Self::Rgba64Premultiplied)
    }
}

/// Where Qt's reader of a kind gives other pixels than the image crate's, for one file (found in its header).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Quirk {
    None,
    /// BMP colours of 3 to 6 bits (16-bit pixels): Qt widens them to 8 bits by repeating their bits, image by
    /// rounding. The bits of red, green and blue.
    BmpLevels([u32; 3]),
    /// A GIF whose first frame has no transparent colour and leaves part of the screen: Qt fills that part with the
    /// screen's background colour, image leaves it transparent. The frame (x, y, width, height), the colour.
    GifBackground([u32; 4], [u8; 3]),
    /// A palette TIFF, which image doesn't read: read as gray (its photometric field changed in a copy), then each
    /// index through the colour map, whose 16-bit values Qt cuts to their high byte. Bits per index, the colours.
    TiffPalette(u32, Vec<[u8; 3]>),
    /// An 8-bit TIFF whose alpha is stored premultiplied (ExtraSamples 1): its values go to Qt as they are.
    TiffAssociated,
    /// An 8-bit TIFF whose alpha isn't (ExtraSamples 2): libtiff premultiplies it, rounding x / 255 to the nearest,
    /// which is not quite Qt's own rounding.
    TiffUnassociated,
}

/// A change to the copy of the file that image decodes: the bytes of the range replaced by these, of any length.
pub type Edit = (Range<usize>, Vec<u8>);

/// What the header says: the kind (by the file's first bytes, as Qt reads by content whatever the name), the size,
/// Qt's format, the bytes per pixel that Qt's size limit counts, and how Qt's reader differs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    pub kind: ImageFormat,
    pub width: u32,
    pub height: u32,
    pub qt: QtFormat,
    /// Whether the decoder's alpha counts: not for Qt's formats without alpha, except a 1-bit PNG with a transparent
    /// colour, which Qt holds as Format_Mono with an alpha in its two colours.
    pub alpha: bool,
    pub limit_bytes: u64,
    /// The longest side the kind's reader in Qt takes (libpng's 1,000,000, libjpeg's 65,500; measured).
    pub max_side: u32,
    pub quirk: Quirk,
    /// Changes to a copy of the file before image decodes it: header fields that make image read the pixels Qt
    /// reads.
    pub edits: Vec<Edit>,
}

/// The picture the tracer gets, and what its header said.
#[derive(Clone, Debug)]
pub struct Picture {
    pub rgb: Rgb,
    pub header: Header,
}

/// Why there is no picture. The tracer says the same words for each (CANT_READ, TR-203).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Not one of the six kinds, or a header that can't be read.
    NotAPicture,
    /// The header asks for more than Qt's allocation limit, or a side longer than its reader takes.
    TooLarge,
    /// The decoder refused the file, or stopped at one of its own checks (a cut or broken file): its words, for the
    /// log.
    Broken(String),
}

/// The picture's name and its JPEG mark from the file's name, as open_file has them (TR-204): the name without its
/// suffix, and a suffix .jpg, .jpeg or .jfif (any case) marks a JPEG (the default colour tolerance gets 10 more),
/// whatever the file holds. Python's os.path.splitext: the suffix starts at the last dot, unless only dots come
/// before it.
pub fn name_and_jpeg(file_name: &str) -> (String, bool) {
    let base = file_name.rsplit(['\\', '/']).next().unwrap_or(file_name);
    match base.rfind('.') {
        Some(dot) if base[..dot].chars().any(|c| c != '.') => {
            let suffix = base[dot..].to_lowercase();
            (base[..dot].to_owned(), matches!(suffix.as_str(), ".jpg" | ".jpeg" | ".jfif"))
        }
        _ => (base.to_owned(), false),
    }
}

/// The tracer's RGB picture of a file's bytes, or why there is none. `max_pixels` is trace_core.MAX_PIXELS
/// ([`MAX_PIXELS`]; the tests give a smaller one to scale small pictures).
pub fn read(bytes: &[u8], max_pixels: f64) -> Result<Picture, Refusal> {
    let header = header(bytes).ok_or(Refusal::NotAPicture)?;
    if header.width == 0 || header.height == 0 {
        return Err(Refusal::NotAPicture);
    }
    // (in u128: a header's sides near 2^32 would overflow u64 and wrap to a size under the limit)
    let asked = u128::from(header.width) * u128::from(header.height) * u128::from(header.limit_bytes);
    if header.width.max(header.height) > header.max_side || asked > u128::from(LIMIT) {
        return Err(Refusal::TooLarge);
    }
    let data = edited(bytes, &header.edits).ok_or(Refusal::NotAPicture)?;
    // (a damaged file can stop a decoder at one of its own checks: image-webp 0.2.5, blending a damaged animated
    // WebP's first frame, in a build with debug assertions. Broken all the same, and the reading goes on)
    let decoded = std::panic::catch_unwind(|| ImageReader::with_format(Cursor::new(&*data), header.kind).decode());
    let img = match decoded {
        Ok(img) => img.map_err(|e| Refusal::Broken(e.to_string()))?,
        Err(stop) => {
            let why =
                stop.downcast_ref::<&str>().copied().or_else(|| stop.downcast_ref::<String>().map(String::as_str));
            return Err(Refusal::Broken(format!("the decoder stopped: {}", why.unwrap_or("no words"))));
        }
    };
    let (w, h) = (img.width() as usize, img.height() as usize);
    let (dw, dh) = scaled_size(w, h, max_pixels);
    let data = match img {
        // (an opaque 8-bit picture that keeps its size reaches the tracer as decoded: Qt's drawing on white changes
        // nothing in it)
        DynamicImage::ImageRgb8(b) if (dw, dh) == (w, h) && !header.alpha && header.quirk == Quirk::None => {
            b.into_raw()
        }
        img => {
            let source = Source::new(&img, &header);
            if (dw, dh) == (w, h) { on_white(&source) } else { smooth_scale(&source, dw, dh) }
        }
    };
    Ok(Picture { rgb: Rgb { width: dw, height: dh, data }, header })
}

/// The file with the header's edits made, as a copy (the file itself when there are none); None when an edit doesn't
/// fit the file.
fn edited<'a>(bytes: &'a [u8], edits: &[Edit]) -> Option<Cow<'a, [u8]>> {
    if edits.is_empty() {
        return Some(Cow::Borrowed(bytes));
    }
    let mut sorted: Vec<&Edit> = edits.iter().collect();
    sorted.sort_by_key(|(at, _)| at.start);
    let mut out = Vec::with_capacity(bytes.len());
    let mut from = 0;
    for (at, new) in sorted {
        out.extend_from_slice(bytes.get(from..at.start)?);
        out.extend_from_slice(new);
        from = at.end;
    }
    out.extend_from_slice(bytes.get(from..)?);
    Some(Cow::Owned(out))
}

/// rgb_of's size: k = sqrt(MAX_PIXELS / pixels) at most 1, each side rounded as Python's round() does (a tie to the
/// even number: 62.5 gives 62), at least 1.
pub fn scaled_size(w: usize, h: usize, max_pixels: f64) -> (usize, usize) {
    let k = (max_pixels / (w * h).max(1) as f64).sqrt().min(1.0);
    let side = |n: usize| ((n as f64 * k).round_ties_even() as usize).max(1);
    (side(w), side(h))
}

// ---------------------------------------------------------------- the picture in Qt's 8-bit premultiplied ARGB

/// The decoded picture, read a row at a time as Qt's 8-bit premultiplied ARGB, converted from the format Qt holds it
/// in: only the rows the drawing needs are converted, so the picture is held once (DECISION.md's rule 10).
struct Source<'a> {
    width: usize,
    height: usize,
    pixels: Pixels<'a>,
    header: &'a Header,
}

/// The decoded pixels as the image crate gives them.
enum Pixels<'a> {
    Rgb8(&'a [u8]),
    Rgba8(&'a [u8]),
    Luma8(&'a [u8]),
    LumaA8(&'a [u8]),
    Luma16(&'a [u16]),
    LumaA16(&'a [u16]),
    Rgb16(&'a [u16]),
    Rgba16(&'a [u16]),
    /// Any other decoded form (the image crate's float TIFFs, a 16-bit palette TIFF read as gray), converted whole as
    /// image converts it: 8-bit RGBA for Qt's 8-bit formats, 16-bit for its 16-bit ones.
    Whole8(Vec<u8>),
    Whole16(Vec<u16>),
}

impl<'a> Source<'a> {
    fn new(img: &'a DynamicImage, header: &'a Header) -> Source<'a> {
        let sixteen = header.qt.sixteen();
        let pixels = match img {
            DynamicImage::ImageRgb8(b) if !sixteen => Pixels::Rgb8(b.as_raw()),
            DynamicImage::ImageRgba8(b) if !sixteen => Pixels::Rgba8(b.as_raw()),
            DynamicImage::ImageLuma8(b) if !sixteen => Pixels::Luma8(b.as_raw()),
            DynamicImage::ImageLumaA8(b) if !sixteen => Pixels::LumaA8(b.as_raw()),
            DynamicImage::ImageLuma16(b) if sixteen => Pixels::Luma16(b.as_raw()),
            DynamicImage::ImageLumaA16(b) if sixteen => Pixels::LumaA16(b.as_raw()),
            DynamicImage::ImageRgb16(b) if sixteen => Pixels::Rgb16(b.as_raw()),
            DynamicImage::ImageRgba16(b) if sixteen => Pixels::Rgba16(b.as_raw()),
            other if sixteen => Pixels::Whole16(other.to_rgba16().into_raw()),
            other => Pixels::Whole8(other.to_rgba8().into_raw()),
        };
        Source { width: img.width() as usize, height: img.height() as usize, pixels, header }
    }

    /// Row y as Qt's 8-bit premultiplied ARGB (`out`: the row's width).
    fn row(&self, y: usize, out: &mut [u32]) {
        let w = self.width;
        let header = self.header;
        if header.qt.sixteen() {
            for (x, p) in out.iter_mut().enumerate() {
                let [r, g, b, a] = self.rgba16(y * w + x);
                *p = match header.qt {
                    QtFormat::Grayscale16 => {
                        let g = to8(g);
                        0xff00_0000 | (g << 16) | (g << 8) | g
                    }
                    // (already premultiplied: each channel to 8 bits, toArgb32's rounding)
                    QtFormat::Rgba64Premultiplied => (to8(a) << 24) | (to8(r) << 16) | (to8(g) << 8) | to8(b),
                    QtFormat::Rgbx64 => rgba64_to_pm(r, g, b, 0xffff),
                    _ => rgba64_to_pm(r, g, b, a),
                };
            }
            return;
        }
        for (x, p) in out.iter_mut().enumerate() {
            let [mut a, mut r, mut g, mut b] = self.argb8(y * w + x).to_be_bytes().map(u32::from);
            match &header.quirk {
                Quirk::BmpLevels([rb, gb, bb]) => [r, g, b] = [widen(r, *rb), widen(g, *gb), widen(b, *bb)],
                Quirk::GifBackground([fx, fy, fw, fh], colour) => {
                    let (x, y) = (x as u32, y as u32);
                    if x < *fx || y < *fy || x >= fx + fw || y >= fy + fh {
                        [r, g, b] = colour.map(u32::from);
                    }
                }
                Quirk::TiffPalette(bits, map) => {
                    let top = (1u32 << (*bits).min(16)) - 1;
                    [r, g, b] = map.get(((r * top + 127) / 255) as usize).copied().unwrap_or_default().map(u32::from)
                }
                _ => {}
            }
            if !header.alpha {
                a = 255;
            }
            let argb = (a << 24) | (r << 16) | (g << 8) | b;
            *p = match header.quirk {
                _ if a == 255 => argb,
                Quirk::TiffAssociated => argb,
                Quirk::TiffUnassociated => libtiff_premultiply(argb),
                _ => premultiply(argb),
            };
        }
    }

    /// Pixel i of an 8-bit picture as ARGB (not premultiplied), straight from the decoded buffer.
    fn argb8(&self, i: usize) -> u32 {
        let pack = |a: u8, r: u8, g: u8, b: u8| u32::from_be_bytes([a, r, g, b]);
        match &self.pixels {
            Pixels::Rgb8(p) => pack(255, p[3 * i], p[3 * i + 1], p[3 * i + 2]),
            Pixels::Rgba8(p) => pack(p[4 * i + 3], p[4 * i], p[4 * i + 1], p[4 * i + 2]),
            Pixels::Whole8(p) => pack(p[4 * i + 3], p[4 * i], p[4 * i + 1], p[4 * i + 2]),
            Pixels::Luma8(p) => pack(255, p[i], p[i], p[i]),
            Pixels::LumaA8(p) => pack(p[2 * i + 1], p[2 * i], p[2 * i], p[2 * i]),
            // (not reached: a 16-bit picture is read as 16 bits)
            _ => {
                let [r, g, b, a] = self.rgba16(i).map(|c| (c >> 8) as u8);
                pack(a, r, g, b)
            }
        }
    }

    /// Pixel i of a 16-bit picture as RGBA, 16 bits each (image's to_rgba16 for gray: the gray in all three).
    fn rgba16(&self, i: usize) -> [u16; 4] {
        match &self.pixels {
            Pixels::Luma16(p) => [p[i], p[i], p[i], 0xffff],
            Pixels::LumaA16(p) => [p[2 * i], p[2 * i], p[2 * i], p[2 * i + 1]],
            Pixels::Rgb16(p) => [p[3 * i], p[3 * i + 1], p[3 * i + 2], 0xffff],
            Pixels::Rgba16(p) => [p[4 * i], p[4 * i + 1], p[4 * i + 2], p[4 * i + 3]],
            Pixels::Whole16(p) => [p[4 * i], p[4 * i + 1], p[4 * i + 2], p[4 * i + 3]],
            // (not reached: an 8-bit picture is read as 8 bits)
            _ => {
                let [a, r, g, b] = self.argb8(i).to_be_bytes().map(|c| u16::from(c) * 257);
                [r, g, b, a]
            }
        }
    }
}

/// The picture on white at its own size, rows on the thread pool for a large one.
fn on_white(src: &Source) -> Vec<u8> {
    let (w, h) = (src.width, src.height);
    let mut out = vec![0u8; w * h * 3];
    let one = |(y, row): (usize, &mut [u8]), pm: &mut Vec<u32>| {
        src.row(y, pm);
        for (o, p) in row.as_chunks_mut::<3>().0.iter_mut().zip(pm.iter()) {
            o.copy_from_slice(&over_white(*p));
        }
    };
    if w * h >= PARALLEL_PIXELS {
        out.par_chunks_mut(w * 3).enumerate().for_each_init(|| vec![0u32; w], |pm, job| one(job, pm));
    } else {
        let mut pm = vec![0u32; w];
        out.chunks_mut(w * 3).enumerate().for_each(|job| one(job, &mut pm));
    }
    out
}

/// From this many pixels a picture's rows go to the thread pool (the same pixels either way).
const PARALLEL_PIXELS: usize = 1 << 20;

/// libtiff's premultiplication of unassociated alpha (tif_getimage.c's BuildMapUaToAa: (v * a + 127) / 255).
fn libtiff_premultiply(argb: u32) -> u32 {
    let a = argb >> 24;
    let c = |s: u32| ((argb >> s) & 0xff) * a + 127;
    (a << 24) | ((c(16) / 255) << 16) | ((c(8) / 255) << 8) | (c(0) / 255)
}

/// A colour of n bits as Qt's BMP reader widens it to 8 (qbmphandler's apply_scale: the bits repeated), from the
/// 8-bit value image made of it (image's tables round v * 255 / (2^n - 1); both are one to one, so v comes back).
fn widen(x: u32, n: u32) -> u32 {
    if !(3..=6).contains(&n) {
        return x;
    }
    let v = (x * ((1 << n) - 1) + 127) / 255;
    let (mut out, mut filled) = (v << (8 - n), n);
    while filled < 8 {
        out |= out >> filled;
        filled <<= 1;
    }
    out
}

// ---------------------------------------------------------------- Qt's pixel maths

/// How Qt fetches a format's pixels while it scales. Format_RGB32 and Format_ARGB32_Premultiplied have sampling code
/// of their own (fetchTransformedBilinearARGB32PM); every other format goes through the generic fetch. Down to half
/// the two give the same numbers (measured); past half the first has a routine of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fetch {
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

/// A 16-bit RGBA pixel (Format_RGBA64, not premultiplied) as Qt's 8-bit premultiplied ARGB: premultiplied in 16 bits
/// first, then each channel to 8 bits.
fn rgba64_to_pm(r: u16, g: u16, b: u16, a: u16) -> u32 {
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

/// A premultiplied pixel drawn over white (SourceOver onto the white RGB888 picture): each channel plus what the pixel
/// lets through of white, 255 - alpha.
pub fn over_white(pm: u32) -> [u8; 3] {
    let through = 255 - (pm >> 24);
    [(((pm >> 16) & 0xff) + through) as u8, (((pm >> 8) & 0xff) + through) as u8, ((pm & 0xff) + through) as u8]
}

const FIXED: i32 = 1 << 16;
const HALF: i32 = 1 << 15;
/// Qt's span buffer: a row of the drawing is fetched in pieces of this many pixels, each piece's first position
/// worked out again from floating point (qdrawhelper_p.h's BufferSize).
const BUFFER: usize = 2048;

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

    /// The source position of the piece of row y that starts at column x0, in floating point (Qt's fx and fy before
    /// the fixed point): (m21 cy + m11 cx + dx, m22 cy + m12 cx + dy), m21 and m12 being 0.
    fn position(&self, x0: usize, y: usize) -> (f64, f64) {
        let (cx, cy) = (x0 as f64 + 0.5, y as f64 + 0.5);
        (0.0 * cy + self.m11 * cx + self.dx, self.m22 * cy + 0.0 * cx + self.dy)
    }

    /// canUseFastMatrixPath: whether the piece's positions, from its start to its end, fit Qt's 16.16 fixed point
    /// (a 32-bit int). A source side over 32,767 px doesn't: there Qt fetches in floating point.
    fn fixed_fits(&self, x0: usize, y: usize, len: usize) -> bool {
        let scale = f64::from(FIXED);
        let (fx, fy) = self.position(x0, y);
        let (mut fx, fy) = (fx * scale, fy * scale);
        let (mut min, mut max) = (fx.min(fy), fx.max(fy));
        // (fy's step is m12, 0)
        fx += (self.m11 * scale).trunc() * len as f64;
        min = min.min(fx.min(fy));
        max = max.max(fx.max(fy));
        min >= f64::from(i32::MIN) && max <= f64::from(i32::MAX)
    }

    /// Qt's fixed-point start (fx, fy) and step fdx for the piece of row y that starts at column x0 (only where
    /// `fixed_fits`).
    fn start(&self, x0: usize, y: usize) -> (i32, i32, i32) {
        let scale = f64::from(FIXED);
        let (fx, fy) = self.position(x0, y);
        ((fx * scale) as i32 - HALF, (fy * scale) as i32 - HALF, (self.m11 * scale) as i32)
    }
}

/// Qt's clamp of a sample position to the picture (fetchTransformedBilinear_pixelBounds): the two neighbours to blend,
/// the same one at an edge.
fn bounds(v: i64, len: usize) -> (usize, usize) {
    let last = len as i64 - 1;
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

/// Four pixels blended with 4-bit weights (0 to 16), rounded down once: interpolate_4_pixels_16, which Qt's AVX2 code
/// uses for 8 pixels at a time when it scales down past half.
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

/// One row's source rows, blended down: the two rows (premultiplied) and their blend with weights out of 256 (the
/// first step of every sample of the row), made again only for other rows or another weight.
struct Rows {
    at: Option<(usize, usize, u32)>,
    top: Vec<u32>,
    bot: Vec<u32>,
    down: Vec<u32>,
}

impl Rows {
    fn new(w: usize) -> Rows {
        Rows { at: None, top: vec![0; w], bot: vec![0; w], down: vec![0; w] }
    }

    fn set(&mut self, src: &Source, y1: usize, y2: usize, dy: u32) {
        if self.at == Some((y1, y2, dy)) {
            return;
        }
        if self.at.is_none_or(|(a, b, _)| (a, b) != (y1, y2)) {
            src.row(y1, &mut self.top);
            if y2 == y1 {
                self.bot.copy_from_slice(&self.top);
            } else {
                src.row(y2, &mut self.bot);
            }
        }
        for (d, (&t, &b)) in self.down.iter_mut().zip(self.top.iter().zip(&self.bot)) {
            *d = mix256(t, 256 - dy, b, dy);
        }
        self.at = Some((y1, y2, dy));
    }
}

/// The scaled picture (dw x dh) that Qt's smooth drawing makes of the source, on white, as RGB. Only scaling down is
/// handled (rgb_of never enlarges).
///
/// Every sample is two source rows blended down, then two columns of that blended across, each with 8-bit weights
/// and rounded down (Qt's simple-scale helper for RGB32, interpolate_4_pixels for the generic fetch and for the
/// floating-point fetch: the same numbers, measured). Past half, RGB32 and ARGB32_Premultiplied go through Qt's
/// AVX2 downscale helper instead.
fn smooth_scale(src: &Source, dw: usize, dh: usize) -> Vec<u8> {
    let (w, h) = (src.width, src.height);
    assert!(dw <= w && dh <= h);
    let inv = Inverse::new(w, h, dw, dh);
    let fetch = src.header.qt.fetch();
    let mut out = vec![0u8; dw * dh * 3];
    let one = |(y, row): (usize, &mut [u8]), (rows, pm): &mut (Rows, Vec<u32>)| {
        scale_row(pm, y, src, &inv, fetch, rows);
        for (o, p) in row.as_chunks_mut::<3>().0.iter_mut().zip(pm.iter()) {
            o.copy_from_slice(&over_white(*p));
        }
    };
    let scratch = || (Rows::new(w), vec![0u32; dw]);
    if dw * dh >= PARALLEL_PIXELS {
        out.par_chunks_mut(dw * 3).enumerate().for_each_init(scratch, |s, job| one(job, s));
    } else {
        let mut s = scratch();
        out.chunks_mut(dw * 3).enumerate().for_each(|job| one(job, &mut s));
    }
    out
}

/// Row y of the scaled picture, premultiplied, piece by piece as Qt fetches it.
fn scale_row(row: &mut [u32], y: usize, src: &Source, inv: &Inverse, fetch: Fetch, rows: &mut Rows) {
    let (w, h) = (src.width, src.height);
    for (k, piece) in row.chunks_mut(BUFFER).enumerate() {
        let x0 = k * BUFFER;
        if inv.fixed_fits(x0, y, piece.len()) {
            // (the source rows and their weight are the same for every piece of a row: the transform has no shear)
            let (fx, fy, fdx) = inv.start(x0, y);
            let (y1, y2) = bounds(i64::from(fy >> 16), h);
            let dy = ((fy & 0xffff) >> 8) as u32;
            rows.set(src, y1, y2, dy);
            if fetch == Fetch::Argb32Pm && fdx > 2 * FIXED {
                downscale(piece, rows, fx, fdx, dy);
            } else {
                across(piece, &rows.down, fx, fdx);
            }
        } else {
            floating(piece, inv, x0, y, src, rows, w, h);
        }
    }
}

/// Each sample of a piece: the two blended columns around its position, blended across.
fn across(out: &mut [u32], down: &[u32], mut fx: i32, fdx: i32) {
    for px in out.iter_mut() {
        let (c0, c1) = bounds(i64::from(fx >> 16), down.len());
        let dx = ((fx & 0xffff) >> 8) as u32;
        *px = mix256(down[c0], 256 - dx, down[c1], dx);
        fx += fdx;
    }
}

/// fetchTransformedBilinearARGB32PM_downscale_helper_avx2 (RGB32 scaled down past half): the samples before the first
/// one between two columns, then 8 at a time from the four source pixels with 4-bit weights, then the rest with 8-bit
/// weights (measured: 8-bit weights in the groups of 8 put 40 to 50 % of the bytes 1 to 12 off).
fn downscale(out: &mut [u32], rows: &Rows, mut fx: i32, fdx: i32, dy8: u32) {
    let (top, bot, down) = (&rows.top, &rows.bot, &rows.down);
    let w = down.len();
    let dy4 = (dy8 + 8) >> 4;
    let mut i = 0;
    while i < out.len() {
        let (x1, x2) = bounds(i64::from(fx >> 16), w);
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

/// A piece whose positions don't fit the fixed point (a source side over 32,767 px): Qt's floating-point fetch
/// (fetchTransformedBilinearARGB32PM's and fetchTransformedBilinear's other branch). Each position is
/// m11 cx + dx, stepped by adding m11 for each sample, less half a pixel; its neighbours are its floor and the next,
/// its weights the fraction times 256, cut; the four pixels blended down, then across (interpolate_4_pixels).
#[allow(clippy::too_many_arguments)]
fn floating(out: &mut [u32], inv: &Inverse, x0: usize, y: usize, src: &Source, rows: &mut Rows, w: usize, h: usize) {
    let (mut fx, fy) = inv.position(x0, y);
    // (fw is 1: px = fx * 1 - 0.5; int(p) - (p < 0) is Qt's floor)
    let floor = |p: f64| (p as i64) - i64::from(p < 0.0);
    let py = fy * 1.0 - 0.5;
    let y1 = floor(py);
    let dy = ((py - y1 as f64) * 256.0) as u32;
    let (r1, r2) = bounds(y1, h);
    rows.set(src, r1, r2, dy);
    for px in out.iter_mut() {
        let p = fx * 1.0 - 0.5;
        let x1 = floor(p);
        let dx = ((p - x1 as f64) * 256.0) as u32;
        let (c0, c1) = bounds(x1, w);
        *px = mix256(rows.down[c0], 256 - dx, rows.down[c1], dx);
        fx += inv.m11;
    }
}

// ---------------------------------------------------------------- the headers, as Qt reads them

/// The header of a file of one of the six kinds the tracer names, or None. Qt reads more kinds (ICO, CUR, PBM, PGM,
/// PPM, TGA, SVG, XPM, XBM, WBMP, ICNS), but image reads none of them as Qt does or can't read them at all
/// (DECISION.md): they are refused with the same box.
pub fn header(b: &[u8]) -> Option<Header> {
    // (Qt takes any file that starts with a JPEG's start mark (FF D8) for a JPEG, image only one whose next byte is
    // FF; and image doesn't know BigTIFF's first bytes, though its TIFF reader reads BigTIFF)
    let kind = if b.starts_with(b"\xFF\xD8") {
        ImageFormat::Jpeg
    } else if b.starts_with(b"II+\0") || b.starts_with(b"MM\0+") {
        ImageFormat::Tiff
    } else {
        image::guess_format(b).ok()?
    };
    let mut head = Header {
        kind,
        width: 0,
        height: 0,
        qt: QtFormat::Rgb32,
        alpha: false,
        limit_bytes: 4,
        max_side: u32::MAX,
        quirk: Quirk::None,
        edits: Vec::new(),
    };
    let mono_alpha = match kind {
        ImageFormat::Png => png(b, &mut head)?,
        ImageFormat::Jpeg => jpeg(b, &mut head)?,
        ImageFormat::Gif => gif(b, &mut head)?,
        ImageFormat::Bmp => bmp(b, &mut head)?,
        ImageFormat::WebP => webp(b, &mut head)?,
        ImageFormat::Tiff => tiff(b, &mut head)?,
        _ => return None,
    };
    head.alpha = !head.qt.opaque() || mono_alpha;
    Some(head)
}

fn at<const N: usize>(b: &[u8], i: usize) -> Option<[u8; N]> {
    b.get(i..i.checked_add(N)?)?.try_into().ok()
}

fn be16(b: &[u8], i: usize) -> Option<u16> {
    at(b, i).map(u16::from_be_bytes)
}

fn be32(b: &[u8], i: usize) -> Option<u32> {
    at(b, i).map(u32::from_be_bytes)
}

fn le32(b: &[u8], i: usize) -> Option<u32> {
    at(b, i).map(u32::from_le_bytes)
}

fn le16(b: &[u8], i: usize) -> Option<u16> {
    at(b, i).map(u16::from_le_bytes)
}

/// PNG: the IHDR, and whether a tRNS chunk comes before the pixels. Qt counts 8 bytes a pixel for 16-bit colour or
/// alpha (also a 16-bit gray with tRNS), else 4 (measured: each kind's largest size and 1 row more). A 1-bit picture is
/// Format_Mono; with a tRNS chunk Qt's reader gives its colour table an alpha (qpnghandler's setup_qt: the gray of
/// the chunk, or each palette entry's alpha), so its transparent parts meet white. Returns that.
fn png(b: &[u8], head: &mut Header) -> Option<bool> {
    if b.get(12..16)? != b"IHDR" {
        return None;
    }
    let (depth, ctype) = (*b.get(24)?, *b.get(25)?);
    let mut trns = false;
    let mut i = 33usize;
    while let Some(len) = be32(b, i) {
        match b.get(i + 4..i + 8)? {
            b"IDAT" | b"IEND" => break,
            b"tRNS" => trns = true,
            _ => {}
        }
        i = i.checked_add(12)?.checked_add(len as usize)?;
    }
    head.width = be32(b, 16)?;
    head.height = be32(b, 20)?;
    // (libpng's own limit: "Image width exceeds user limit in IHDR", also for the height)
    head.max_side = 1_000_000;
    head.qt = match (ctype, depth) {
        (0, 1) | (3, 1) => QtFormat::Mono,
        (0, 16) if trns => QtFormat::Rgba64,
        (0, 16) => QtFormat::Grayscale16,
        (0, 8) if !trns => QtFormat::Grayscale8,
        (0, _) | (3, _) => QtFormat::Indexed8,
        (2, 16) if !trns => QtFormat::Rgbx64,
        (_, 16) => QtFormat::Rgba64,
        (2, _) if !trns => QtFormat::Rgb32,
        _ => QtFormat::Argb32,
    };
    head.limit_bytes = if depth == 16 && (ctype != 0 || trns) { 8 } else { 4 };
    Some(head.qt == QtFormat::Mono && trns)
}

/// JPEG: the frame header's size and number of components (1 gray, 4 CMYK, else colour), found as libjpeg finds it
/// (jdmarker.c): before each marker it skips any other bytes ("Corrupt JPEG data: N extraneous bytes before marker"),
/// 0xFF fill bytes and 0xFF 0x00 pairs; RST0 to RST7 and TEM have no length; a second start, the end, the scan, a
/// frame kind it doesn't decode or an unknown marker before the frame header stops it.
fn jpeg(b: &[u8], head: &mut Header) -> Option<bool> {
    let mut i = 2usize;
    loop {
        while *b.get(i)? != 0xFF {
            i += 1;
        }
        while *b.get(i + 1)? == 0xFF {
            i += 1;
        }
        let marker = *b.get(i + 1)?;
        i += 2;
        match marker {
            0x00 | 0x01 | 0xD0..=0xD7 => continue,
            0xC0..=0xC3 | 0xC9..=0xCB => {
                head.height = u32::from(be16(b, i + 3)?);
                head.width = u32::from(be16(b, i + 5)?);
                head.qt = match *b.get(i + 7)? {
                    1 => QtFormat::Grayscale8,
                    4 => QtFormat::Cmyk8888,
                    _ => QtFormat::Rgb32,
                };
                // (JPEG_MAX_DIMENSION: "Maximum supported image dimension is 65500 pixels")
                head.max_side = 65_500;
                return Some(false);
            }
            0xC4 | 0xCC | 0xDB..=0xDD | 0xE0..=0xEF | 0xFE => {
                let len = usize::from(be16(b, i)?);
                if len < 2 {
                    return None;
                }
                i += len;
            }
            _ => return None,
        }
    }
}

/// GIF: the logical screen's size; ARGB32 when the first frame's control block names a transparent colour, else
/// RGB32, with the screen's background colour around a smaller first frame (Qt reads the first frame only). A screen
/// side of 0 Qt takes from the first frame's corner (its left + width, top + height); image is given that screen in a
/// copy.
fn gif(b: &[u8], head: &mut Header) -> Option<bool> {
    let (mut w, mut h) = (u32::from(le16(b, 6)?), u32::from(le16(b, 8)?));
    let (flags, background) = (*b.get(10)?, usize::from(*b.get(11)?));
    let table = if flags & 0x80 != 0 { 3 << ((flags & 7) + 1) } else { 0 };
    let colour: Option<[u8; 3]> =
        if 3 * background < table { b.get(13 + 3 * background..16 + 3 * background)?.try_into().ok() } else { None };
    let mut i = 13 + table;
    let mut transparent = false;
    loop {
        match *b.get(i)? {
            0x21 => {
                if *b.get(i + 1)? == 0xF9 {
                    transparent = b.get(i + 3)? & 1 != 0;
                }
                i += 2;
                loop {
                    let n = usize::from(*b.get(i)?);
                    i += 1 + n;
                    if n == 0 {
                        break;
                    }
                }
            }
            0x2C => break,
            _ => return None,
        }
    }
    let frame = [le16(b, i + 1)?, le16(b, i + 3)?, le16(b, i + 5)?, le16(b, i + 7)?].map(u32::from);
    if w == 0 || h == 0 {
        if w == 0 {
            w = frame[0] + frame[2];
        }
        if h == 0 {
            h = frame[1] + frame[3];
        }
        let mut screen = u16::try_from(w).ok()?.to_le_bytes().to_vec();
        screen.extend_from_slice(&u16::try_from(h).ok()?.to_le_bytes());
        head.edits.push((6..10, screen));
    }
    head.width = w;
    head.height = h;
    head.qt = if transparent { QtFormat::Argb32 } else { QtFormat::Rgb32 };
    if let Some(colour) = colour.filter(|_| !transparent && frame != [0, 0, w, h]) {
        head.quirk = Quirk::GifBackground(frame, colour);
    }
    Some(false)
}

/// BMP, as Qt's reader takes it (measured, file by file):
/// - headers of 12 (OS/2 1.x), 40, 64 (OS/2 2.x), 108 (V4) and 124 (V5) bytes; Qt reads any other size as an OS/2 1.x
///   header, whose height is then 0 (52 and 56: refused);
/// - Mono for 1 bit, Indexed8 up to 8, else RGB32, or ARGB32 when a V4 or V5 header's alpha mask is set and the
///   pixels are 32-bit (with bit fields or not) or 16-bit bit fields: Qt ignores the alpha mask of other pictures, and
///   takes a 32-bit picture's colours without bit fields from their usual bytes, whatever the masks say.
fn bmp(b: &[u8], head: &mut Header) -> Option<bool> {
    let size = le32(b, 14)?;
    let (w, h, bits, compression) = match size {
        12 => (u32::from(le16(b, 18)?), u32::from(le16(b, 20)?), le16(b, 24)?, 0),
        40 | 64 | 108 | 124 => (le32(b, 18)?, (le32(b, 22)? as i32).unsigned_abs(), le16(b, 28)?, le32(b, 30)?),
        _ => return None,
    };
    // (an OS/2 2.x header's masks of bit fields come after its 64 bytes; the others' at 54, inside a V4 or V5)
    let masks_at = if size == 64 { 78 } else { 54 };
    let mask =
        |n: usize| -> Option<u32> { if compression == 3 || size >= 108 { le32(b, masks_at + 4 * n) } else { Some(0) } };
    let alpha_mask = if size >= 108 { mask(3)? } else { 0 };
    head.width = w;
    head.height = h;
    head.qt = match bits {
        1 => QtFormat::Mono,
        2..=8 => QtFormat::Indexed8,
        32 if alpha_mask != 0 && matches!(compression, 0 | 3) => QtFormat::Argb32,
        16 if alpha_mask != 0 && compression == 3 => QtFormat::Argb32,
        _ => QtFormat::Rgb32,
    };
    // (image takes no alpha without bit fields: it is told it has them, with the usual colour masks)
    if head.qt == QtFormat::Argb32 && compression == 0 {
        head.edits.push((30..34, 3u32.to_le_bytes().to_vec()));
        head.edits.push((54..66, [0xFF_0000u32, 0xFF00, 0xFF].iter().flat_map(|m| m.to_le_bytes()).collect()));
    }
    // (image doesn't know the OS/2 2.x header, whose first 40 bytes are Windows' own: its copy leaves the 24 OS/2
    // bytes out, and the pixels' offset moves with them)
    if size == 64 {
        let offset = le32(b, 10)?.checked_sub(24).filter(|o| *o >= 54)?;
        head.edits.push((10..14, offset.to_le_bytes().to_vec()));
        head.edits.push((14..18, 40u32.to_le_bytes().to_vec()));
        head.edits.push((54..78, Vec::new()));
    }
    let levels = match (bits, compression) {
        (16, 0) => [5, 5, 5],
        (16 | 32, 3) => [mask(0)?.count_ones(), mask(1)?.count_ones(), mask(2)?.count_ones()],
        _ => [8, 8, 8],
    };
    if levels.iter().any(|n| (3..=6).contains(n)) {
        head.quirk = Quirk::BmpLevels(levels);
    }
    Some(false)
}

/// WebP: ARGB32 for alpha (VP8L's flag, VP8X's) or an animation, else RGB32.
fn webp(b: &[u8], head: &mut Header) -> Option<bool> {
    let data = 20;
    let (w, h, alpha) = match b.get(12..16)? {
        b"VP8L" => {
            let bits = le32(b, data + 1)?;
            ((bits & 0x3FFF) + 1, ((bits >> 14) & 0x3FFF) + 1, bits >> 28 & 1 != 0)
        }
        b"VP8X" => {
            let flags = *b.get(data)?;
            ((le32(b, data + 4)? & 0xFF_FFFF) + 1, (le32(b, data + 7)? & 0xFF_FFFF) + 1, flags & 0x12 != 0)
        }
        b"VP8 " => (u32::from(le16(b, data + 6)? & 0x3FFF), u32::from(le16(b, data + 8)? & 0x3FFF), false),
        _ => return None,
    };
    head.width = w;
    head.height = h;
    head.qt = if alpha { QtFormat::Argb32 } else { QtFormat::Rgb32 };
    Some(false)
}

/// TIFF and BigTIFF: the first page's tags. Qt counts 8 bytes a pixel for 16-bit RGB, else 4.
fn tiff(b: &[u8], head: &mut Header) -> Option<bool> {
    let big = match b.get(0..2)? {
        b"II" => false,
        b"MM" => true,
        _ => return None,
    };
    let u16_at = |i: usize| -> Option<u32> {
        at(b, i).map(|v| u32::from(if big { u16::from_be_bytes(v) } else { u16::from_le_bytes(v) }))
    };
    let u32_at =
        |i: usize| -> Option<u32> { at(b, i).map(|v| if big { u32::from_be_bytes(v) } else { u32::from_le_bytes(v) }) };
    let u64_at =
        |i: usize| -> Option<u64> { at(b, i).map(|v| if big { u64::from_be_bytes(v) } else { u64::from_le_bytes(v) }) };
    // (BigTIFF, 43: offsets and counts of 8 bytes, entries of 20 bytes with an 8-byte field; else 4, 12 and 4)
    let wide = match u16_at(2)? {
        42 => false,
        43 => true,
        _ => return None,
    };
    let field: usize = if wide { 8 } else { 4 };
    let offset = |i: usize| -> Option<usize> {
        if wide { u64_at(i).and_then(|v| usize::try_from(v).ok()) } else { u32_at(i).map(|v| v as usize) }
    };
    let ifd = offset(if wide { 8 } else { 4 })?;
    let (count, entries) = if wide { (u64_at(ifd)?, ifd.checked_add(8)?) } else { (u64::from(u16_at(ifd)?), ifd + 2) };
    // (each tag: its type, and where its first value is: in the entry itself when the values fit in its field)
    let mut tags: HashMap<u32, (u32, usize)> = HashMap::new();
    for e in 0..count {
        let entry = entries.checked_add(usize::try_from(e).ok()?.checked_mul(4 + 2 * field)?)?;
        let tag = u16_at(entry)?;
        let typ = u16_at(entry + 2)?;
        let n = if wide { u64_at(entry + 4)? } else { u64::from(u32_at(entry + 4)?) };
        let size = match typ {
            3 => 2,
            4 => 4,
            16 => 8,
            _ => continue,
        };
        let inline = n.checked_mul(size).is_some_and(|s| s <= field as u64);
        let first = if inline { entry + 4 + field } else { offset(entry + 4 + field)? };
        tags.insert(tag, (typ, first));
    }
    let value = |tag: u32, k: usize| -> Option<u32> {
        let &(typ, first) = tags.get(&tag)?;
        match typ {
            3 => u16_at(first.checked_add(2 * k)?),
            4 => u32_at(first.checked_add(4 * k)?),
            _ => u32::try_from(u64_at(first.checked_add(8 * k)?)?).ok(),
        }
    };
    let get = |tag: u32, default: u32| value(tag, 0).unwrap_or(default);
    let (bits, photometric, samples) = (get(258, 1), get(262, 1), get(277, 1));
    // (a tag's first value given a new number, in the tag's own size and the file's byte order)
    let set = |tag: u32, v: u32| -> Option<Edit> {
        let &(typ, first) = tags.get(&tag)?;
        let bytes = match (typ, big) {
            (3, true) => (v as u16).to_be_bytes().to_vec(),
            (3, false) => (v as u16).to_le_bytes().to_vec(),
            (4, true) => v.to_be_bytes().to_vec(),
            (4, false) => v.to_le_bytes().to_vec(),
            (_, true) => u64::from(v).to_be_bytes().to_vec(),
            (_, false) => u64::from(v).to_le_bytes().to_vec(),
        };
        Some((first..first.checked_add(bytes.len())?, bytes))
    };
    head.width = get(256, 0);
    head.height = get(257, 0);
    head.qt = match (photometric, bits) {
        (0 | 1, 1) => QtFormat::Mono,
        (3, 8) | (0, _) => QtFormat::Indexed8,
        (3, _) => QtFormat::Rgb32,
        (1, 16) => QtFormat::Grayscale16,
        (1, _) => QtFormat::Grayscale8,
        (5, _) => QtFormat::Cmyk8888,
        (_, 16) if samples > 3 => QtFormat::Rgba64,
        (_, 16) => QtFormat::Rgbx64,
        _ if samples > 3 => QtFormat::Argb32,
        _ => QtFormat::Rgb32,
    };
    head.limit_bytes = if bits == 16 && photometric == 2 { 8 } else { 4 };
    // (SampleFormat 3: floats, 16 or 32 bits a sample, which Qt holds as such, 4 channels; measured for RGB)
    if get(339, 1) == 3 && photometric == 2 && matches!(bits, 16 | 32) {
        head.qt = match (bits, samples > 3) {
            (16, false) => QtFormat::Rgbx16Fpx4,
            (16, true) => QtFormat::Rgba16Fpx4,
            (_, false) => QtFormat::Rgbx32Fpx4,
            (_, true) => QtFormat::Rgba32Fpx4,
        };
        head.limit_bytes = u64::from(bits) / 2;
        return Some(false);
    }
    if photometric == 3 {
        let n = 1usize << bits.min(16);
        let map = (0..n)
            .map(|i| Some([value(320, i)? >> 8, value(320, n + i)? >> 8, value(320, 2 * n + i)? >> 8].map(|c| c as u8)))
            .collect::<Option<Vec<_>>>()?;
        head.quirk = Quirk::TiffPalette(bits, map);
        head.edits.push(set(262, 1)?);
    } else if matches!(head.qt, QtFormat::Argb32 | QtFormat::Rgba64) {
        // (ExtraSamples. 8 bits: 1 premultiplied and 2 not, which Qt reads through libtiff into
        // ARGB32_Premultiplied; 16 bits: read as stored, RGBA64_Premultiplied for 1, RGBA64 for 2. 0, "unspecified",
        // which image drops and Qt keeps as straight alpha: image is told it is 2)
        match (value(338, 0), head.qt) {
            (Some(1), QtFormat::Argb32) => {
                (head.qt, head.quirk) = (QtFormat::Argb32Premultiplied, Quirk::TiffAssociated)
            }
            (Some(2), QtFormat::Argb32) => {
                (head.qt, head.quirk) = (QtFormat::Argb32Premultiplied, Quirk::TiffUnassociated)
            }
            (Some(1), _) => head.qt = QtFormat::Rgba64Premultiplied,
            (Some(0), _) => head.edits.push(set(338, 2)?),
            _ => {}
        }
    }
    Some(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qt_rounding_rules() {
        // (Qt's x / 255 is not always the nearest: 239 x 247 / 255 is 231.502, Qt gives 231, libtiff 232; the white
        // over it lets through 255 - alpha. toArgb32 rounds x / 257 to the nearest)
        assert_eq!((div255(239 * 247), div255(255 * 255), div255(0)), (231, 255, 0));
        assert!((0..=65535u32).all(|x| to8(x as u16) == (x * 2 + 257) / 514));
        assert_eq!(over_white(0), [255, 255, 255]);
        assert_eq!(over_white(premultiply(0x80ff0000)), [255, 127, 127]);
    }
}
