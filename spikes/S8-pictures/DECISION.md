# S8: pictures read as 1.7.17 reads them, decided

Spike S8 of the move (plan 3.3). Measured 2026-12-19 on this PC: AMD Ryzen 9 7940HX (it has AVX2, which decides
some of Qt's code below), Windows 11 Home 10.0.26300. "1.7.17" is python-final's app with Qt 6.11.2 (PySide6
6.11.2); "here" is the image crate 0.25.10 (its readers: png 0.18.1, zune-jpeg 0.5, gif 0.14.2, image-webp 0.2,
tiff 0.11.3, and its own BMP reader; its ICO, PNM and TGA readers only measured) with Rust 1.100.1.

## The short answer

- **The new app can read pictures as 1.7.17 does, byte for byte.** Of 217 recorded cases (196 pictures, 21 of
  them also scaled), 192 give exactly the RGB picture 1.7.17's tracer gets, with the same same-picture mark, or are
  refused by both. That holds for the 16 MP scale (21 cases at a small size, and two 24 MP pictures at full size:
  0 bytes differ) and for the white under transparent parts (39 cases with alpha).
- It takes the image crate plus what Qt does around decoding: which kinds and sizes Qt takes, the format Qt holds
  each picture in, how that format meets white, Qt's own smooth scale, and the places where Qt's readers take a
  file otherwise than image's (some by a header field changed in a copy of the file before image decodes it). That
  is `src\read.rs` and `src\qt.rs` (about 900 lines with their comments).
- It is faster: a 16 MP picture is read in 0.03 to 0.05 s (1.7.17: 0.12 to 0.15 s); a 24 MP one, scaled to
  16 MP, in 0.13 to 0.17 s (1.7.17: 0.17 to 0.22 s).
- Of the 25 cases that differ, 1 is a fault of 1.7.17 (its picture changes from run to run), 3 are broken files
  (a cut BMP, GIF and JPEG), 3 are TIFFs the image crate can't read (4 bits a sample; gray with alpha, 8 and 16
  bits) and 18 are files of the 11 other kinds Qt reads, which this reading refuses on purpose (ICO, CUR, PBM, PGM,
  PPM and TGA, which image reads otherwise than Qt; SVG, XPM, XBM, WBMP and ICNS, which it can't read): "Where it
  can't hold", below.

## How it was measured

- **The pictures** (`pictures\`, 196 files, 0.85 MB) are made by `record_pictures.py`, the same at every run,
  nothing downloaded. PNG, GIF, TIFF (BigTIFF too), BMP, ICO, CUR, PGM, PPM, PAM and TGA files and the EXIF blocks
  are written byte by byte; JPEG by Qt's writer, and by small encoders of the recorder's own for the samplings Qt's
  writer can't make (4:2:2, 4:4:0, 4:1:1, restart marks) and for the widest sides; WebP by Qt's writer, its EXIF
  and animated forms put together by hand; the `other-` ICO, CUR, ICNS, PBM, PGM, PPM, XBM, XPM and WBMP by Qt's
  writers (Qt's "cur" writer makes an ICO, so a real CUR is written by hand too).
- **The record** (`qt\`: `records.json`, and Qt's RGB picture of each case as a PNG, 1.10 MB) is made in a copy of
  python-final (`rust\tools\fixtures_common.py`), in a process with no window (Qt's offscreen platform), through
  1.7.17's own steps: `TraceWindow.open_file`, called with a stand-in for the window (it uses only `box` and
  `load_image`), then `trace_window.prepared`, as `load_image` calls it (`rgb_of`, `picture_mark`, `Tracer.load`).
  The scale cases lower `trace_core.MAX_PIXELS` for the call, as `tests\tracer\test_trace_load.py` does, so the
  16 MP scale is recorded on small pictures. Qt's warnings are kept (its size limit says why it refuses, libjpeg
  names the stray bytes it skips). Two recordings differ only in the two cases whose Qt picture comes partly from
  leftover memory (below).
- **The check**: `cargo test` in this folder (14 tests: the 13 of `tests\against_qt.rs` make 224 checks; about
  0.5 s, most of it the check of 24,116 cut or changed pictures); `cargo run --release --example compare` prints
  one line a case.
- **The timing**: `record_pictures.py --big DIR` makes four large pictures in DIR and times 1.7.17's steps on them
  (the fastest of 3 runs); `cargo run --release --example time16mp -- DIR` times this reading and compares the
  pictures. Nothing of DIR is committed.
- **The size limit**: `record_pictures.py --limits` reads header-only files at Qt's boundary for every kind (plain
  Qt; 3 s).

Commands: PY is the main folder's `.venv\Scripts\python.exe -X utf8`; `PY spikes\S8-pictures\record_pictures.py`
records again (6 s).

## The answers

| Question (plan 3.3, S8) | 1.7.17 (Qt 6.11.2) | Here (image 0.25.10 and the rules below) | Cases |
|---|---|---|---|
| EXIF orientation | Not applied. QImage reads a JPEG's and a TIFF's orientation (QImageReader.transformation() gives 4 for orientation 6) and leaves the picture as stored; a PNG's eXIf and a WebP's EXIF it doesn't read | Not applied: image only reports it | JPEG with orientation 2, 3, 6 and 8; PNG eXIf; TIFF Orientation; WebP EXIF |
| 16-bit PNG | Held as RGBX64, RGBA64 or Grayscale16; drawn in 8 bits: alpha premultiplied in 16 bits, then each channel x / 257 rounded | The same numbers from image's 16-bit pixels | RGB, RGBA, gray, gray with alpha, gray with a transparent colour; one fault (below) |
| Animated GIF | The first frame only. Around a first frame smaller than the screen: transparent (so white) when the frame has a transparent colour, else the screen's background colour | image gives the first frame on a transparent screen; the background colour is put in where Qt has it | 10: first frame whole, smaller with and without a transparent colour; interlaced; transparent; a screen of 0 x 0 (Qt takes the first frame's corner); a first frame past the screen |
| WebP | libwebp: lossless, lossy, with alpha; an animation's first frame on a transparent canvas | image-webp: the same pixels, lossy ones too | 7 |
| TIFF | libtiff | The same, with rules for palettes and alpha (8 and 16 bits); BigTIFF too | 31: no compression, LZW, LZW with predictor, Deflate, PackBits; planar; 2 pages (the first read); 8- and 16-bit RGB; gray 8, 16 and 1 bit, white-is-zero; palette; CMYK; alpha associated, unassociated, unspecified and missing, at 8 and 16 bits; big-endian; BigTIFF; gray with alpha (refused here, below) |
| BMP | Qt's own reader | The same, with rules (16-bit colours, which headers, an alpha mask, OS/2 2.x) | 30: 1, 4 and 8 bits, RLE4, RLE8, 16 bits 555, 565 and 1555, 24 bits bottom-up and top-down, 32 bits (the 4th byte ignored), V4 and V5 with alpha with and without bit fields, masks in another order, an alpha mask on 16- and 24-bit pictures (ignored), headers of 52 and 56 bytes (refused by both), OS/2 1.x and 2.x |
| JPEG (not asked; the commonest kind) | libjpeg-turbo | zune-jpeg: the same pixels; the frame header found as libjpeg finds it | 29: quality 50 to 100, 4:2:0, 4:4:4, 4:2:2, 4:4:0, 4:1:1, progressive, optimized, restart marks, gray, CMYK, a colour profile, EXIF, stray bytes after the start mark and before a DQT, SOF or SOS marker, some of them 0xFF 0x00 (libjpeg skips them: "Corrupt JPEG data: 2 extraneous bytes before marker 0xdb"), fill bytes, the widest side (65,500) and one more |
| A 30,000 x 30,000 header | Refused before the pixels are read: "QImageIOHandler: Rejecting image as it exceeds the current allocation limit of 256 megabytes"; the box "Can't read this image file. Supported formats: PNG, JPG, WebP, BMP, GIF, TIFF." | Refused before decoding, by the same limit counted the same way (next section) | 16: each kind at 30,000 (WebP at its largest, 16,383); PNG at the largest size and one row more; 4 headers with sides near 2^32 |
| Transparent parts white | QPainter draws the picture over white: each channel premultiplied (Qt's rounding) plus 255 − alpha | The same formula | 39 |
| The 16 MP scale | `rgb_of`'s QPainter with SmoothPixmapTransform: Qt's bilinear sampling (not an averaging filter: far down it skips pixels) | A port of Qt's sampling (`qt.rs`) | 21 small, 2 at full size |
| Time at 16 MP | (next sections) | | |
| A picture that isn't one | The box above | Refused; the tracer shows the same box | Words, an empty file, noise, a picture of no pixels, a cut PNG, WebP or TIFF, a broken check sum |
| Colour profiles | Not applied: a picture with a ProPhoto RGB profile gives 1.7.17 the same pixels as without it; gAMA ignored too | Not applied | PNG (iCCP), JPEG (ICC), PNG with gAMA |
| Kinds the file dialog doesn't list | ICO, CUR, PBM, PGM, PPM, TGA (only uncompressed colour, with the TGA 2.0 footer), SVG, XPM, XBM, WBMP, ICNS are read (a drop, or "All files") | Refused with the same box: image reads the first six otherwise than Qt (below), and can't read the other five | 23 |
| A suffix that lies | Read by what the file holds | The same (the kind by the first bytes) | PNG named .jpg, .txt and without a suffix; JPEG named .png and .jfif |

### The size limit, measured

Qt refuses a picture when its header asks for more than 256 MB (QImageReader::allocationLimit), counted as the
QImage it would make: 4 bytes a pixel, 8 for 16-bit PNG with colour or alpha (also 16-bit gray with a transparent
colour) and for 16-bit RGB TIFF. Measured with headers 8,192 pixels wide (`--limits`): the largest height read, one
row more refused.

| Kind | Bytes a pixel counted | 8,192 x … read | refused |
|---|---|---|---|
| PNG of 1 to 8 bits (gray, palette, RGB, RGBA, gray with alpha, any transparent colour), and 16-bit gray | 4 | 8,192 | 8,193 |
| PNG 16-bit RGB, RGBA, gray with alpha, gray with a transparent colour | 8 | 4,096 | 4,097 |
| JPEG (gray, colour, CMYK), GIF, BMP (1 to 32 bits), WebP | 4 | 8,192 | 8,193 |
| TIFF 8-bit RGB and RGBA, gray 8 and 16 bits, bilevel, palette | 4 | 8,192 | 8,193 |
| TIFF 16-bit RGB | 8 | 4,096 | 4,097 |

A header at 30,000 of a BMP or a GIF is refused by Qt's readers earlier, without those words; refused all the
same. A PNG at the largest size passes the limit and then fails for want of pixels, in both.

Two of Qt's readers also have a longest side of their own, whatever the size: libpng refuses a side over 1,000,000
("Image width exceeds user limit in IHDR", the height too) and libjpeg one over 65,500 ("Maximum supported image
dimension is 65500 pixels"); measured with a 1,000,000 x 1 PNG and a 65,500 x 1 JPEG (read) and one pixel more
(refused). Here the same.

A header whose sides are near 2^32 asks for more than 2^64 bytes: the size is worked out in 128 bits. In 64 bits
it overflowed: a build with overflow checks (every test build) stopped there, and a release build wrapped to a size
under the limit (a PNG of 2^31 x 2^31 then failed only at its decoder). Qt refuses all four such headers recorded.

### The scale, measured

`rgb_of` makes k = √(16,000,000 / pixels), each side round(side × k) as Python rounds (62.5 gives 62), and
QPainter draws the picture into that size. Qt's code for it (qdrawhelper), as the records show it:

- the position of each sample comes from QTransform's inverse with Qt's shift of 1/65536 pixel, in 16.16 fixed
  point; a row is fetched in pieces of 2,048 pixels, each piece's start worked out again from floating point;
- each sample is two source rows blended down, then two columns blended across, each with weights out of 256 and
  rounded down; formats other than RGB32 go through another fetch whose numbers are the same;
- past half (pictures over 64 MP, possible only between 64 and 67.1 MP because of the size limit), RGB32 and
  ARGB32_Premultiplied go through Qt's AVX2 routine: 8 samples at a time from the four source pixels with weights
  out of 16, the rest as above.

Each rule is needed: with pieces of 1,024 pixels, 3 cases differ (up to 15 levels in 310 to 3,698 bytes); with
the second blend rounded, a fifth of the bytes are 1 off (25,841 of 113,400 at k = 0.9); with weights out of 256
in the groups of 8, 40 to 50 % of the bytes are 1 to 12 off.

On a computer without AVX2, Qt picks SSE2 code that groups 4 samples, not 8 (from Qt's source as remembered, not
measured here): 1.7.17's own picture then differs slightly for pictures over 64 MP. The new app copies this PC's.

### Time

This PC, release build, the fastest of 3 runs. 1.7.17's "open" is `QImage(path)`, its "to RGB" `rgb_of`; here,
"decode" is image alone and "in all" the whole reading. The pictures: a graph-like 1000 x 1000 tile repeated, with
noise in each tile. Measured again after the second round's changes: this reading within 0.002 s of these,
1.7.17's within 0.011 s, 0 bytes differ.

| Picture | 1.7.17 open | 1.7.17 to RGB | 1.7.17 in all | Here decode | Here in all | Bytes that differ |
|---|---|---|---|---|---|---|
| 4000 x 4000 JPEG (16 MP) | 0.121 s | 0.024 s | 0.145 s | 0.054 s | 0.054 s | 0 |
| 4000 x 4000 PNG | 0.096 s | 0.024 s | 0.120 s | 0.033 s | 0.033 s | 0 |
| 6000 x 4000 JPEG (24 MP, to 4899 x 3266) | 0.189 s | 0.034 s | 0.223 s | 0.081 s | 0.170 s | 0 |
| 6000 x 4000 PNG (to 4899 x 3266) | 0.143 s | 0.030 s | 0.173 s | 0.048 s | 0.134 s | 0 |

The same-picture mark takes 0.004 s at 16 MP (1.7.17: 0.003 s). The scale's rows run on up to 8 threads; on one
thread the 24 MP pictures took 0.17 and 0.20 s.

## Where "the same as 1.7.17" can't hold, and what to do

| Case | 1.7.17 | New app | Proposal |
|---|---|---|---|
| A 16-bit RGB PNG with a transparent colour (tRNS) | Scrambled: Qt 6.11.2 reads its 6-byte pixels as 8-byte ones (the first pixel (240, 108, 25) shows as (243, 136, 69)), partly from leftover memory: two recordings gave different pictures | Its true colours | Keep: a fault of 1.7.17 fixed, for the owner's list |
| A cut BMP | Opens; the missing rows are leftover memory (two recordings differed) | Refused with the box above | Keep the refusal |
| A cut GIF | Opens: the rows decoded, black below | Refused | Keep the refusal (image gives no part of a cut GIF) |
| A cut JPEG | Opens: the picture above the cut, gray below | The same, except the one or two block rows at the cut (rows 31 to 48 of 61 here) | Accept |
| A TIFF of 2 or 4 bits a sample (palette or gray), or of gray with alpha (8 or 16 bits) | Opens; gray with alpha as opaque gray (the alpha ignored, a fault of 1.7.17; 16 bits cut to their high byte) | Refused: image's TIFF reader has neither | Accept (old scanner and fax files; gray with alpha is rare); or let the tracer use the tiff crate (already in the build through image) for them: ask 2 |
| A TIFF of YCbCr without compression (subsampling 1 × 1 or 2 × 2) (R20) | Opens with the right colours (libtiff's conversion, BT.601 at full range: 0 of 840 bytes off that formula in the 1 × 1 case) | Refused: image's TIFF reader takes YCbCr only inside JPEG compression | Accept (YCbCr TIFFs come JPEG-compressed as a rule, not measured here); or the tiff crate: ask 2 |
| A TIFF of 16-bit floats (R20) | Opens (Format_RGBX16FPx4) | Refused: image's TIFF reader has no 16-bit floats | Accept (high-dynamic-range and lab pictures; no graph comes as these); or the tiff crate: ask 2 |
| ICO, CUR, PBM, PGM, PPM, TGA | Open | Refused with the same box | Accept: image alone takes 12 of the 18 such files recorded otherwise than Qt (next list); the file dialog lists none of them, the box names the six kinds, and no graph comes as these: ask 1 |
| SVG, XPM, XBM, WBMP, ICNS | Open (Qt's readers) | Refused with the same box | Accept: image has no reader; no graph comes as these; the file dialog lists none, and the box names the six kinds |

R20 (`rust\tracer\src\picture.rs`, 2026-12-21) took these rules over, fixed the spike's two open faults and measured more
forms (the recorder is now `rust\tools\record_tracer_pictures.py`, the pictures and records
`rust\tracer\tests\fixtures\`, the checks `rust\tracer\tests\pictures.rs`). With them: 234 recorded cases (207
pictures, 27 of them also scaled); 206 give exactly 1.7.17's RGB picture with its same-picture mark, or are refused by
both; the 28 that differ are 1 fault of 1.7.17, 3 broken files, 6 TIFFs image can't read (the rows above) and 18
files of the other kinds.

- **A scaled picture with a side over 32,767 px** (a 65,500 x 300 JPEG is 19.6 MP): Qt's 16.16 fixed point can't
  hold the positions there. Qt checks each piece of 2,048 pixels (canUseFastMatrixPath) and fetches the pieces that
  don't fit in floating point: the position m11 × cx + dx, the step m11 added for each sample, less half a pixel; the
  neighbours its floor and the next, the weights the fraction × 256 cut; the four pixels blended down, then across.
  The spike's fixed point wrapped there (or stopped, where overflows are checked). Now byte for byte on 6 recorded
  cases (RGB32 and ARGB32, down to 0.9 and past half, wide and tall); a fixed-point fetch there puts 40 to 644 bytes
  off in 3 of them.
- **A 1-bit PNG with a transparent colour**: Qt holds it as Format_Mono, which has no alpha, but its reader gives the
  colour table's two entries the transparent colour's alpha (gray: the transparent gray's entry; palette: each
  entry's alpha, 100 of 255 too), so its transparent parts meet white. The spike took Format_Mono for opaque and
  showed them in their colour. Now byte for byte (gray and palette).
- **TIFFs of 32-bit floats** (RGB, and RGBA with straight alpha): read as 1.7.17 reads them, byte for byte, now with
  Qt's formats (RGBX32FPx4, RGBA32FPx4) and its size limit for them (16 bytes a pixel).
- Rule 10 is kept: each source row is converted as the scale needs it, so the decoded picture is held once.
- **A damaged animated WebP** stopped image-webp 0.2.5 at one of its own checks as it blends the first frame
  (alpha_blending.rs), in builds with debug assertions, as every test build is; a release build reads such files.
  Found by R20's verifier (25 of 199,000 copies of the small pictures with random bytes changed, all of them
  webp-anim.webp); measured since: 364 of the 21,499 different one-byte changes of that file, and none of those of
  five other WebP files (lossless and lossy, each also with alpha, and one with EXIF). The decode now runs under
  catch_unwind: such a stop is a broken file (the same box; its words go to the log). The check "pictures: a damaged
  animated WebP that stops the decoder …" changes byte 168 (0x4b to 0x4a).

How image's readers take ICO, CUR, PBM, PGM, PPM and TGA otherwise than Qt (`compare`'s "image alone" lines):

- ICO: of two sizes Qt reads the first, image the largest; an entry that is a PNG without alpha image refuses,
  Qt reads; a 32-bit entry's AND mask Qt ignores (its alpha alone counts), image applies it (249 of 768 bytes
  differ); a 16-bit entry Qt refuses, image reads.
- CUR: a real CUR (type 2) image doesn't recognise; Qt's own "cur" writer makes an ICO, which both read.
- PNM: a PAM (P7) Qt refuses, image reads; a maxval under 255 Qt scales otherwise than image (a PGM's v × 255 /
  maxval rounded down; a PPM's through 16 bits, v × 65535 / maxval rounded down, then x / 257 rounded; image's
  v × 255 / maxval to the nearest): 156 and 24 of 180 bytes 1 off in a PGM and a PPM.
- TGA: run-length, gray and colour-mapped TGAs Qt refuses ("Image type not supported"), image reads; in a 16-bit
  TGA Qt takes each pixel's top bit for alpha (0 in the recorded file: all white) and its 5-bit colours as 0 to 31
  (200 shows as 25 when the bit is 1: one more file read with plain Qt, not kept), image shows its colours.

Reading them as 1.7.17 does would take Qt's rules for each of these, for kinds no graph comes as.

Not measured, for want of a writer here: arithmetic-coded and lossless JPEGs.

## Rules for R20 (`rust\tracer\src\picture.rs`; this spike's `src\read.rs` and `src\qt.rs` are the model)

1. **The kind by content, the name by the file's name.** The kind from the first bytes: a JPEG by its start mark
   FF D8 alone (Qt's test; image::guess_format wants FF D8 FF, and libjpeg skips a stray byte after the mark), a
   BigTIFF by `II+\0` or `MM\0+` (image's guess doesn't know it; its TIFF reader reads it), the rest by
   `image::guess_format`. The picture's name is the file's name without its suffix and a suffix .jpg, .jpeg or
   .jfif (any case) marks a JPEG (the default colour tolerance gets 10 more), whatever the file holds, with
   Python's splitext (`name_and_jpeg`; TR-204).
2. **The kinds read**: PNG, JPEG, GIF, BMP, WebP, TIFF (plan 1.3's six features). Any other file is refused (ask 1).
3. **The size limit, before decoding, from the header alone**: refused when width × height × bytes a pixel >
   268,435,456, the bytes as in the table above, worked out in 128 bits; a PNG side over 1,000,000 and a JPEG side
   over 65,500 refused too; a side of 0 is no picture. image's own allocation limit (512 MiB) stays as a second
   guard.
4. **Never apply** EXIF orientation, a colour profile or gAMA.
5. **Qt's format for each file, from its header** (`header()` and its readers): it says whether the decoder's
   alpha counts (formats without alpha drop it), which premultiplication applies, and which scale path.
6. **Qt's premultiplied 8-bit ARGB**: Qt's rounding of x / 255, `(x + (x >> 8) + 0x80) >> 8`, which is not always
   the nearest (239 × 247 / 255 = 231.5 gives 231); 16 bits: premultiplied in 16 bits, `(x + (x >> 16) + 0x8000) >>
   16`, then each channel x / 257 rounded to the nearest; TIFF alpha at 8 bits: ExtraSamples 1 as stored, 2
   premultiplied as libtiff does, (v × a + 127) / 255 (232 for the example), 0 or missing as straight alpha; at 16
   bits: 1 as stored (Qt's RGBA64_Premultiplied: each channel x / 257 rounded), 2, 0 or missing as straight alpha.
7. **Where Qt's readers take a file otherwise than image's** (each measured, each a few lines; some by changing a
   header field in a copy of the file that image decodes, `Header::edits`):
   - JPEG: the frame header found as libjpeg finds it: other bytes before a marker skipped (Qt warns "Corrupt JPEG
     data: N extraneous bytes before marker"), fill bytes and FF 00 pairs too, RST and TEM without a length;
     zune-jpeg then reads the same pixels;
   - BMP headers: Qt reads headers of 12, 40, 64, 108 and 124 bytes, and any other size as an OS/2 1.x header,
     whose height is then 0: refuse the others (52 and 56 measured). image doesn't know the OS/2 2.x header (64):
     its copy leaves the 24 OS/2 bytes out, says 40, and moves the pixels' offset;
   - BMP colours of 3 to 6 bits (16-bit pixels): Qt repeats the bits (5 bits v → v << 3 | v >> 2), image rounds
     v × 255 / 31; both one to one, so image's value is turned into Qt's;
   - a BMP alpha mask (V4 and V5 headers): Qt uses it only for 32-bit pictures (with bit fields or not) and 16-bit
     bit fields, and ignores it for 16-bit pictures without bit fields and 24-bit ones; a 32-bit picture without
     bit fields takes its colours from the usual bytes whatever the header's masks say. image takes no alpha
     without bit fields, so for that one it is told it has them, with the usual colour masks;
   - a GIF whose first frame has no transparent colour and leaves part of the screen: Qt's background colour
     there; a screen side of 0: Qt takes the first frame's corner (left + width, top + height), given to image in
     the copy;
   - a palette TIFF (image reads none): read as gray indices (the photometric field changed in a copy), then the
     colour map's 16-bit values cut to their high byte, as Qt does;
   - a TIFF whose ExtraSamples is 0 ("unspecified"), 8 or 16 bits: image drops that alpha, Qt keeps it; image is
     told 2.
8. **White**: each channel of the premultiplied pixel plus 255 − alpha.
9. **The scale** when width × height > 16,000,000: the sizes and Qt's sampling as above (`qt.rs`'s
   `smooth_scale`), the rows on the tracer's thread pool (rayon, as the plan has it).
10. **Memory**: this spike keeps a full premultiplied copy of the decoded picture; at the largest picture Qt reads
    (67 MP) that is 0.58 to 0.65 GB against Qt's 0.32 GB (worked out from the sizes, not measured). R20 converts each
    source row as the scale needs it, so the picture is held once.
11. **The same-picture mark**: CRC-32 (crc32fast) and Adler-32 (adler2) of the RGB bytes, rows top first, give
    1.7.17's marks (all 157 cases read by both). When the same website picture keeps its result (TR-308) is the
    tracer window's logic (W11), not this spike's.
12. **One box for every refusal**: titled "Trace", "Can't read this image file. Supported formats: PNG, JPG, WebP,
    BMP, GIF, TIFF." (today's words; no new text). A broken file's decoder words go to the log only.
13. **Hostile files never stop the reading**: every header field is read with bounds checks and overflow-safe sums;
    the check "cut pictures and pictures with header bytes changed …" (24,116 variants of the small pictures, in
    0.5 s on 8 threads) moves with the others. A decoder that stops at one of its own checks (a panic) gives a
    broken file, as an error does (R20, below).
14. **The checks move with it**: `tests\against_qt.rs` (each check's words kept), the pictures and the records
    (1.94 MB: under GitHub's 10 MB for the core pictures, the owner's O2) into `rust\tracer\tests\`, and the
    recorder into `rust\tools\` (it already works on a python-final copy through fixtures_common.py).

## For other units

- **The clipboard (R17)**: Qt reads a pasted picture through these same readers: a DIB through its BMP reader, a
  "PNG" through libpng (from Qt's source as remembered; not measured: the owner's clipboard was never touched).
  So a CF_DIB or CF_DIBV5 is read as a BMP with its 14-byte file header put in front, a "PNG" as a PNG, then these
  rules (a CF_DIBV5 has a V5 header: its alpha mask counts only for a 32-bit picture or 16-bit bit fields, rule 7).
- **The tracer window (W11)**: "Opening image…" from 1,000,000 pixels stays (I5 q15); at the times above even a
  16 MP picture loads in a twentieth of a second, so the words will rarely be seen.
- **The owner's list (X3)**: a fault of 1.7.17 that the new app fixes (the 16-bit PNG with a transparent colour);
  and the differences above (cut BMP and GIF refused; 2- and 4-bit TIFF and TIFF of gray with alpha not read; ICO,
  CUR, PBM, PGM, PPM, TGA, SVG, XPM, XBM, WBMP and ICNS refused).

## Asks

1. No image features beyond plan 1.3's six: ICO, CUR, PBM, PGM, PPM and TGA files get the box, as SVG, XPM, XBM,
   WBMP and ICNS do (for the owner's list). The first round asked for image's features `ico`, `pnm` and `tga`, on
   the belief that they read these kinds as 1.7.17 does; they don't (the list above). If the owner wants these
   kinds kept, R20 adds those features and Qt's rules for each from that list. (This spike keeps the three features
   only so that `compare` can show what image alone makes of them.)
2. Not now: the tiff crate (0.11.3, already in the build through image) as a direct dependency of tracer, only if
   the owner wants TIFFs of 2 or 4 bits a sample, of gray with alpha, of YCbCr without compression or of 16-bit
   floats read (the last two added by R20).
