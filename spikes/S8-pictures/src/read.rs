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
    /// A TIFF whose alpha is stored premultiplied (ExtraSamples 1): its values go to Qt as they are.
    TiffAssociated,
    /// A TIFF whose alpha isn't (ExtraSamples 2): libtiff premultiplies it, rounding x / 255 to the nearest, which
    /// is not quite Qt's own rounding.
    TiffUnassociated,
}

/// What the header says: the kind (by the file's first bytes, as Qt reads by content whatever the name), the
/// size, Qt's format, the bytes per pixel that Qt's size limit counts, and how Qt's reader differs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    pub kind: ImageFormat,
    pub width: u32,
    pub height: u32,
    pub qt: QtFormat,
    pub limit_bytes: u64,
    pub quirk: Quirk,
    /// Bytes to put at an offset in a copy of the file before image decodes it: one header field that makes image
    /// read the pixels Qt reads.
    pub patch: Option<(usize, Vec<u8>)>,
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
    /// The header asks for more than Qt's allocation limit.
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
    if u64::from(header.width) * u64::from(header.height) * header.limit_bytes > LIMIT {
        return Err(Refusal::TooLarge);
    }
    let data = match &header.patch {
        Some((at, new)) => {
            let mut copy = bytes.to_vec();
            copy[*at..*at + new.len()].copy_from_slice(new);
            Cow::Owned(copy)
        }
        None => Cow::Borrowed(bytes),
    };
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

/// The TGA 2.0 footer: Qt reads a TGA only with it, and it is the only mark a TGA file has.
const TGA_FOOTER: &[u8] = b"TRUEVISION-XFILE.\0";

/// The header of a file of a kind that is read, or None. The six kinds the tracer lists, and ICO, CUR, PBM, PGM,
/// PPM and TGA, which Qt reads too and image reads the same (SVG, XPM, XBM, WBMP and ICNS image can't read).
pub fn header(b: &[u8]) -> Option<Header> {
    let kind = match image::guess_format(b) {
        Ok(kind) => kind,
        Err(_) if b.ends_with(TGA_FOOTER) => ImageFormat::Tga,
        Err(_) => return None,
    };
    let mut head =
        Header { kind, width: 0, height: 0, qt: QtFormat::Rgb32, limit_bytes: 4, quirk: Quirk::None, patch: None };
    match kind {
        ImageFormat::Png => png(b, &mut head)?,
        ImageFormat::Jpeg => jpeg(b, &mut head)?,
        ImageFormat::Gif => gif(b, &mut head)?,
        ImageFormat::Bmp => bmp(b, &mut head)?,
        ImageFormat::WebP => webp(b, &mut head)?,
        ImageFormat::Tiff => tiff(b, &mut head)?,
        ImageFormat::Ico | ImageFormat::Pnm | ImageFormat::Tga => other(b, &mut head)?,
        _ => return None,
    }
    Some(head)
}

/// ICO and CUR (Qt: ARGB32 premultiplied), PNM and TGA (Qt's format follows the pixels): the size and pixels from
/// image's own header reader.
fn other(b: &[u8], head: &mut Header) -> Option<()> {
    use image::{ColorType, ImageDecoder};
    let decoder = ImageReader::with_format(Cursor::new(b), head.kind).into_decoder().ok()?;
    (head.width, head.height) = decoder.dimensions();
    head.qt = match (head.kind, decoder.color_type()) {
        (ImageFormat::Ico, _) => QtFormat::Argb32Premultiplied,
        (ImageFormat::Tga, _) => QtFormat::Argb32,
        (_, _) if matches!(b.get(..2), Some(b"P1" | b"P4")) => QtFormat::Mono,
        (_, ColorType::L8) => QtFormat::Grayscale8,
        (_, ColorType::L16) => QtFormat::Grayscale16,
        (_, ColorType::Rgb8) => QtFormat::Rgb32,
        (_, ColorType::Rgb16) => QtFormat::Rgbx64,
        (_, ColorType::Rgba16 | ColorType::La16) => QtFormat::Rgba64,
        _ => QtFormat::Argb32,
    };
    Some(())
}

fn be32(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

fn le32(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

fn le16(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?))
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

/// JPEG: the frame header's size and number of components (1 gray, 4 CMYK, else colour).
fn jpeg(b: &[u8], head: &mut Header) -> Option<()> {
    let mut i = 2usize;
    loop {
        if *b.get(i)? != 0xFF {
            return None;
        }
        let marker = *b.get(i + 1)?;
        if marker == 0xFF {
            i += 1;
            continue;
        }
        let len = usize::from(u16::from_be_bytes(b.get(i + 2..i + 4)?.try_into().ok()?));
        if (0xC0..=0xCF).contains(&marker) && !matches!(marker, 0xC4 | 0xC8 | 0xCC) {
            head.height = u32::from(u16::from_be_bytes(b.get(i + 5..i + 7)?.try_into().ok()?));
            head.width = u32::from(u16::from_be_bytes(b.get(i + 7..i + 9)?.try_into().ok()?));
            head.qt = match *b.get(i + 9)? {
                1 => QtFormat::Grayscale8,
                4 => QtFormat::Cmyk8888,
                _ => QtFormat::Rgb32,
            };
            return Some(());
        }
        i += 2 + len;
    }
}

/// GIF: the logical screen's size; ARGB32 when the first frame's control block names a transparent colour, else
/// RGB32, with the screen's background colour around a smaller first frame (Qt reads the first frame only).
fn gif(b: &[u8], head: &mut Header) -> Option<()> {
    let (w, h) = (u32::from(le16(b, 6)?), u32::from(le16(b, 8)?));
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
    head.width = w;
    head.height = h;
    head.qt = if transparent { QtFormat::Argb32 } else { QtFormat::Rgb32 };
    if let Some(colour) = colour.filter(|_| !transparent && frame != [0, 0, w, h]) {
        head.quirk = Quirk::GifBackground(frame, colour);
    }
    Some(())
}

/// BMP: Mono for 1 bit, Indexed8 up to 8, else RGB32, or ARGB32 when a V3 or later header has an alpha mask (also
/// without bit fields: then image is told to use the header's masks, as Qt does).
fn bmp(b: &[u8], head: &mut Header) -> Option<()> {
    let size = le32(b, 14)?;
    let (w, h, bits, compression) = if size == 12 {
        (u32::from(le16(b, 18)?), u32::from(le16(b, 20)?), le16(b, 24)?, 0)
    } else {
        (le32(b, 18)?, (le32(b, 22)? as i32).unsigned_abs(), le16(b, 28)?, le32(b, 30)?)
    };
    let masks =
        |n: usize| -> Option<u32> { if compression == 3 || size >= 56 { le32(b, 54 + 4 * n) } else { Some(0) } };
    let alpha_mask = if size >= 56 { masks(3)? } else { 0 };
    head.width = w;
    head.height = h;
    head.qt = match bits {
        1 => QtFormat::Mono,
        2..=8 => QtFormat::Indexed8,
        _ if alpha_mask != 0 && matches!(compression, 0 | 3) => QtFormat::Argb32,
        _ => QtFormat::Rgb32,
    };
    if head.qt == QtFormat::Argb32 && compression == 0 {
        head.patch = Some((30, 3u32.to_le_bytes().to_vec()));
    }
    let levels = match (bits, compression) {
        (16, 0) => [5, 5, 5],
        (16 | 32, 3) => [masks(0)?.count_ones(), masks(1)?.count_ones(), masks(2)?.count_ones()],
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

/// TIFF: the first page's tags. Qt counts 8 bytes a pixel for 16-bit RGB, else 4.
fn tiff(b: &[u8], head: &mut Header) -> Option<()> {
    let big = match b.get(0..2)? {
        b"II" => false,
        b"MM" => true,
        _ => return None,
    };
    let u16_at = |i: usize| -> Option<u32> {
        let v: [u8; 2] = b.get(i..i + 2)?.try_into().ok()?;
        Some(u32::from(if big { u16::from_be_bytes(v) } else { u16::from_le_bytes(v) }))
    };
    let u32_at = |i: usize| -> Option<u32> {
        let v: [u8; 4] = b.get(i..i + 4)?.try_into().ok()?;
        Some(if big { u32::from_be_bytes(v) } else { u32::from_le_bytes(v) })
    };
    let ifd = u32_at(4)? as usize;
    // (each tag: its type, count, and where its first value is: in the entry itself when the values fit in 4 bytes)
    let mut tags: HashMap<u32, (u32, u32, usize)> = HashMap::new();
    for e in 0..u16_at(ifd)? as usize {
        let at = ifd + 2 + 12 * e;
        let (tag, typ, n) = (u16_at(at)?, u16_at(at + 2)?, u32_at(at + 4)?);
        let size = match typ {
            3 => 2,
            4 => 4,
            _ => continue,
        };
        let first = if size * n as usize <= 4 { at + 8 } else { u32_at(at + 8)? as usize };
        tags.insert(tag, (typ, n, first));
    }
    let value = |tag: u32, k: usize| -> Option<u32> {
        let &(typ, _, first) = tags.get(&tag)?;
        if typ == 3 { u16_at(first + 2 * k) } else { u32_at(first + 4 * k) }
    };
    let get = |tag: u32, default: u32| value(tag, 0).unwrap_or(default);
    let (bits, photometric, samples) = (get(258, 1), get(262, 1), get(277, 1));
    // (a tag's first value given a new number, in the tag's own size and the file's byte order)
    let set = |tag: u32, v: u32| -> Option<(usize, Vec<u8>)> {
        let &(typ, _, first) = tags.get(&tag)?;
        let bytes = match (typ, big) {
            (3, true) => (v as u16).to_be_bytes().to_vec(),
            (3, false) => (v as u16).to_le_bytes().to_vec(),
            (_, true) => v.to_be_bytes().to_vec(),
            (_, false) => v.to_le_bytes().to_vec(),
        };
        Some((first, bytes))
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
        head.patch = Some(set(262, 1)?);
    } else if head.qt == QtFormat::Argb32 {
        // (ExtraSamples: 1 premultiplied and 2 not, which Qt reads through libtiff into ARGB32_Premultiplied; 0,
        // "unspecified", which image drops and Qt keeps as straight alpha: image is told it is 2)
        match value(338, 0) {
            Some(1) => (head.qt, head.quirk) = (QtFormat::Argb32Premultiplied, Quirk::TiffAssociated),
            Some(2) => (head.qt, head.quirk) = (QtFormat::Argb32Premultiplied, Quirk::TiffUnassociated),
            Some(0) => head.patch = Some(set(338, 2)?),
            _ => {}
        }
    }
    Some(())
}
