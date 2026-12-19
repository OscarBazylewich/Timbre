//! A picture file read as 1.7.17's tracer reads it (ui\trace_window.py): `QImage(path)` (a null picture gives the
//! box "Can't read this image file. Supported formats: PNG, JPG, WebP, BMP, GIF, TIFF."), then `rgb_of`: the
//! picture on white, scaled down smoothly to MAX_PIXELS (16 MP) at most. Decoding is the image crate's; what Qt
//! does around it (which kinds and sizes it takes, the format it holds the pixels in, how that format meets white
//! and how it scales, and where its readers differ from image's) is copied here.

use crate::qt::{self, Fetch};
use image::{DynamicImage, ImageFormat, ImageReader};
use std::borrow::Cow;
use std::collections::HashMap;
use std::io::Cursor;
use std::ops::Range;

/// Qt 6.11's QImageReader::allocationLimit: a picture whose header asks for more bytes is refused before its
/// pixels are read ("QImageIOHandler: Rejecting image as it exceeds the current allocation limit of 256
/// megabytes").
pub const LIMIT: u64 = 256 << 20;
/// trace_core.MAX_PIXELS: a larger picture is scaled down to this many pixels.
pub const MAX_PIXELS: f64 = 16e6;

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
        }
    }

    fn fetch(self) -> Fetch {
        match self {
            Self::Rgb32 | Self::Argb32Premultiplied => Fetch::Argb32Pm,
            _ => Fetch::Generic,
        }
    }

    /// The format has no alpha, so any alpha the decoder reports is dropped.
    fn opaque(self) -> bool {
        matches!(self, Self::Mono | Self::Grayscale8 | Self::Grayscale16 | Self::Rgb32 | Self::Rgbx64 | Self::Cmyk8888)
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

/// What the header says: the kind (by the file's first bytes, as Qt reads by content whatever the name), the
/// size, Qt's format, the bytes per pixel that Qt's size limit counts, and how Qt's reader differs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    pub kind: ImageFormat,
    pub width: u32,
    pub height: u32,
    pub qt: QtFormat,
    pub limit_bytes: u64,
    /// The longest side the kind's reader in Qt takes (libpng's 1,000,000, libjpeg's 65,500; measured).
    pub max_side: u32,
    pub quirk: Quirk,
    /// Changes to a copy of the file before image decodes it: header fields that make image read the pixels Qt
    /// reads.
    pub edits: Vec<Edit>,
}

/// The picture the tracer gets: RGB, 3 bytes a pixel, rows top first.
#[derive(Clone, Debug)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub rgb: Vec<u8>,
    pub header: Header,
}

/// Why there is no picture. The tracer says the same words for each (TR-203).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Not one of the six kinds, or a header that can't be read.
    NotAPicture,
    /// The header asks for more than Qt's allocation limit, or a side longer than its reader takes.
    TooLarge,
    /// The decoder stopped (a cut or broken file): its words, for the log.
    Broken(String),
}

/// The words of the box titled "Trace" for every picture that isn't read (trace_window.open_file, TR-203).
pub const CANT_READ: &str = "Can't read this image file. Supported formats: PNG, JPG, WebP, BMP, GIF, TIFF.";

/// The picture's name and its JPEG mark from the file's name, as open_file has them (TR-204): the name without its
/// suffix, and a suffix .jpg, .jpeg or .jfif (any case) marks a JPEG, whatever the file holds. Python's
/// os.path.splitext: the suffix starts at the last dot, unless only dots come before it.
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
    let img = ImageReader::with_format(Cursor::new(&*data), header.kind)
        .decode()
        .map_err(|e| Refusal::Broken(e.to_string()))?;
    let (w, h) = (img.width() as usize, img.height() as usize);
    let (dw, dh) = scaled_size(w, h, max_pixels);
    let rgb = match img {
        // (an opaque 8-bit picture that keeps its size reaches the tracer as decoded: Qt's drawing on white changes
        // nothing in it)
        DynamicImage::ImageRgb8(b) if (dw, dh) == (w, h) && header.qt.opaque() && header.quirk == Quirk::None => {
            b.into_raw()
        }
        img => {
            let pm = premultiplied(&img, &header);
            let pm = if (dw, dh) == (w, h) { pm } else { qt::smooth_scale(&pm, w, h, dw, dh, header.qt.fetch()) };
            let mut rgb = Vec::with_capacity(pm.len() * 3);
            for p in pm {
                rgb.extend_from_slice(&qt::over_white(p));
            }
            rgb
        }
    };
    Ok(Picture { width: dw, height: dh, rgb, header })
}

/// The file with the header's edits made, as a copy (the file itself when there are none); None when an edit
/// doesn't fit the file.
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

/// rgb_of's size: k = sqrt(MAX_PIXELS / pixels) at most 1, each side rounded as Python's round() does (a tie to
/// the even number: 62.5 gives 62), at least 1.
pub fn scaled_size(w: usize, h: usize, max_pixels: f64) -> (usize, usize) {
    let k = (max_pixels / (w * h).max(1) as f64).sqrt().min(1.0);
    let side = |n: usize| ((n as f64 * k).round_ties_even() as usize).max(1);
    (side(w), side(h))
}

/// The picture as Qt's 8-bit premultiplied ARGB, converted from the format Qt holds it in.
fn premultiplied(img: &DynamicImage, header: &Header) -> Vec<u32> {
    let w = img.width();
    match header.qt {
        QtFormat::Grayscale16 => img
            .to_luma16()
            .pixels()
            .map(|p| {
                let g = qt::to8(p.0[0]);
                0xff00_0000 | (g << 16) | (g << 8) | g
            })
            .collect(),
        QtFormat::Rgbx64 | QtFormat::Rgba64 => img
            .to_rgba16()
            .pixels()
            .map(|p| {
                let [r, g, b, a] = p.0;
                qt::rgba64_to_pm(r, g, b, if header.qt == QtFormat::Rgbx64 { 0xffff } else { a })
            })
            .collect(),
        // (already premultiplied: each channel to 8 bits, toArgb32's rounding)
        QtFormat::Rgba64Premultiplied => img
            .to_rgba16()
            .pixels()
            .map(|p| {
                let [r, g, b, a] = p.0.map(qt::to8);
                (a << 24) | (r << 16) | (g << 8) | b
            })
            .collect(),
        f => {
            let mut px = argb(img);
            for (i, p) in px.iter_mut().enumerate() {
                let [mut a, mut r, mut g, mut b] = p.to_be_bytes().map(u32::from);
                match &header.quirk {
                    Quirk::BmpLevels([rb, gb, bb]) => [r, g, b] = [widen(r, *rb), widen(g, *gb), widen(b, *bb)],
                    Quirk::GifBackground([fx, fy, fw, fh], colour) => {
                        let (x, y) = (i as u32 % w, i as u32 / w);
                        if x < *fx || y < *fy || x >= fx + fw || y >= fy + fh {
                            [r, g, b] = colour.map(u32::from);
                        }
                    }
                    Quirk::TiffPalette(bits, map) => {
                        let top = (1 << bits) - 1;
                        [r, g, b] =
                            map.get(((r * top + 127) / 255) as usize).copied().unwrap_or_default().map(u32::from)
                    }
                    _ => {}
                }
                if f.opaque() {
                    a = 255;
                }
                let argb = (a << 24) | (r << 16) | (g << 8) | b;
                *p = match header.quirk {
                    _ if a == 255 => argb,
                    Quirk::TiffAssociated => argb,
                    Quirk::TiffUnassociated => libtiff_premultiply(argb),
                    _ => qt::premultiply(argb),
                };
            }
            px
        }
    }
}

/// The 8-bit pixels as ARGB (not premultiplied), straight from the decoded buffer.
fn argb(img: &DynamicImage) -> Vec<u32> {
    let pack = |a: u8, r: u8, g: u8, b: u8| u32::from_be_bytes([a, r, g, b]);
    match img {
        DynamicImage::ImageRgb8(b) => {
            b.as_raw().as_chunks::<3>().0.iter().map(|c| pack(255, c[0], c[1], c[2])).collect()
        }
        DynamicImage::ImageRgba8(b) => {
            b.as_raw().as_chunks::<4>().0.iter().map(|c| pack(c[3], c[0], c[1], c[2])).collect()
        }
        DynamicImage::ImageLuma8(b) => b.as_raw().iter().map(|&g| pack(255, g, g, g)).collect(),
        DynamicImage::ImageLumaA8(b) => {
            b.as_raw().as_chunks::<2>().0.iter().map(|c| pack(c[1], c[0], c[0], c[0])).collect()
        }
        other => other.to_rgba8().as_raw().as_chunks::<4>().0.iter().map(|c| pack(c[3], c[0], c[1], c[2])).collect(),
    }
}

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

// ---------------------------------------------------------------- the headers, as Qt reads them

/// The header of a file of one of the six kinds the tracer names, or None. Qt reads more kinds (ICO, CUR, PBM,
/// PGM, PPM, TGA, SVG, XPM, XBM, WBMP, ICNS), but image reads none of them as Qt does or can't read them at all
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
        limit_bytes: 4,
        max_side: u32::MAX,
        quirk: Quirk::None,
        edits: Vec::new(),
    };
    match kind {
        ImageFormat::Png => png(b, &mut head)?,
        ImageFormat::Jpeg => jpeg(b, &mut head)?,
        ImageFormat::Gif => gif(b, &mut head)?,
        ImageFormat::Bmp => bmp(b, &mut head)?,
        ImageFormat::WebP => webp(b, &mut head)?,
        ImageFormat::Tiff => tiff(b, &mut head)?,
        _ => return None,
    }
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

/// PNG: the IHDR, and whether a tRNS chunk comes before the pixels. Qt counts 8 bytes a pixel for 16-bit colour
/// or alpha (also a 16-bit gray with tRNS), else 4 (measured: each kind's largest size and 1 row more).
fn png(b: &[u8], head: &mut Header) -> Option<()> {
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
    Some(())
}

/// JPEG: the frame header's size and number of components (1 gray, 4 CMYK, else colour), found as libjpeg finds
/// it (jdmarker.c): before each marker it skips any other bytes ("Corrupt JPEG data: N extraneous bytes before
/// marker"), 0xFF fill bytes and 0xFF 0x00 pairs; RST0 to RST7 and TEM have no length; a second start, the end,
/// the scan, a frame kind it doesn't decode or an unknown marker before the frame header stops it.
fn jpeg(b: &[u8], head: &mut Header) -> Option<()> {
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
                return Some(());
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
/// RGB32, with the screen's background colour around a smaller first frame (Qt reads the first frame only). A
/// screen side of 0 Qt takes from the first frame's corner (its left + width, top + height); image is given that
/// screen in a copy.
fn gif(b: &[u8], head: &mut Header) -> Option<()> {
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
    Some(())
}

/// BMP, as Qt's reader takes it (measured, file by file):
/// - headers of 12 (OS/2 1.x), 40, 64 (OS/2 2.x), 108 (V4) and 124 (V5) bytes; Qt reads any other size as an OS/2
///   1.x header, whose height is then 0 (52 and 56: refused);
/// - Mono for 1 bit, Indexed8 up to 8, else RGB32, or ARGB32 when a V4 or V5 header's alpha mask is set and the
///   pixels are 32-bit (with bit fields or not) or 16-bit bit fields: Qt ignores the alpha mask of other pictures,
///   and takes a 32-bit picture's colours without bit fields from their usual bytes, whatever the masks say.
fn bmp(b: &[u8], head: &mut Header) -> Option<()> {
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
    Some(())
}

/// WebP: ARGB32 for alpha (VP8L's flag, VP8X's) or an animation, else RGB32.
fn webp(b: &[u8], head: &mut Header) -> Option<()> {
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
    Some(())
}

/// TIFF and BigTIFF: the first page's tags. Qt counts 8 bytes a pixel for 16-bit RGB, else 4.
fn tiff(b: &[u8], head: &mut Header) -> Option<()> {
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
    if photometric == 3 {
        let n = 1usize << bits.min(16);
        let map = (0..n)
            .map(|i| Some([value(320, i)? >> 8, value(320, n + i)? >> 8, value(320, 2 * n + i)? >> 8].map(|c| c as u8)))
            .collect::<Option<Vec<_>>>()?;
        head.quirk = Quirk::TiffPalette(bits, map);
        head.edits.push(set(262, 1)?);
    } else if matches!(head.qt, QtFormat::Argb32 | QtFormat::Rgba64) {
        // (ExtraSamples. 8 bits: 1 premultiplied and 2 not, which Qt reads through libtiff into
        // ARGB32_Premultiplied; 16 bits: read as stored, RGBA64_Premultiplied for 1, RGBA64 for 2. 0,
        // "unspecified", which image drops and Qt keeps as straight alpha: image is told it is 2)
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
    Some(())
}
