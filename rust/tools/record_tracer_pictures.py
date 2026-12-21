"""The tracer's test pictures, and how 1.7.17's tracer reads each one: the fixtures of rust\\tracer's picture part
(tests\\pictures.rs), first made by spike S8 (spikes\\S8-pictures\\DECISION.md says what they showed).

    PY = "<main folder>\\.venv\\Scripts\\python.exe" -X utf8
    PY rust\\tools\\record_tracer_pictures.py            makes the pictures, then records Qt's readings (about 10 s)
    PY rust\\tools\\record_tracer_pictures.py --big DIR  the timing at 16 MP: large pictures made in DIR, and
                                                        Qt's times and results kept there (never committed)
    PY rust\\tools\\record_tracer_pictures.py --limits   Qt's size limit, kind by kind (a table, in seconds)

The pictures are made here, small and the same at every run (fixed seeds, nothing downloaded): every kind the
tracer's file dialog lists (PNG, JPG, WebP, BMP, GIF, TIFF) in its common forms and odd ones, the other kinds Qt
reads too, headers that claim huge sizes, and files that are no picture. PNG, GIF, TIFF, BigTIFF, BMP, ICO, CUR,
PGM, PPM, PAM and TGA files and the EXIF blocks are written byte by byte here; JPEG by Qt's writer and by small
encoders here; WebP, and the kinds only Qt writes here, by Qt's own writers.

The record is made in a copy of python-final (rust\\tools\\fixtures_common.py) in a process with no window (Qt's
offscreen platform), through 1.7.17's own steps: TraceWindow.open_file with a stand-in for the window (open_file uses
only its box and load_image), then trace_window.prepared as load_image calls it: rgb_of (transparent parts white,
the 16 MP scale), picture_mark and Tracer.load. The scale cases run prepared with a smaller
trace_core.MAX_PIXELS, as tests\\tracer\\test_trace_load.py does, so Qt's scale is recorded on small pictures.
rust\\tracer\\tests\\fixtures\\pictures\\ holds the pictures; ...\\qt\\records.json one record per case, and
...\\qt\\<case>.png the RGB picture the tracer got (PNG: lossless).
"""
import json
import os
import random
import struct
import sys
import time
import zlib

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
FIXTURES = os.path.join(ROOT, "rust", "tracer", "tests", "fixtures")
PICTURES = os.path.join(FIXTURES, "pictures")
QT_OUT = os.path.join(FIXTURES, "qt")
SEED = 20261219
BIG = 16e6  # (trace_core.MAX_PIXELS of python-final: a larger picture is scaled down to this many pixels)

sys.path.insert(0, HERE)


# ---------------------------------------------------------------- what the pictures show

def scene(w, h, seed=SEED):
    """An RGB picture (h, w, 3) that a graph could look like and that shows a turn or a mirror: red grows to the
    right, green downwards, a gray grid every 10 px, a red-orange curve 2 px thick, seeded noise at the bottom
    right."""
    rnd = random.Random(seed)
    y, x = np.mgrid[0:h, 0:w]
    img = np.zeros((h, w, 3), np.uint8)
    img[..., 0] = x * 255 // max(1, w - 1)
    img[..., 1] = y * 255 // max(1, h - 1)
    img[..., 2] = (x * 7 + y * 13) % 256
    img[(x % 10) == 0] = (200, 200, 200)
    img[(y % 10) == 0] = (200, 200, 200)
    cy = (h / 2 + h / 3 * np.sin(np.arange(w) / max(1, w) * 2 * np.pi * 1.5)).astype(int)
    for xx in range(w):
        for t in (0, 1):
            if 0 <= cy[xx] + t < h:
                img[cy[xx] + t, xx] = (230, 60, 40)
    bh, bw = max(1, h // 4), max(1, w // 4)
    img[h - bh:, w - bw:] = np.frombuffer(rnd.randbytes(bh * bw * 3), np.uint8).reshape(bh, bw, 3)
    return img


def alphas(h, w):
    """Every alpha value 0 to 255, each with many colours: (h, w) uint8."""
    y, x = np.mgrid[0:h, 0:w]
    return ((x + y * w) % 256).astype(np.uint8)


def noise16(h, w, ch, seed):
    """Seeded 16-bit samples (h, w, ch), with the alpha channel's extremes (0, 1, 65534, 65535) in its first row."""
    rnd = random.Random(seed)
    a = np.frombuffer(rnd.randbytes(h * w * ch * 2), "<u2").reshape(h, w, ch).astype(np.uint16)
    if ch in (2, 4):
        a[0, :4, ch - 1] = (0, 1, 65534, 65535)
    return a


def palette256(seed=SEED):
    rnd = random.Random(seed)
    return [(rnd.randrange(256), rnd.randrange(256), rnd.randrange(256)) for _ in range(256)]


def indices(h, w, n=256, seed=SEED):
    """Colour indices (h, w): bands and seeded noise."""
    rnd = random.Random(seed)
    y, x = np.mgrid[0:h, 0:w]
    idx = ((x // 3 + y // 5) % n).astype(np.uint8)
    idx[h // 2:, w // 2:] = (np.frombuffer(rnd.randbytes((h - h // 2) * (w - w // 2)), np.uint8).reshape(
        h - h // 2, w - w // 2).astype(np.int32) % n).astype(np.uint8)
    return idx


def gray_of(rgb):
    return (rgb.astype(np.uint16).sum(2) // 3).astype(np.uint8)


# ---------------------------------------------------------------- PNG, byte by byte

def _chunk(kind, body):
    return struct.pack(">I", len(body)) + kind + body + struct.pack(">I", zlib.crc32(kind + body))


def _filtered(rows, bpp):
    """The rows with PNG's five filters in turn (None, Sub, Up, Average, Paeth), so a reader's every filter is used."""
    out = bytearray()
    prev = bytes(len(rows[0])) if rows else b""
    for i, row in enumerate(rows):
        f = i % 5
        cur = bytearray(len(row))
        for j, v in enumerate(row):
            a = row[j - bpp] if j >= bpp else 0
            b = prev[j]
            c = prev[j - bpp] if j >= bpp else 0
            if f == 0:
                p = 0
            elif f == 1:
                p = a
            elif f == 2:
                p = b
            elif f == 3:
                p = (a + b) // 2
            else:
                pa, pb, pc = abs(b - c), abs(a - c), abs(a + b - 2 * c)
                p = a if pa <= pb and pa <= pc else (b if pb <= pc else c)
            cur[j] = (v - p) & 0xFF
        out.append(f)
        out += cur
        prev = row
    return bytes(out)


def _packed_rows(px, depth):
    rows = []
    for r in px:
        if depth == 16:
            rows.append(r.astype(">u2").tobytes())
        elif depth == 8:
            rows.append(r.astype(np.uint8).tobytes())
        else:
            rows.append(np.packbits(np.unpackbits(r[:, 0].astype(np.uint8)[:, None], axis=1)[:, 8 - depth:]).tobytes())
    return rows


ADAM7 = ((0, 0, 8, 8), (4, 0, 8, 8), (0, 4, 4, 8), (2, 0, 4, 4), (0, 2, 2, 4), (1, 0, 2, 2), (0, 1, 1, 2))


def png_bytes(px, depth, ctype, plte=None, trns=None, interlace=False, extra=()):
    """A PNG of px (h, w, channels): samples, or palette indices for colour type 3."""
    h, w, ch = px.shape
    ihdr = struct.pack(">IIBBBBB", w, h, depth, ctype, 0, 0, 1 if interlace else 0)
    bpp = max(1, ch * depth // 8)
    if interlace:
        raw = b"".join(_filtered(_packed_rows(px[y0::dy, x0::dx], depth), bpp)
                       for x0, y0, dx, dy in ADAM7 if px[y0::dy, x0::dx].size)
    else:
        raw = _filtered(_packed_rows(px, depth), bpp)
    chunks = [_chunk(b"IHDR", ihdr)] + [_chunk(k, b) for k, b in extra]
    if plte is not None:
        chunks.append(_chunk(b"PLTE", plte))
    if trns is not None:
        chunks.append(_chunk(b"tRNS", trns))
    chunks += [_chunk(b"IDAT", zlib.compress(raw, 9)), _chunk(b"IEND", b"")]
    return b"\x89PNG\r\n\x1a\n" + b"".join(chunks)


def png_header_only(w, h, depth=8, ctype=2):
    """A PNG whose header says this size, with almost no pixels (the file is cut off): test_pictures_hostile.py's."""
    ihdr = struct.pack(">IIBBBBB", w, h, depth, ctype, 0, 0, 0)
    return (b"\x89PNG\r\n\x1a\n" + _chunk(b"IHDR", ihdr) + _chunk(b"IDAT", zlib.compress(b"\x00" * 1000))
            + _chunk(b"IEND", b""))


def exif_block(orientation, big_endian=True):
    """EXIF's TIFF block with one entry: the Orientation tag (0x0112)."""
    e = ">" if big_endian else "<"
    head = (b"MM\x00\x2a" if big_endian else b"II\x2a\x00") + struct.pack(e + "I", 8)
    return head + struct.pack(e + "H", 1) + struct.pack(e + "HHI", 0x0112, 3, 1) + struct.pack(e + "HH", orientation,
                                                                                               0) + struct.pack(e + "I", 0)


def jpeg_with_exif(jpeg, orientation):
    """A JPEG with an APP1 Exif segment holding the orientation, right after its start mark."""
    body = b"Exif\x00\x00" + exif_block(orientation)
    return jpeg[:2] + b"\xFF\xE1" + struct.pack(">H", len(body) + 2) + body + jpeg[2:]


# ---------------------------------------------------------------- GIF, byte by byte

def _gif_lzw(idx, min_size=8):
    """GIF's LZW data of these colour indices: every code a literal, and a clear code before the code table could
    grow past 9 bits (plain, but a valid stream)."""
    clear, end, width = 1 << min_size, (1 << min_size) + 1, min_size + 1
    codes, n = [clear], 0
    for v in idx:
        if n == 250:
            codes.append(clear)
            n = 0
        codes.append(int(v))
        n += 1
    codes.append(end)
    out, acc, bits = bytearray(), 0, 0
    for c in codes:
        acc |= c << bits
        bits += width
        while bits >= 8:
            out.append(acc & 0xFF)
            acc >>= 8
            bits -= 8
    if bits:
        out.append(acc & 0xFF)
    blocks = bytearray([min_size])
    for i in range(0, len(out), 255):
        part = out[i:i + 255]
        blocks.append(len(part))
        blocks += part
    blocks.append(0)
    return bytes(blocks)


def gif_bytes(w, h, palette, frames, bg=0, loop=False, cut=None):
    """frames: [(x, y, idx (fh, fw), transparent index or None, disposal, interlaced)]."""
    out = bytearray(b"GIF89a") + struct.pack("<HHBBB", w, h, 0xF7, bg, 0)
    for r, g, b in palette:
        out += bytes((r, g, b))
    if loop:
        out += b"\x21\xFF\x0BNETSCAPE2.0\x03\x01\x00\x00\x00"
    for x, y, idx, trans, disposal, interlaced in frames:
        fh, fw = idx.shape
        out += struct.pack("<BBBBHBB", 0x21, 0xF9, 4, (disposal << 2) | (trans is not None), 10, trans or 0, 0)
        out += struct.pack("<BHHHHB", 0x2C, x, y, fw, fh, 0x40 if interlaced else 0)
        if interlaced:
            idx = idx[list(range(0, fh, 8)) + list(range(4, fh, 8)) + list(range(2, fh, 4)) + list(range(1, fh, 2))]
        out += _gif_lzw(idx.reshape(-1))
    out += b"\x3B"
    return bytes(out[:cut] if cut else out)


# ---------------------------------------------------------------- TIFF, byte by byte

def _tiff_lzw(data):
    """TIFF's LZW (9-bit codes, first bit first): every code a literal, a clear code every 250 codes."""
    codes, n = [256], 0
    for v in data:
        if n == 250:
            codes.append(256)
            n = 0
        codes.append(v)
        n += 1
    codes.append(257)
    out, acc, bits = bytearray(), 0, 0
    for c in codes:
        acc = ((acc << 9) | c) & 0xFFFFFF
        bits += 9
        while bits >= 8:
            bits -= 8
            out.append((acc >> bits) & 0xFF)
    if bits:
        out.append((acc << (8 - bits)) & 0xFF)
    return bytes(out)


def _packbits(row):
    out, i, n = bytearray(), 0, len(row)
    while i < n:
        j = i
        while j < n and j - i < 128 and row[j] == row[i]:
            j += 1
        if j - i >= 3:
            out += bytes(((257 - (j - i)) & 0xFF, row[i]))
            i = j
            continue
        j = i + 1
        while j < n and j - i < 128 and not (j + 2 < n and row[j] == row[j + 1] == row[j + 2]):
            j += 1
        out.append(j - i - 1)
        out += row[i:j]
        i = j
    return bytes(out)


def tiff_bytes(pages, big=False):
    """A TIFF, little-endian or big-endian; each page: {"w", "h", "bps": [bits per sample], "photometric",
    "compression", "strips": [bytes], "planar" (1 or 2), "extra": {tag: (type, [values])}}."""
    e = ">" if big else "<"
    buf, link = bytearray((b"MM\x00*" if big else b"II*\x00") + b"\x00\x00\x00\x00"), 4
    for p in pages:
        offs, lens = [], []
        for s in p["strips"]:
            if len(buf) % 2:
                buf.append(0)
            offs.append(len(buf))
            lens.append(len(s))
            buf += s
        tags = {256: (4, [p["w"]]), 257: (4, [p["h"]]), 258: (3, p["bps"]), 259: (3, [p["compression"]]),
                262: (3, [p["photometric"]]), 273: (4, offs), 277: (3, [len(p["bps"])]), 278: (4, [p["h"]]),
                279: (4, lens), 282: (5, [(72, 1)]), 283: (5, [(72, 1)]), 284: (3, [p.get("planar", 1)]),
                296: (3, [2])}
        tags.update(p.get("extra", {}))
        entries = []
        for tag in sorted(tags):
            typ, vals = tags[tag]
            raw = b"".join(struct.pack(e + "II", *v) if typ == 5 else struct.pack(e + ("H" if typ == 3 else "I"), v)
                           for v in vals)
            if len(raw) <= 4:
                field = raw.ljust(4, b"\x00")
            else:
                if len(buf) % 2:
                    buf.append(0)
                field = struct.pack(e + "I", len(buf))
                buf += raw
            entries.append(struct.pack(e + "HHI", tag, typ, len(vals)) + field)
        if len(buf) % 2:
            buf.append(0)
        struct.pack_into(e + "I", buf, link, len(buf))
        buf += struct.pack(e + "H", len(entries)) + b"".join(entries)
        link = len(buf)
        buf += b"\x00\x00\x00\x00"
    return bytes(buf)


def tiff_page(px, photometric, compression=1, bps=8, extra=None, planar=1, predictor=False, big=False):
    """One TIFF page of px (h, w, ch) or (h, w), one strip (one per plane when planar is 2)."""
    a = px if px.ndim == 3 else px[..., None]
    h, w, ch = a.shape
    if predictor:  # (horizontal differencing, TIFF's predictor 2)
        a = a.copy()
        a[:, 1:] = (a[:, 1:].astype(np.int32) - a[:, :-1].astype(np.int32)) % (1 << bps)
    if bps in (1, 4):
        rows = [np.packbits(np.unpackbits(r[:, 0].astype(np.uint8)[:, None], axis=1)[:, 8 - bps:]).tobytes()
                for r in a]
        planes = [b"".join(rows)]
    elif planar == 2:
        planes = [a[..., c].astype((">u2" if big else "<u2") if bps == 16 else np.uint8).tobytes() for c in range(ch)]
    else:
        planes = [a.astype((">u2" if big else "<u2") if bps == 16 else np.uint8).tobytes()]
    row_len = (w * ch * bps + 7) // 8 if planar == 1 else (w * bps + 7) // 8
    if compression == 5:
        strips = [_tiff_lzw(s) for s in planes]
    elif compression == 8:
        strips = [zlib.compress(s, 9) for s in planes]
    elif compression == 32773:
        strips = [b"".join(_packbits(s[i:i + row_len]) for i in range(0, len(s), row_len)) for s in planes]
    else:
        strips = planes
    tags = dict(extra or {})
    if predictor:
        tags[317] = (3, [2])
    return {"w": w, "h": h, "bps": [bps] * ch, "photometric": photometric, "compression": compression,
            "strips": strips, "planar": planar, "extra": tags}


# ---------------------------------------------------------------- BMP and TGA, byte by byte

def _bmp_rows(px, bpp, junk=None):
    """The rows of a BMP (top row first), each padded to 4 bytes."""
    h, w = px.shape[:2]
    rows = []
    for y in range(h):
        if bpp == 24:
            r = px[y, :, ::-1].astype(np.uint8).tobytes()
        elif bpp == 32:
            bgra = np.concatenate([px[y, :, 2::-1], (px[y, :, 3:4] if px.shape[2] == 4 else junk[y][:, None])], 1)
            r = bgra.astype(np.uint8).tobytes()
        elif bpp == 16:
            r = px[y].astype("<u2").tobytes()
        elif bpp == 8:
            r = px[y].astype(np.uint8).tobytes()
        elif bpp == 4:
            v = px[y].astype(np.uint8)
            v = np.append(v, 0) if len(v) % 2 else v
            r = ((v[0::2] << 4) | v[1::2]).astype(np.uint8).tobytes()
        else:
            r = np.packbits(px[y].astype(bool)).tobytes()
        rows.append(r + b"\x00" * (-len(r) % 4))
    return rows


def _rle8(rows):
    """BMP's RLE8 of index rows (bottom row first): runs, and absolute runs of 3 or more different indices."""
    out = bytearray()
    for row in rows:
        i, n = 0, len(row)
        while i < n:
            j = i
            while j < n and j - i < 255 and row[j] == row[i]:
                j += 1
            if j - i >= 2:
                out += bytes((j - i, row[i]))
                i = j
                continue
            j = i
            while j < n and j - i < 255 and not (j + 1 < n and row[j] == row[j + 1]):
                j += 1
            if j - i >= 3:
                out += bytes((0, j - i)) + bytes(row[i:j]) + (b"\x00" if (j - i) % 2 else b"")
                i = j
            else:
                out += bytes((1, row[i]))
                i += 1
        out += b"\x00\x00"
    return bytes(out + b"\x00\x01")


def _rle4(rows):
    """BMP's RLE4 of index rows (bottom row first): runs of one colour only."""
    out = bytearray()
    for row in rows:
        i, n = 0, len(row)
        while i < n:
            j = i
            while j < n and j - i < 255 and row[j] == row[i]:
                j += 1
            out += bytes((j - i, (row[i] << 4) | row[i]))
            i = j
        out += b"\x00\x00"
    return bytes(out + b"\x00\x01")


def bmp_bytes(w, h, bpp, data, header=40, compression=0, masks=None, palette=None, topdown=False):
    """A BMP: data is the pixel data as it goes in the file; palette is [(r, g, b)]."""
    pal = b""
    if palette:
        pal = b"".join(bytes((b, g, r)) + (b"" if header == 12 else b"\x00") for r, g, b in palette)
    if header == 12:
        dib = struct.pack("<IHHHH", 12, w, h, 1, bpp)
    else:
        dib = struct.pack("<IiiHHIIiiII", header, w, -h if topdown else h, 1, bpp, compression, len(data), 2835,
                          2835, len(palette or ()), 0)
        if header in (108, 124):  # (V4: masks, colour space, end points, gamma; V5 adds intent and profile)
            dib += struct.pack("<IIII", *(masks or (0, 0, 0, 0))) + struct.pack("<I", 0x73524742) + bytes(48)
            if header == 124:
                dib += struct.pack("<IIII", 4, 0, 0, 0)
        elif header == 64:  # (OS/2 2.x: 24 bytes of its own fields after the 40)
            dib += bytes(24)
        elif masks:
            dib += b"".join(struct.pack("<I", m) for m in masks)
    offset = 14 + len(dib) + len(pal)
    return b"BM" + struct.pack("<IHHI", offset + len(data), 0, 0, offset) + dib + pal + data


def v555_of(rgb):
    """16-bit pixels, 5 bits a colour (x RRRRR GGGGG BBBBB)."""
    c = rgb.astype(np.uint16)
    return ((c[..., 0] >> 3) << 10) | ((c[..., 1] >> 3) << 5) | (c[..., 2] >> 3)


def tga_bytes(rgb):
    h, w = rgb.shape[:2]
    head = struct.pack("<BBBHHBHHHHBB", 0, 0, 2, 0, 0, 0, 0, 0, w, h, 24, 0)
    # (the TGA 2.0 footer: Qt's reader refuses a TGA without it)
    return head + rgb[::-1, :, ::-1].astype(np.uint8).tobytes() + bytes(8) + b"TRUEVISION-XFILE.\x00"


# ---------------------------------------------------------------- ICO and CUR, byte by byte

def ico_bytes(entries, kind=1):
    """An ICO (kind 1) or a CUR (kind 2) holding entries in this order: [(width, height, bits, data)], data a PNG
    file or an entry in BMP form (ico_bmp)."""
    out = struct.pack("<HHH", 0, kind, len(entries))
    at = 6 + 16 * len(entries)
    blobs = b""
    for w, h, bits, data in entries:
        planes, count = (1, bits) if kind == 1 else (w // 2, h // 2)  # (a CUR's hotspot in their place)
        out += struct.pack("<BBBBHHII", w % 256, h % 256, 0, 0, planes, count, len(data), at + len(blobs))
        blobs += data
    return out + blobs


def ico_bmp(px, bits, mask):
    """An ICO entry in BMP form, 16 or 32 bits: its header (the height doubled, for the AND mask), the pixels (px as
    _bmp_rows takes them) and the AND mask (h, w) of 0 and 1, 1 transparent; rows bottom first."""
    h, w = px.shape[:2]
    xor = b"".join(_bmp_rows(px, bits)[::-1])
    and_rows = [np.packbits(m.astype(bool)).tobytes() for m in mask]
    andm = b"".join(r + b"\x00" * (-len(r) % 4) for r in and_rows[::-1])
    return struct.pack("<IiiHHIIiiII", 40, w, 2 * h, 1, bits, 0, len(xor) + len(andm), 0, 0, 0, 0) + xor + andm


# ---------------------------------------------------------------- PGM and PPM, byte by byte

def pnm_bytes(magic, w, h, maxval, samples):
    """A binary PGM (magic 5) or PPM (6) of samples (h, w) or (h, w, 3), a byte each (a maxval under 256)."""
    return f"P{magic}\n{w} {h}\n{maxval}\n".encode() + samples.astype(np.uint8).tobytes()


# ---------------------------------------------------------------- WebP containers

def riff_chunks(data):
    """[(fourcc, body)] of a WebP file."""
    out, i = [], 12
    while i + 8 <= len(data):
        kind, size = data[i:i + 4], struct.unpack("<I", data[i + 4:i + 8])[0]
        out.append((kind, data[i + 8:i + 8 + size]))
        i += 8 + size + (size & 1)
    return out


def riff(chunks):
    body = b"WEBP" + b"".join(k + struct.pack("<I", len(b)) + b + (b"\x00" if len(b) % 2 else b"") for k, b in chunks)
    return b"RIFF" + struct.pack("<I", len(body)) + body


def _u24(v):
    return struct.pack("<I", v)[:3]


def vp8x(flags, w, h):
    return (b"VP8X", bytes((flags, 0, 0, 0)) + _u24(w - 1) + _u24(h - 1))


# ---------------------------------------------------------------- JPEG, byte by byte (the samplings Qt's writer can't make)

def _zigzag():
    """The natural (row-major) index of each coefficient in JPEG's zigzag order."""
    order = []
    for s in range(15):
        cells = [(r, s - r) for r in range(8) if 0 <= s - r < 8]
        order += [r * 8 + c for r, c in (cells[::-1] if s % 2 == 0 else cells)]
    return order


ZIGZAG = _zigzag()


class _Bits:
    """Huffman-coded data: bits first bit first, 0xFF followed by 0x00, padded with 1 bits at a flush."""

    def __init__(self):
        self.out, self.acc, self.n = bytearray(), 0, 0

    def put(self, code, length):
        for i in range(length - 1, -1, -1):
            self.acc = (self.acc << 1) | ((code >> i) & 1)
            self.n += 1
            if self.n == 8:
                self.out.append(self.acc)
                if self.acc == 0xFF:
                    self.out.append(0)
                self.acc, self.n = 0, 0

    def flush(self):
        while self.n:
            self.put(1, 1)


def jpeg_bytes(rgb, sampling, restart=0):
    """A baseline JPEG of rgb (h, w, 3) with this luma sampling (h, v; the chroma 1 x 1), all codes of a Huffman table
    the same length, and a restart marker every `restart` blocks of a full MCU (0: none)."""
    h, w = rgb.shape[:2]
    hs, vs = sampling
    mw, mh = 8 * hs, 8 * vs
    pw, ph = -(-w // mw) * mw, -(-h // mh) * mh
    img = np.pad(rgb.astype(np.float64), ((0, ph - h), (0, pw - w), (0, 0)), mode="edge")
    r, g, b = img[..., 0], img[..., 1], img[..., 2]
    ycc = [0.299 * r + 0.587 * g + 0.114 * b, -0.168736 * r - 0.331264 * g + 0.5 * b + 128,
           0.5 * r - 0.418688 * g - 0.081312 * b + 128]
    planes = [np.clip(np.round(ycc[0]), 0, 255)] + [
        np.clip(np.round(c.reshape(ph // vs, vs, pw // hs, hs).mean(axis=(1, 3))), 0, 255) for c in ycc[1:]]
    comps = [(hs, vs, 0), (1, 1, 1), (1, 1, 1)]
    qt = [[2 + k * 3 // 8 for k in range(64)], [3 + k // 2 for k in range(64)]]  # (zigzag order, as DQT has them)
    qnat = []
    for q in qt:
        n = np.zeros(64)
        n[ZIGZAG] = q
        qnat.append(n.reshape(8, 8))
    dct = np.array([[(np.sqrt(0.125) if u == 0 else 0.5) * np.cos((2 * x + 1) * u * np.pi / 16) for x in range(8)]
                    for u in range(8)])
    ac_syms = [0x00, 0xF0] + [(run << 4) | size for run in range(16) for size in range(1, 11)]
    ac_code = {s: i for i, s in enumerate(ac_syms)}
    bits, pred, count = _Bits(), [0, 0, 0], 0
    for my in range(ph // mh):
        for mx in range(pw // mw):
            if restart and count and count % restart == 0:
                bits.flush()
                bits.out += bytes((0xFF, 0xD0 + (count // restart - 1) % 8))
                pred = [0, 0, 0]
            count += 1
            for ci, (ch, cv, t) in enumerate(comps):
                for by in range(cv):
                    for bx in range(ch):
                        y0, x0 = (my * cv + by) * 8, (mx * ch + bx) * 8
                        block = planes[ci][y0:y0 + 8, x0:x0 + 8] - 128
                        coef = np.round(dct @ block @ dct.T / qnat[t]).astype(int).reshape(64)[ZIGZAG]
                        diff = int(coef[0]) - pred[ci]
                        pred[ci] = int(coef[0])
                        size = abs(diff).bit_length()
                        bits.put(size, 4)
                        if size:
                            bits.put(diff if diff > 0 else diff + (1 << size) - 1, size)
                        run = 0
                        for k in range(1, 64):
                            v = int(coef[k])
                            if v == 0:
                                run += 1
                                continue
                            while run > 15:
                                bits.put(ac_code[0xF0], 8)
                                run -= 16
                            size = abs(v).bit_length()
                            bits.put(ac_code[(run << 4) | size], 8)
                            bits.put(v if v > 0 else v + (1 << size) - 1, size)
                            run = 0
                        if run:
                            bits.put(ac_code[0x00], 8)
    bits.flush()

    def seg(marker, body):
        return bytes((0xFF, marker)) + struct.pack(">H", len(body) + 2) + body
    out = b"\xFF\xD8" + seg(0xE0, b"JFIF\x00\x01\x01\x00\x00\x01\x00\x01\x00\x00")
    out += seg(0xDB, b"".join(bytes((t,)) + bytes(q) for t, q in enumerate(qt)))
    out += seg(0xC0, struct.pack(">BHHB", 8, h, w, 3) + b"".join(bytes((i + 1, (ch << 4) | cv, t))
                                                               for i, (ch, cv, t) in enumerate(comps)))
    dht = b""
    for cls, tid, length, syms in ((0, 0, 4, range(12)), (1, 0, 8, ac_syms), (0, 1, 4, range(12)), (1, 1, 8, ac_syms)):
        counts = [0] * 16
        counts[length - 1] = len(syms)
        dht += bytes(((cls << 4) | tid,)) + bytes(counts) + bytes(syms)
    out += seg(0xC4, dht)
    if restart:
        out += seg(0xDD, struct.pack(">H", restart))
    out += seg(0xDA, bytes((3,)) + b"".join(bytes((i + 1, (t << 4) | t)) for i, (_h, _v, t) in enumerate(comps))
               + bytes((0, 63, 0)))
    return out + bytes(bits.out) + b"\xFF\xD9"


def jpeg_flat(w, h):
    """A gray baseline JPEG of w x h, every block mid gray (DC 0, no AC): one Huffman code of 1 bit for each table,
    so even a very wide picture is a small file."""
    def seg(marker, body):
        return bytes((0xFF, marker)) + struct.pack(">H", len(body) + 2) + body
    blocks = -(-w // 8) * -(-h // 8)
    bits = "00" * blocks
    bits += "1" * (-len(bits) % 8)
    data = bytes(int(bits[i:i + 8], 2) for i in range(0, len(bits), 8))
    table = bytes((1,) + (0,) * 15)
    return (b"\xFF\xD8" + seg(0xDB, b"\x00" + bytes([1] * 64))
            + seg(0xC0, struct.pack(">BHHB", 8, h, w, 1) + bytes((1, 0x11, 0)))
            + seg(0xC4, b"\x00" + table + b"\x00" + b"\x10" + table + b"\x00")
            + seg(0xDA, bytes((1, 1, 0x00, 0, 63, 0))) + data + b"\xFF\xD9")


def bigtiff_bytes(page):
    """A BigTIFF (little-endian) of one page as tiff_page makes it, its strips first."""
    buf = bytearray(b"II" + struct.pack("<HHHQ", 43, 8, 0, 0))
    offs, lens = [], []
    for s in page["strips"]:
        offs.append(len(buf))
        lens.append(len(s))
        buf += s
    tags = {256: (4, [page["w"]]), 257: (4, [page["h"]]), 258: (3, page["bps"]), 259: (3, [page["compression"]]),
            262: (3, [page["photometric"]]), 273: (16, offs), 277: (3, [len(page["bps"])]), 278: (4, [page["h"]]),
            279: (16, lens), 284: (3, [page.get("planar", 1)])}
    tags.update(page.get("extra", {}))
    sizes = {3: "H", 4: "I", 16: "Q"}
    entries = b""
    for tag in sorted(tags):
        typ, vals = tags[tag]
        raw = b"".join(struct.pack("<" + sizes[typ], v) for v in vals)
        if len(raw) <= 8:
            field = raw.ljust(8, b"\x00")
        else:
            field = struct.pack("<Q", len(buf))
            buf += raw
        entries += struct.pack("<HHQ", tag, typ, len(vals)) + field
    struct.pack_into("<Q", buf, 8, len(buf))
    return bytes(buf + struct.pack("<Q", len(tags)) + entries + struct.pack("<Q", 0))


# ---------------------------------------------------------------- Qt's writers

def qimage(a):
    """A QImage copy of an array: (h, w, 3) RGB, (h, w, 4) RGBA or (h, w) gray, 8 bits."""
    from PySide6.QtGui import QImage
    h, w = a.shape[:2]
    fmt = {3: QImage.Format_RGB888, 4: QImage.Format_RGBA8888}.get(a.shape[2] if a.ndim == 3 else 1,
                                                                     QImage.Format_Grayscale8)
    data = np.ascontiguousarray(a, np.uint8).tobytes()
    return QImage(data, w, h, len(data) // h, fmt).copy()


def qt_bytes(img, fmt, quality=None, progressive=False, optimized=False):
    """The file Qt's writer makes of a QImage, as bytes."""
    from PySide6.QtCore import QBuffer, QByteArray, QIODevice
    from PySide6.QtGui import QImageWriter
    ba = QByteArray()
    buf = QBuffer(ba)
    buf.open(QIODevice.WriteOnly)
    w = QImageWriter(buf, fmt.encode())
    if quality is not None:
        w.setQuality(quality)
    if progressive:
        w.setProgressiveScanWrite(True)
    if optimized:
        w.setOptimizedWrite(True)
    if not w.write(img):
        raise SystemExit(f"Qt's {fmt} writer: {w.errorString()}")
    buf.close()
    return bytes(ba.data())


# ---------------------------------------------------------------- the cases

def make_pictures():
    """{file name: bytes} of every test picture."""
    from PySide6.QtGui import QImage
    out = {}
    rgb = scene(80, 60)
    sq = scene(64, 64, SEED + 1)
    al = alphas(64, 64)
    rgba = np.dstack([sq, al])

    # PNG
    out["png-rgb8.png"] = png_bytes(rgb, 8, 2)
    out["png-rgba8.png"] = png_bytes(rgba, 8, 6)
    out["png-rgb16.png"] = png_bytes(noise16(30, 40, 3, SEED + 2), 16, 2)
    out["png-rgba16.png"] = png_bytes(noise16(40, 40, 4, SEED + 3), 16, 6)
    g = gray_of(rgb)
    out["png-gray8.png"] = png_bytes(g[..., None], 8, 0)
    out["png-gray16.png"] = png_bytes(noise16(30, 40, 1, SEED + 4), 16, 0)
    out["png-graya8.png"] = png_bytes(np.dstack([gray_of(sq), al]), 8, 4)
    out["png-graya16.png"] = png_bytes(noise16(32, 32, 2, SEED + 5), 16, 4)
    for depth in (1, 2, 4):
        out[f"png-gray{depth}.png"] = png_bytes((g >> (8 - depth))[..., None], depth, 0)
    pal = palette256()
    idx = indices(60, 80)
    trns = bytes(range(0, 256, 2)) + bytes(range(255, 127, -1))  # (an alpha for each index)
    out["png-pal8-trns.png"] = png_bytes(idx[..., None], 8, 3, plte=b"".join(bytes(c) for c in pal), trns=trns)
    out["png-pal8.png"] = png_bytes(idx[..., None], 8, 3, plte=b"".join(bytes(c) for c in pal))
    out["png-pal4.png"] = png_bytes((idx % 16)[..., None], 4, 3, plte=b"".join(bytes(c) for c in pal[:16]))
    out["png-pal1.png"] = png_bytes((idx % 2)[..., None], 1, 3, plte=bytes((20, 30, 40, 250, 240, 230)))
    key = tuple(int(v) for v in rgb[5, 5])
    out["png-rgb-trns.png"] = png_bytes(rgb, 8, 2, trns=struct.pack(">HHH", *key))
    out["png-gray-trns.png"] = png_bytes(g[..., None], 8, 0, trns=struct.pack(">H", int(g[5, 5])))
    out["png-gray16-trns.png"] = png_bytes(noise16(30, 40, 1, SEED + 25), 16, 0, trns=struct.pack(">H", 4660))
    out["png-rgb16-trns.png"] = png_bytes(noise16(30, 40, 3, SEED + 26), 16, 2, trns=struct.pack(">HHH", 1, 2, 3))
    out["png-gama.png"] = png_bytes(rgb, 8, 2, extra=[(b"gAMA", struct.pack(">I", 100000))])
    from PySide6.QtGui import QColorSpace
    icc = qimage(rgb)
    icc.setColorSpace(QColorSpace(QColorSpace.NamedColorSpace.ProPhotoRgb))  # (far from sRGB: a conversion would show)
    out["png-icc.png"] = qt_bytes(icc, "png")
    out["jpg-icc.jpg"] = qt_bytes(icc, "jpeg", quality=95)
    out["png-interlaced.png"] = png_bytes(rgb, 8, 2, interlace=True)
    out["png-interlaced-rgba.png"] = png_bytes(rgba, 8, 6, interlace=True)
    out["png-exif6.png"] = png_bytes(rgb, 8, 2, extra=[(b"eXIf", exif_block(6))])

    # JPEG (Qt's writer; the EXIF blocks put in here)
    odd = scene(83, 61, SEED + 6)  # (sizes that end in part of a block)
    q90 = qt_bytes(qimage(odd), "jpeg", quality=90)
    out["jpg-q90.jpg"] = q90
    out["jpg-q50.jpg"] = qt_bytes(qimage(odd), "jpeg", quality=50)
    out["jpg-q100.jpg"] = qt_bytes(qimage(odd), "jpeg", quality=100)
    out["jpg-gray.jpg"] = qt_bytes(qimage(gray_of(odd)), "jpeg", quality=90)
    out["jpg-progressive.jpg"] = qt_bytes(qimage(odd), "jpeg", quality=85, progressive=True)
    out["jpg-optimized.jpg"] = qt_bytes(qimage(odd), "jpeg", quality=85, optimized=True)
    cmyk = qimage(odd).convertToFormat(QImage.Format_CMYK8888)
    out["jpg-cmyk.jpg"] = qt_bytes(cmyk, "jpeg", quality=90)
    for o in (2, 3, 6, 8):
        out[f"jpg-exif{o}.jpg"] = jpeg_with_exif(q90, o)
    out["jpg-cut.jpg"] = q90[:len(q90) * 6 // 10]
    for name, sampling in (("444", (1, 1)), ("422", (2, 1)), ("440", (1, 2)), ("411", (4, 1))):
        out[f"jpg-own-{name}.jpg"] = jpeg_bytes(odd, sampling)
    out["jpg-own-420-restart.jpg"] = jpeg_bytes(odd, (2, 2), restart=3)
    out["jpg-named.jfif"] = q90
    out["jpg-named.png"] = q90
    out["png-named.jpg"] = out["png-rgb8.png"]
    out["png-named.txt"] = out["png-rgb8.png"]
    out["png-no-suffix"] = out["png-rgb8.png"]

    # GIF
    fr = indices(48, 64, seed=SEED + 7)
    out["gif-static.gif"] = gif_bytes(64, 48, pal, [(0, 0, fr, None, 0, False)])
    out["gif-trns.gif"] = gif_bytes(64, 48, pal, [(0, 0, fr, 7, 0, False)])
    out["gif-interlaced.gif"] = gif_bytes(64, 48, pal, [(0, 0, fr, None, 0, True)])
    small = indices(30, 40, seed=SEED + 8)
    second = indices(48, 64, seed=SEED + 9)
    out["gif-anim.gif"] = gif_bytes(64, 48, pal, [(10, 8, small, 7, 1, False), (0, 0, second, None, 1, False),
                                                  (5, 5, small, None, 2, False)], bg=3, loop=True)
    out["gif-anim-opaque.gif"] = gif_bytes(64, 48, pal, [(10, 8, small, None, 1, False), (0, 0, second, None, 1, False)],
                                           bg=3, loop=True)
    out["gif-anim-full.gif"] = gif_bytes(64, 48, pal, [(0, 0, second, None, 1, False), (0, 0, fr, 7, 1, False)],
                                         loop=True)
    out["gif-cut.gif"] = gif_bytes(64, 48, pal, [(0, 0, fr, None, 0, False)], cut=900)

    # WebP (Qt's writer; the containers with EXIF and animation put together here)
    wsrc = scene(64, 48, SEED + 10)
    out["webp-lossless.webp"] = qt_bytes(qimage(wsrc), "webp", quality=100)
    out["webp-lossy.webp"] = qt_bytes(qimage(wsrc), "webp", quality=75)
    wrgba = np.dstack([wsrc, alphas(48, 64)])
    out["webp-lossless-alpha.webp"] = qt_bytes(qimage(wrgba), "webp", quality=100)
    out["webp-lossy-alpha.webp"] = qt_bytes(qimage(wrgba), "webp", quality=75)
    vp8l = dict(riff_chunks(out["webp-lossless.webp"]))[b"VP8L"]
    out["webp-exif6.webp"] = riff([vp8x(0x08, 64, 48), (b"VP8L", vp8l), (b"EXIF", exif_block(6))])
    f1 = dict(riff_chunks(qt_bytes(qimage(np.dstack([scene(40, 30, SEED + 11), alphas(30, 40)])), "webp",
                                   quality=100)))[b"VP8L"]
    f2 = dict(riff_chunks(qt_bytes(qimage(scene(64, 48, SEED + 12)), "webp", quality=100)))[b"VP8L"]

    def anmf(x, y, w, h, frame):
        return (b"ANMF", _u24(x // 2) + _u24(y // 2) + _u24(w - 1) + _u24(h - 1) + _u24(100) + b"\x00"
                + b"VP8L" + struct.pack("<I", len(frame)) + frame + (b"\x00" if len(frame) % 2 else b""))
    out["webp-anim.webp"] = riff([vp8x(0x12, 64, 48), (b"ANIM", bytes((255, 0, 255, 255)) + b"\x00\x00"),
                                  anmf(10, 8, 40, 30, f1), anmf(0, 0, 64, 48, f2)])
    out["webp-cut.webp"] = out["webp-lossy.webp"][:len(out["webp-lossy.webp"]) // 2]

    # TIFF
    t = scene(48, 36, SEED + 13)
    out["tif-rgb.tif"] = tiff_bytes([tiff_page(t, 2)])
    out["tif-rgb-lzw.tif"] = tiff_bytes([tiff_page(t, 2, compression=5)])
    out["tif-rgb-lzw-predictor.tif"] = tiff_bytes([tiff_page(t, 2, compression=5, predictor=True)])
    out["tif-rgb-deflate.tif"] = tiff_bytes([tiff_page(t, 2, compression=8)])
    out["tif-rgb-packbits.tif"] = tiff_bytes([tiff_page(t, 2, compression=32773)])
    ta = alphas(36, 48)
    out["tif-rgba-unassoc.tif"] = tiff_bytes([tiff_page(np.dstack([t, ta]), 2, extra={338: (3, [2])})])
    pm = ((t.astype(np.uint32) * ta[..., None] + 127) // 255).astype(np.uint8)
    out["tif-rgba-assoc.tif"] = tiff_bytes([tiff_page(np.dstack([pm, ta]), 2, extra={338: (3, [1])})])
    out["tif-rgba-unspecified.tif"] = tiff_bytes([tiff_page(np.dstack([pm, ta]), 2, extra={338: (3, [0])})])
    out["tif-rgba-noextra.tif"] = tiff_bytes([tiff_page(np.dstack([t, ta]), 2)])
    out["tif-be-rgb.tif"] = tiff_bytes([tiff_page(t, 2, compression=8)], big=True)
    out["tif-be-rgb16.tif"] = tiff_bytes([tiff_page(noise16(20, 24, 3, SEED + 28), 2, bps=16, big=True)], big=True)
    out["tif-be-rgba-unspecified.tif"] = tiff_bytes([tiff_page(np.dstack([pm, ta]), 2, extra={338: (3, [0])})],
                                                    big=True)
    out["tif-rgb16.tif"] = tiff_bytes([tiff_page(noise16(20, 24, 3, SEED + 14), 2, bps=16)])
    out["tif-gray8.tif"] = tiff_bytes([tiff_page(gray_of(t), 1)])
    out["tif-gray-white0.tif"] = tiff_bytes([tiff_page(gray_of(t), 0)])
    out["tif-gray16.tif"] = tiff_bytes([tiff_page(noise16(20, 24, 1, SEED + 15)[..., 0], 1, bps=16)])
    tidx = indices(36, 48, seed=SEED + 16)
    rnd = random.Random(SEED + 27)
    cmap = [rnd.randrange(65536) for _ in range(3 * 256)]  # (16-bit colours: how they become 8 bits shows)
    out["tif-pal8.tif"] = tiff_bytes([tiff_page(tidx, 3, extra={320: (3, cmap)})])
    cmap16 = [rnd.randrange(65536) for _ in range(3 * 16)]
    out["tif-pal4.tif"] = tiff_bytes([tiff_page(tidx % 16, 3, bps=4, extra={320: (3, cmap16)})])
    out["tif-bilevel.tif"] = tiff_bytes([tiff_page((gray_of(t) > 128).astype(np.uint8), 1, bps=1)])
    out["tif-multipage.tif"] = tiff_bytes([tiff_page(t, 2), tiff_page(scene(30, 20, SEED + 17), 2)])
    out["tif-orient6.tif"] = tiff_bytes([tiff_page(t, 2, extra={274: (3, [6])})])
    out["tif-planar.tif"] = tiff_bytes([tiff_page(t, 2, planar=2)])
    cm = np.dstack([255 - t, np.zeros(t.shape[:2], np.uint8)])
    out["tif-cmyk.tif"] = tiff_bytes([tiff_page(cm, 5)])
    tif = out["tif-rgb.tif"]
    out["tif-cut.tif"] = tif[:len(tif) // 3]

    # BMP
    b = scene(45, 33, SEED + 18)  # (45: rows that need padding)
    rows = _bmp_rows(b, 24)
    out["bmp-24.bmp"] = bmp_bytes(45, 33, 24, b"".join(rows[::-1]))
    out["bmp-24-topdown.bmp"] = bmp_bytes(45, 33, 24, b"".join(rows), topdown=True)
    junk = [np.frombuffer(random.Random(SEED + 19 + y).randbytes(45), np.uint8) for y in range(33)]
    out["bmp-32-junk.bmp"] = bmp_bytes(45, 33, 32, b"".join(_bmp_rows(b, 32, junk)[::-1]))
    zero = [np.zeros(45, np.uint8)] * 33
    out["bmp-32.bmp"] = bmp_bytes(45, 33, 32, b"".join(_bmp_rows(b, 32, zero)[::-1]))
    ba = np.dstack([b, alphas(33, 45)])
    out["bmp-32-v5-alpha.bmp"] = bmp_bytes(45, 33, 32, b"".join(_bmp_rows(ba, 32)[::-1]), header=124, compression=3,
                                           masks=(0xFF0000, 0xFF00, 0xFF, 0xFF000000))
    out["bmp-32-v5-rgb.bmp"] = bmp_bytes(45, 33, 32, b"".join(_bmp_rows(ba, 32)[::-1]), header=124, compression=0,
                                         masks=(0xFF0000, 0xFF00, 0xFF, 0xFF000000))
    a1 = (alphas(33, 45) > 127).astype(np.uint16) << 15
    out["bmp-16-1555.bmp"] = bmp_bytes(45, 33, 16, b"".join(_bmp_rows(v555_of(b) | a1, 16)[::-1]), header=124,
                                       compression=3, masks=(0x7C00, 0x03E0, 0x001F, 0x8000))
    out["bmp-32-bitfields.bmp"] = bmp_bytes(45, 33, 32, b"".join(_bmp_rows(b, 32, zero)[::-1]), compression=3,
                                            masks=(0xFF0000, 0xFF00, 0xFF))
    b16 = b.astype(np.uint16)
    v555 = v555_of(b)
    v565 = ((b16[..., 0] >> 3) << 11) | ((b16[..., 1] >> 2) << 5) | (b16[..., 2] >> 3)
    out["bmp-16-555.bmp"] = bmp_bytes(45, 33, 16, b"".join(_bmp_rows(v555, 16)[::-1]))
    out["bmp-16-565.bmp"] = bmp_bytes(45, 33, 16, b"".join(_bmp_rows(v565, 16)[::-1]), compression=3,
                                      masks=(0xF800, 0x07E0, 0x001F))
    bidx = indices(33, 45, seed=SEED + 20)
    out["bmp-8.bmp"] = bmp_bytes(45, 33, 8, b"".join(_bmp_rows(bidx, 8)[::-1]), palette=pal)
    out["bmp-4.bmp"] = bmp_bytes(45, 33, 4, b"".join(_bmp_rows(bidx % 16, 4)[::-1]), palette=pal[:16])
    out["bmp-1.bmp"] = bmp_bytes(45, 33, 1, b"".join(_bmp_rows(bidx % 2, 1)[::-1]), palette=pal[:2])
    runs = indices(33, 45, n=8, seed=SEED + 21)
    runs[:, 20:30] = 5  # (a long run of one index)
    out["bmp-rle8.bmp"] = bmp_bytes(45, 33, 8, _rle8([bytes(r) for r in runs[::-1]]), compression=1, palette=pal)
    out["bmp-rle4.bmp"] = bmp_bytes(45, 33, 4, _rle4([bytes(r) for r in (runs % 16)[::-1]]), compression=2,
                                    palette=pal[:16])
    out["bmp-os2.bmp"] = bmp_bytes(45, 33, 24, b"".join(rows[::-1]), header=12)
    out["bmp-cut.bmp"] = out["bmp-24.bmp"][:2000]

    # The other kinds Qt reads (its file dialog lists none of them; a drop or "All files" opens them)
    small_rgb = scene(32, 32, SEED + 22)
    small_rgba = np.dstack([small_rgb, alphas(32, 32)])
    out["other-tga.tga"] = tga_bytes(scene(40, 30, SEED + 23))
    out["other-ico.ico"] = qt_bytes(qimage(small_rgba), "ico")
    out["other-cur.cur"] = qt_bytes(qimage(small_rgba), "cur")
    out["other-icns.icns"] = qt_bytes(qimage(small_rgba), "icns")
    for kind in ("ppm", "pgm", "pbm", "xpm", "xbm", "wbmp"):
        out[f"other-{kind}.{kind}"] = qt_bytes(qimage(small_rgb), kind)
    out["other-svg.svg"] = (b'<svg xmlns="http://www.w3.org/2000/svg" width="40" height="30">'
                            b'<rect width="40" height="30" fill="#3a7"/><path d="M0 25 L40 5" stroke="#e33" '
                            b'stroke-width="2"/></svg>')

    # Headers that claim a huge size (the files are cut off after the header)
    out["huge-png-30000.png"] = png_header_only(30000, 30000)
    out["huge-png-rgb-8192x8192.png"] = png_header_only(8192, 8192)
    out["huge-png-rgb-8192x8193.png"] = png_header_only(8192, 8193)
    out["huge-png-gray-16384x16384.png"] = png_header_only(16384, 16384, 8, 0)
    out["huge-png-gray-16384x16385.png"] = png_header_only(16384, 16385, 8, 0)
    out["huge-png-rgba16-5792x5792.png"] = png_header_only(5792, 5792, 16, 6)
    out["huge-png-rgba16-5793x5793.png"] = png_header_only(5793, 5793, 16, 6)
    sof = struct.pack(">BHHB", 8, 30000, 30000, 3) + bytes((1, 0x22, 0, 2, 0x11, 0, 3, 0x11, 0))
    sos = struct.pack(">B", 3) + bytes((1, 0, 2, 0x11, 3, 0x11)) + bytes((0, 63, 0))
    out["huge-jpg-30000.jpg"] = (b"\xFF\xD8" + b"\xFF\xDB" + struct.pack(">H", 67) + b"\x00" + bytes([1] * 64)
                                 + b"\xFF\xC0" + struct.pack(">H", 2 + len(sof)) + sof
                                 + b"\xFF\xDA" + struct.pack(">H", 2 + len(sos)) + sos + b"\x00" * 64 + b"\xFF\xD9")
    out["huge-gif-30000.gif"] = (b"GIF89a" + struct.pack("<HHBBB", 30000, 30000, 0xF7, 0, 0) + bytes(768)
                                 + struct.pack("<BHHHHB", 0x2C, 0, 0, 30000, 30000, 0)
                                 + _gif_lzw(np.zeros(100, np.uint8))[:-1] + b"\x00\x3B")
    out["huge-bmp-30000.bmp"] = bmp_bytes(30000, 30000, 24, b"\x00" * 1000)
    out["huge-tif-30000.tif"] = tiff_bytes([{"w": 30000, "h": 30000, "bps": [8, 8, 8], "photometric": 2,
                                             "compression": 1, "strips": [b"\x00" * 1000]}])
    vp8l_head = bytes((0x2F,)) + struct.pack("<I", (16383 - 1) | ((16383 - 1) << 14))
    out["huge-webp-16383.webp"] = riff([(b"VP8L", vp8l_head + b"\x00" * 100)])

    # No picture at all, or a picture spoilt
    out["bad-words.png"] = "These are words, not a picture.".encode()
    out["bad-empty.png"] = b""
    out["bad-noise.jpg"] = random.Random(SEED + 24).randbytes(3000)
    png = out["png-rgb8.png"]
    out["bad-png-cut.png"] = png[:len(png) // 2]
    i = png.index(b"IDAT") + 20
    out["bad-png-crc.png"] = png[:i] + bytes((png[i] ^ 0xFF,)) + png[i + 1:]
    out["bad-png-zero.png"] = png_header_only(0, 10)

    # The 16 MP scale, on small pictures (each case below gives the smaller MAX_PIXELS)
    out["scale-rgb.png"] = png_bytes(scene(3000, 16, SEED + 30), 8, 2)
    out["scale-rgb-tall.png"] = png_bytes(scene(30, 600, SEED + 31), 8, 2)
    out["scale-rgba.png"] = png_bytes(np.dstack([scene(1400, 20, SEED + 32), alphas(20, 1400)]), 8, 6)
    out["scale-pal.png"] = png_bytes(indices(20, 1400, seed=SEED + 33)[..., None], 8, 3,
                                     plte=b"".join(bytes(c) for c in pal))
    out["scale-gray.png"] = png_bytes(gray_of(scene(1400, 20, SEED + 34))[..., None], 8, 0)
    out["scale-rgb16.png"] = png_bytes(noise16(20, 300, 3, SEED + 35), 16, 2)
    out["scale-wide.png"] = png_bytes(scene(5000, 8, SEED + 42), 8, 2)
    out["scale-gray-wide.png"] = png_bytes(gray_of(scene(3000, 8, SEED + 43))[..., None], 8, 0)
    out["scale-tie.png"] = png_bytes(scene(125, 32, SEED + 36), 8, 2)
    out["scale-odd.png"] = png_bytes(scene(333, 77, SEED + 37), 8, 2)
    out["scale-jpg.jpg"] = qt_bytes(qimage(scene(700, 30, SEED + 38)), "jpeg", quality=90)
    out["scale-gif.gif"] = gif_bytes(700, 30, pal, [(0, 0, indices(30, 700, seed=SEED + 39), 7, 0, False)])
    out["scale-bmp-alpha.bmp"] = bmp_bytes(400, 24, 32, b"".join(_bmp_rows(np.dstack([
        scene(400, 24, SEED + 40), alphas(24, 400)]), 32)[::-1]), header=124, compression=3,
        masks=(0xFF0000, 0xFF00, 0xFF, 0xFF000000))
    out["scale-webp.webp"] = qt_bytes(qimage(np.dstack([scene(700, 30, SEED + 41), alphas(30, 700)])), "webp",
                                      quality=100)
    out.update(more_forms())
    return out


def more_forms():
    """More forms of the six kinds, each one that Qt's readers take in their own way: stray bytes in a JPEG, BMP
    headers and alpha masks, 16-bit TIFF alpha, BigTIFF, gray with alpha in a TIFF, a GIF's empty screen, the
    readers' side limits and sides near 2^32. And forms of ICO, CUR, PNM, PAM and TGA that show how image's readers
    of those kinds differ from Qt's (the tracer refuses those kinds: DECISION.md)."""
    out = {}
    # JPEG: stray bytes before a marker, which libjpeg skips with a warning ("Corrupt JPEG data: 2 extraneous bytes
    # before marker 0xdb"), 0xFF fill bytes; the widest side libjpeg reads (65,500) and one more
    small = qt_bytes(qimage(scene(32, 24, SEED + 60)), "jpeg", quality=90)
    app0 = 4 + struct.unpack(">H", small[4:6])[0]
    sof, dqt, sos = small.index(b"\xFF\xC0"), small.index(b"\xFF\xDB"), small.index(b"\xFF\xDA")
    out["jpg-stray-after-soi.jpg"] = small[:2] + b"\x00" + small[2:]
    out["jpg-stray-before-dqt.jpg"] = small[:app0] + b"\x00\x00" + small[app0:]
    out["jpg-stray-junk.jpg"] = small[:dqt] + b"\x12\x34\x56" + small[dqt:]
    out["jpg-stray-before-sof.jpg"] = small[:sof] + b"\x00" + small[sof:]
    out["jpg-stray-ff00.jpg"] = small[:sof] + b"\xFF\x00" + small[sof:]
    out["jpg-stray-before-sos.jpg"] = small[:sos] + b"\x00\x00" + small[sos:]
    out["jpg-fill-ff.jpg"] = small[:sof] + b"\xFF\xFF\xFF" + small[sof:]
    out["jpg-wide-65500.jpg"] = jpeg_flat(65500, 1)
    out["jpg-wide-65501.jpg"] = jpeg_flat(65501, 1)

    # BMP: alpha masks in V4 and V5 headers of 16-, 24- and 32-bit pictures, with bit fields and without, masks in
    # another order; headers of 52 and 56 bytes (Adobe's V2 and V3) and of 64 (OS/2 2.x)
    b = scene(20, 14, SEED + 61)
    b16 = v555_of(b) | ((alphas(14, 20) > 127).astype(np.uint16) << 15)
    rows24 = b"".join(_bmp_rows(b, 24)[::-1])
    rows32 = b"".join(_bmp_rows(np.dstack([b, alphas(14, 20)]), 32)[::-1])
    argb, abgr = (0xFF0000, 0xFF00, 0xFF, 0xFF000000), (0xFF, 0xFF00, 0xFF0000, 0xFF000000)
    out["bmp-24-v4-alphamask.bmp"] = bmp_bytes(20, 14, 24, rows24, header=108, masks=argb)
    out["bmp-24-v5-alphamask.bmp"] = bmp_bytes(20, 14, 24, rows24, header=124, masks=argb)
    out["bmp-16-v5-alphamask.bmp"] = bmp_bytes(20, 14, 16, b"".join(_bmp_rows(b16, 16)[::-1]), header=124,
                                               masks=(0x7C00, 0x03E0, 0x001F, 0x8000))
    out["bmp-16-v5-565masks.bmp"] = bmp_bytes(20, 14, 16, b"".join(_bmp_rows(b16, 16)[::-1]), header=124,
                                              masks=(0xF800, 0x07E0, 0x001F, 0))
    out["bmp-32-v4-alpha.bmp"] = bmp_bytes(20, 14, 32, rows32, header=108, masks=argb)
    out["bmp-32-v4-bitfields.bmp"] = bmp_bytes(20, 14, 32, rows32, header=108, compression=3, masks=argb)
    out["bmp-32-v5-swapped.bmp"] = bmp_bytes(20, 14, 32, rows32, header=124, masks=abgr)
    out["bmp-32-v5-swapped-bitfields.bmp"] = bmp_bytes(20, 14, 32, rows32, header=124, compression=3, masks=abgr)
    out["bmp-32-v2-bitfields.bmp"] = bmp_bytes(20, 14, 32, rows32, header=52, compression=3, masks=argb[:3])
    out["bmp-32-v3-alpha.bmp"] = bmp_bytes(20, 14, 32, rows32, header=56, masks=argb)
    out["bmp-32-v3-bitfields.bmp"] = bmp_bytes(20, 14, 32, rows32, header=56, compression=3, masks=argb)
    out["bmp-24-os2v2.bmp"] = bmp_bytes(20, 14, 24, rows24, header=64)
    out["bmp-8-os2v2.bmp"] = bmp_bytes(20, 14, 8, b"".join(_bmp_rows(indices(14, 20, seed=SEED + 82), 8)[::-1]),
                                       header=64, palette=palette256(SEED + 83))

    # GIF: a logical screen of 0 x 0 (Qt takes the first frame's corner), and a first frame past the screen
    gi, gp = indices(14, 20, seed=SEED + 79), palette256(SEED + 80)
    for name, x, y in (("gif-screen0.gif", 0, 0), ("gif-screen0-offset.gif", 5, 3)):
        g = gif_bytes(20, 14, gp, [(x, y, gi, None, 0, False)])
        out[name] = g[:6] + struct.pack("<HH", 0, 0) + g[10:]
    out["gif-frame-beyond.gif"] = gif_bytes(20, 14, gp, [(10, 7, gi, None, 0, False)])

    # TIFF: 16-bit RGBA with each ExtraSamples (1 premultiplied, 2 straight, 0 unspecified, none), BigTIFF, gray with
    # alpha in 8 and 16 bits
    n4 = noise16(12, 16, 4, SEED + 62)
    pm16 = ((n4[..., :3].astype(np.uint64) * n4[..., 3:4] + 32767) // 65535).astype(np.uint16)
    out["tif-rgba16-assoc.tif"] = tiff_bytes([tiff_page(np.dstack([pm16, n4[..., 3]]), 2, bps=16,
                                                        extra={338: (3, [1])})])
    out["tif-rgba16-unassoc.tif"] = tiff_bytes([tiff_page(n4, 2, bps=16, extra={338: (3, [2])})])
    out["tif-rgba16-unspecified.tif"] = tiff_bytes([tiff_page(n4, 2, bps=16, extra={338: (3, [0])})])
    out["tif-rgba16-noextra.tif"] = tiff_bytes([tiff_page(n4, 2, bps=16)])
    out["tif-bigtiff.tif"] = bigtiff_bytes(tiff_page(scene(20, 14, SEED + 81), 2))
    g = gray_of(scene(20, 14, SEED + 63))
    out["tif-graya-unassoc.tif"] = tiff_bytes([tiff_page(np.dstack([g, alphas(14, 20)]), 1, extra={338: (3, [2])})])
    out["tif-graya16.tif"] = tiff_bytes([tiff_page(noise16(12, 16, 2, SEED + 64), 1, bps=16, extra={338: (3, [2])})])

    # Sides: libpng's limit (1,000,000) and one more, either way; sides near 2^32 (header only: their size in bytes
    # overflows 64 bits)
    out["wide-png-1000000.png"] = png_bytes(np.zeros((1, 1000000, 1), np.uint8), 8, 0)
    out["wide-png-1000001.png"] = png_bytes(np.zeros((1, 1000001, 1), np.uint8), 8, 0)
    out["png-tall-1000001.png"] = png_bytes(np.zeros((1000001, 1, 1), np.uint8), 8, 0)
    out["vast-png-2147483648.png"] = png_header_only(2 ** 31, 2 ** 31)
    out["vast-png-4294967295.png"] = png_header_only(2 ** 32 - 1, 2 ** 32 - 1)
    out["vast-bmp.bmp"] = bmp_bytes(-1, -2 ** 31, 24, b"\x00" * 100)  # (width 0xFFFFFFFF, height -2^31)
    out["vast-tif.tif"] = tiff_bytes([{"w": 2 ** 32 - 1, "h": 2 ** 32 - 1, "bps": [8, 8, 8], "photometric": 2,
                                       "compression": 1, "strips": [b"\x00" * 100]}])

    # ICO and CUR: two sizes (Qt reads the first, image the largest), a PNG entry without alpha, a 32-bit entry whose
    # AND mask isn't its alpha, a 16-bit entry, a real CUR (Qt's own "cur" writer makes an ICO)
    def rgba(n, seed):
        return np.dstack([scene(n, n, seed), alphas(n, n)])
    p48 = png_bytes(rgba(48, SEED + 66), 8, 6)
    out["ico-png-sizes.ico"] = ico_bytes([(16, 16, 32, png_bytes(rgba(16, SEED + 65), 8, 6)), (48, 48, 32, p48)])
    out["ico-png-rgb.ico"] = ico_bytes([(16, 16, 24, png_bytes(scene(16, 16, SEED + 67), 8, 2))])
    r16 = rgba(16, SEED + 68)
    odd = (np.indices((16, 16)).sum(0) % 3 == 0).astype(np.uint8)
    out["ico-bmp32-oddmask.ico"] = ico_bytes([(16, 16, 32, ico_bmp(r16, 32, odd))])
    out["ico-bmp16.ico"] = ico_bytes([(16, 16, 16, ico_bmp(v555_of(scene(16, 16, SEED + 73)), 16, odd))])
    out["cur-sizes.cur"] = ico_bytes([(16, 16, 32, ico_bmp(r16, 32, (alphas(16, 16) < 64).astype(np.uint8))),
                                      (48, 48, 32, p48)], kind=2)

    # PNM and PAM: a maxval under 255 (Qt rounds down, image to the nearest), and PAM (P7), which Qt doesn't read
    s = scene(10, 6, SEED + 74)
    out["pnm-ppm-100.ppm"] = pnm_bytes(6, 10, 6, 100, s.astype(np.uint32) * 100 // 255)
    out["pnm-pgm-100.pgm"] = pnm_bytes(5, 10, 6, 100, gray_of(s).astype(np.uint32) * 100 // 255)
    out["pnm-pam.pam"] = (b"P7\nWIDTH 10\nHEIGHT 6\nDEPTH 3\nMAXVAL 255\nTUPLTYPE RGB\nENDHDR\n"
                          + s.astype(np.uint8).tobytes())

    # TGA: run-length, gray and colour-mapped (Qt reads none of them), and 16-bit colour
    t = scene(12, 8, SEED + 77)
    bgr = t[::-1, :, ::-1].astype(np.uint8)

    def tga(kind, bits, body, cmap=b"", cmap_spec=(0, 0, 0)):
        return (struct.pack("<BBBHHBHHHHBB", 0, 1 if cmap else 0, kind, *cmap_spec, 0, 0, 12, 8, bits, 0)
                + cmap + body + bytes(8) + b"TRUEVISION-XFILE.\x00")
    out["tga-rle.tga"] = tga(10, 24, b"".join(b"\x00" + px.tobytes() for row in bgr for px in row))
    out["tga-gray.tga"] = tga(3, 8, gray_of(t)[::-1].astype(np.uint8).tobytes())
    out["tga-cmap.tga"] = tga(1, 8, indices(8, 12, n=16, seed=SEED + 78)[::-1].astype(np.uint8).tobytes(),
                              cmap=b"".join(bytes((b_, g_, r_)) for r_, g_, b_ in palette256(SEED + 71)[:16]),
                              cmap_spec=(0, 16, 24))
    v16 = ((t[..., 0].astype(np.uint16) >> 3) << 10) | ((t[..., 1].astype(np.uint16) >> 3) << 5) | (t[..., 2] >> 3)
    out["tga-16.tga"] = tga(2, 16, v16[::-1].astype("<u2").tobytes())
    out.update(tracer_forms())
    return out


def stripes(w, h, alpha=False, gray=False):
    """A picture with a side over 32,767 px that compresses well: ramps of different steps across and down, a sharp
    band every 97 px, and in the last 2,000 px of the long side, past 32,767, a sharp band every 7 px, where a blend's
    weight shows most: (h, w, 3), (h, w, 4) or (h, w, 1)."""
    y, x = np.mgrid[0:h, 0:w]
    img = np.zeros((h, w, 3), np.uint8)
    img[..., 0] = (x * 37 + y * 101) % 256
    img[..., 1] = (x * 13 + y * 7) % 256
    img[..., 2] = ((x // 3) * 59 + y * 29) % 256
    img[(x % 97) < 3] = (20, 200, 90)
    img[(y % 89) < 2] = (230, 40, 160)
    far = (x >= w - 2000) if w > h else (y >= h - 2000)
    img[far & (((x if w > h else y) % 7) < 2)] = (250, 250, 5)
    if gray:
        return gray_of(img)[..., None]
    if alpha:
        return np.dstack([img, ((x * 7 + y * 3) % 256).astype(np.uint8)])
    return img


def tracer_forms():
    """The forms R20 added (the tracer's picture part): a 1-bit PNG with a transparent colour (gray and palette), whose
    transparent parts Qt draws white; pictures with a side over 32,767 px, which Qt scales with its floating-point
    fetch there (SCALES); TIFFs of YCbCr without compression (1 x 1 and 2 x 2 subsampling) and of floats (32 bits
    with and without alpha, 16 bits)."""
    out = {}
    g = gray_of(scene(40, 30, SEED + 90))
    bits = (g > 120).astype(np.uint8)[..., None]
    out["png-gray1-trns.png"] = png_bytes(bits, 1, 0, trns=struct.pack(">H", 0))
    out["png-pal1-trns.png"] = png_bytes(bits, 1, 3, plte=bytes((20, 120, 220, 250, 200, 30)), trns=bytes((0, 100)))
    out["side-wide-rgb.png"] = png_bytes(stripes(32800, 2), 8, 2)
    out["side-wide-rgba.png"] = png_bytes(stripes(32800, 2, alpha=True), 8, 6)
    out["side-tall-gray.png"] = png_bytes(stripes(2, 32800, gray=True), 8, 0)
    out["side-tall-rgb.png"] = png_bytes(stripes(2, 32800), 8, 2)
    ycc = scene(20, 14, SEED + 91)
    out["tif-ycbcr.tif"] = tiff_bytes([tiff_page(ycc, 6, extra={530: (3, [1, 1])})])
    # (2 x 2 subsampling: each block of 2 x 2 pixels is its 4 Y values, then one Cb and one Cr)
    blocks = b"".join(bytes([ycc[by, bx, 0], ycc[by, bx + 1, 0], ycc[by + 1, bx, 0], ycc[by + 1, bx + 1, 0],
                             ycc[by, bx, 1], ycc[by, bx, 2]]) for by in range(0, 14, 2) for bx in range(0, 20, 2))
    out["tif-ycbcr-22.tif"] = tiff_bytes([{"w": 20, "h": 14, "bps": [8, 8, 8], "photometric": 6, "compression": 1,
                                           "strips": [blocks], "extra": {530: (3, [2, 2])}}])
    floats = (scene(20, 14, SEED + 92).astype(np.float32) / 255.0).astype("<f4")
    out["tif-float.tif"] = tiff_bytes([{"w": 20, "h": 14, "bps": [32, 32, 32], "photometric": 2, "compression": 1,
                                        "strips": [floats.tobytes()], "extra": {339: (3, [3, 3, 3])}}])
    fa = np.dstack([floats, (alphas(14, 20).astype(np.float32) / 255.0)]).astype("<f4")
    out["tif-float-rgba.tif"] = tiff_bytes([{"w": 20, "h": 14, "bps": [32] * 4, "photometric": 2, "compression": 1,
                                             "strips": [fa.tobytes()], "extra": {339: (3, [3] * 4), 338: (3, [2])}}])
    out["tif-float16.tif"] = tiff_bytes([{"w": 20, "h": 14, "bps": [16, 16, 16], "photometric": 2, "compression": 1,
                                          "strips": [floats.astype("<f2").tobytes()],
                                          "extra": {339: (3, [3, 3, 3])}}])
    return out


# (case: the MAX_PIXELS that its record uses: k = sqrt(MAX_PIXELS / pixels) gives the scale named after the case)
SCALES = {
    "scale-rgb.png": {"k0.9": 38880, "k0.75": 27000, "k0.5": 12000, "k0.45": 9720, "k0.3": 4320},
    "scale-rgb-tall.png": {"k0.7": 8820},
    "scale-rgba.png": {"k0.8": 17920, "k0.45": 5670},
    "scale-pal.png": {"k0.8": 17920, "k0.45": 5670},
    "scale-gray.png": {"k0.8": 17920, "k0.45": 5670},
    "scale-rgb16.png": {"k0.8": 3840},
    "scale-wide.png": {"k0.45": 8100},
    "scale-gray-wide.png": {"k0.9": 19440},
    "scale-tie.png": {"k0.5": 1000},
    "scale-odd.png": {"k0.613": 9636},
    "scale-jpg.jpg": {"k0.7": 10290},
    "scale-gif.gif": {"k0.7": 10290},
    "scale-bmp-alpha.bmp": {"k0.7": 4704},
    "scale-webp.webp": {"k0.7": 10290},
    # (sides over 32,767 px: the pieces of a row past it, or the rows past it, in floating point)
    "side-wide-rgb.png": {"k0.9": 53136, "k0.45": 13284},
    "side-wide-rgba.png": {"k0.8": 41984, "k0.45": 13284},
    "side-tall-gray.png": {"k0.9": 53136},
    "side-tall-rgb.png": {"k0.7": 32144},
}


def write_pictures(files):
    os.makedirs(PICTURES, exist_ok=True)
    for name, data in files.items():
        path = os.path.join(PICTURES, name)
        with open(path + ".tmp", "wb") as fh:
            fh.write(data)
        os.replace(path + ".tmp", path)


# ---------------------------------------------------------------- the record

class Window:
    """What TraceWindow.open_file uses of the window: box (the message box) and load_image (the picture with its
    name and JPEG mark)."""

    def __init__(self):
        self.said, self.loaded = [], []

    def box(self, kind, title, text):
        self.said.append([kind, title, text])

    def load_image(self, img, name="Traced graph", jpeg=False, entry=None):
        self.loaded.append((img, name, jpeg))


def record_case(path, max_pixels, tw, tc, warnings):
    """What 1.7.17 does with the picture file at path: the message box's words ("said") when open_file refuses it,
    else Qt's picture ("qt"), the name and JPEG mark, the RGB picture's mark ("rgb", and "_rgb" itself) and what
    Tracer.load raised ("axes_error")."""
    from PySide6.QtGui import QImageReader
    win = Window()
    warnings.clear()
    tw.TraceWindow.open_file(win, path)
    reader = QImageReader(path)
    rec = {"said": win.said[0] if win.said else None,
           "reader": {"format": bytes(reader.format()).decode(),
                      "size": [reader.size().width(), reader.size().height()],
                      "transformation": int(reader.transformation().value)},
           "warnings": list(warnings)}
    if not win.loaded:
        return rec
    img, name, jpeg = win.loaded[0]
    rec["qt"] = {"w": img.width(), "h": img.height(), "format": img.format().name, "depth": img.depth(),
                 "alpha": img.hasAlphaChannel()}
    rec["name"], rec["jpeg"] = name, jpeg
    fresh = tc.Tracer()
    v = dict(fresh.v)
    ta = dict(fresh.ta, manual=set(fresh.ta["manual"]), notes=dict(fresh.ta["notes"]), auto=dict(fresh.ta["auto"]))
    old = tc.MAX_PIXELS
    tc.MAX_PIXELS = max_pixels
    try:
        res = tw.prepared(img, name, jpeg, v, ta)
    finally:
        tc.MAX_PIXELS = old
    shape, crc, adler = res["mark"]
    rec["rgb"] = {"w": shape[1], "h": shape[0], "crc32": crc, "adler32": adler}
    rec["axes_error"] = None if res["error"] is None else str(res["error"])
    rec["_rgb"] = res["rgb"]
    return rec


def save_rgb(rgb, path):
    """An RGB array saved as an 8-bit RGB PNG by Qt's writer (lossless)."""
    from PySide6.QtGui import QImage
    h, w = rgb.shape[:2]
    data = np.ascontiguousarray(rgb, np.uint8).tobytes()
    img = QImage(data, w, h, 3 * w, QImage.Format_RGB888)
    if not img.save(path + ".tmp", "PNG"):
        raise SystemExit(f"could not write {path}")
    os.replace(path + ".tmp", path)


def qt_session():
    """Qt with no window (the offscreen platform), its warnings kept in a list."""
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    from PySide6.QtCore import qInstallMessageHandler
    from PySide6.QtWidgets import QApplication
    app = QApplication.instance() or QApplication([])
    warnings = []
    qInstallMessageHandler(lambda mode, ctx, msg: warnings.append(msg))
    return app, warnings


def record(files):
    from fixtures_common import app_copy, from_copy, write_fixture
    _app, warnings = qt_session()
    with app_copy() as app:
        from ui import trace_core as tc
        from ui import trace_window as tw
        from_copy(app, tc, tw)
        cases, outputs = {}, {}
        for name in sorted(files):
            path = os.path.join(PICTURES, name)
            runs = {"": BIG}
            runs.update({"@" + k: v for k, v in SCALES.get(name, {}).items()})
            for suffix, max_pixels in runs.items():
                rec = record_case(path, max_pixels, tw, tc, warnings)
                rec["file"], rec["max_pixels"] = name, max_pixels
                rgb = rec.pop("_rgb", None)
                case = name + suffix
                if rgb is not None:
                    rec["rgb"]["png"] = case + ".png"
                    outputs[case] = rgb
                cases[case] = rec
        os.makedirs(QT_OUT, exist_ok=True)
        for case, rgb in outputs.items():
            save_rgb(rgb, os.path.join(QT_OUT, case + ".png"))
        import PySide6
        from PySide6.QtCore import qVersion
        from PySide6.QtGui import QImageReader
        write_fixture(os.path.join(QT_OUT, "records.json"), {
            "about": {"qt": qVersion(), "pyside6": PySide6.__version__, "numpy": np.__version__,
                      "allocation_limit_mb": QImageReader.allocationLimit(),
                      "max_pixels": tc.MAX_PIXELS, "sync_pixels": tw.SYNC_PIXELS},
            "cases": cases})


# ---------------------------------------------------------------- the timing at 16 MP (--big)

def big_pictures(folder):
    """Large pictures for the timing, made in folder: a graph-like 4000 x 4000 PNG and JPEG (16 MP: no scale) and
    a 6000 x 4000 PNG and JPEG (24 MP: scaled to 16 MP)."""
    os.makedirs(folder, exist_ok=True)
    made = {}
    for w, h in ((4000, 4000), (6000, 4000)):
        rgb = np.ascontiguousarray(np.tile(scene(1000, 1000, SEED + 50), (h // 1000, w // 1000, 1)))
        rgb[..., 2] = ((np.arange(w)[None, :] // 7 + np.arange(h)[:, None] // 5) % 256).astype(np.uint8)
        img = qimage(rgb)
        for ext, fmt, quality in (("png", "PNG", -1), ("jpg", "JPEG", 90)):
            path = os.path.join(folder, f"big-{w}x{h}.{ext}")
            if not os.path.exists(path) and not img.save(path, fmt, quality):
                raise SystemExit(f"could not write {path}")
            made[os.path.basename(path)] = path
    return made


def record_big(folder):
    """Qt's time for each step of 1.7.17's reading of each large picture (QImage(path), rgb_of, picture_mark; 3 runs,
    the fastest of each kept) and its RGB picture, in folder (qt-big.json, qt-<name>.png)."""
    from fixtures_common import app_copy, from_copy
    from PySide6.QtGui import QImage
    qt_session()
    files = big_pictures(folder)
    with app_copy() as app:
        from ui import trace_core as tc
        from ui import trace_window as tw
        from_copy(app, tc, tw)
        out = {}
        for name, path in sorted(files.items()):
            times = {"open": [], "rgb_of": [], "picture_mark": []}
            for _ in range(3):
                t0 = time.perf_counter()
                img = QImage(path)
                t1 = time.perf_counter()
                rgb = tw.rgb_of(img)
                t2 = time.perf_counter()
                mark = tw.picture_mark(rgb)
                t3 = time.perf_counter()
                for k, dt in zip(times, (t1 - t0, t2 - t1, t3 - t2)):
                    times[k].append(round(dt, 4))
            save_rgb(rgb, os.path.join(folder, "qt-" + name + ".png"))
            out[name] = {"seconds": {k: min(v) for k, v in times.items()}, "all": times, "format": img.format().name,
                         "rgb": {"w": mark[0][1], "h": mark[0][0], "crc32": mark[1], "adler32": mark[2]},
                         "max_pixels": tc.MAX_PIXELS}
            print(name, out[name]["seconds"], out[name]["rgb"], flush=True)
    with open(os.path.join(folder, "qt-big.json"), "w", encoding="utf-8") as fh:
        json.dump(out, fh, indent=1)


# ---------------------------------------------------------------- Qt's size limit, kind by kind (--limits)

LIMIT = 256 << 20  # (QImageReader::allocationLimit of Qt 6.11, in bytes)


def _jpeg_head(w, h, n):
    sof = struct.pack(">BHHB", 8, h, w, n) + b"".join(bytes((i + 1, 0x11, 0)) for i in range(n))
    sos = struct.pack(">B", n) + b"".join(bytes((i + 1, 0)) for i in range(n)) + bytes((0, 63, 0))
    adobe = b"\xFF\xEE" + struct.pack(">H", 14) + b"Adobe" + bytes((0, 100, 0, 0, 0, 0, 0)) if n == 4 else b""
    return (b"\xFF\xD8" + adobe + b"\xFF\xDB" + struct.pack(">H", 67) + b"\x00" + bytes([1] * 64) + b"\xFF\xC0"
            + struct.pack(">H", 2 + len(sof)) + sof + b"\xFF\xDA" + struct.pack(">H", 2 + len(sos)) + sos
            + b"\x00" * 64 + b"\xFF\xD9")


def _png_head(w, h, depth, ctype, plte=False, trns=None):
    chunks = [_chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, depth, ctype, 0, 0, 0))]
    if plte:
        chunks.append(_chunk(b"PLTE", bytes(range(48))))
    if trns is not None:
        chunks.append(_chunk(b"tRNS", trns))
    chunks += [_chunk(b"IDAT", zlib.compress(b"\x00" * 100)), _chunk(b"IEND", b"")]
    return b"\x89PNG\r\n\x1a\n" + b"".join(chunks)


def _gif_head(w, h, trans):
    return (b"GIF89a" + struct.pack("<HHBBB", w, h, 0xF7, 0, 0) + bytes(768)
            + struct.pack("<BBBBHBB", 0x21, 0xF9, 4, 1 if trans else 0, 0, 0, 0)
            + struct.pack("<BHHHHB", 0x2C, 0, 0, w, h, 0) + _gif_lzw([0] * 50) + b"\x3B")


def _tif_head(w, h, bps, photometric, extra=None):
    return tiff_bytes([{"w": w, "h": h, "bps": bps, "photometric": photometric, "compression": 1,
                        "strips": [b"\x00" * 1000], "extra": extra or {}}])


def _webp_head(w, h, alpha):
    return riff([(b"VP8L", bytes((0x2F,)) + struct.pack("<I", (w - 1) | ((h - 1) << 14) | (alpha << 28))
                  + b"\x00" * 100)])


HEADS = {
    "PNG gray 1 bit": lambda w, h: _png_head(w, h, 1, 0), "PNG gray 8": lambda w, h: _png_head(w, h, 8, 0),
    "PNG gray 8 + tRNS": lambda w, h: _png_head(w, h, 8, 0, trns=b"\x00\x05"),
    "PNG gray 16": lambda w, h: _png_head(w, h, 16, 0),
    "PNG gray 16 + tRNS": lambda w, h: _png_head(w, h, 16, 0, trns=b"\x00\x05"),
    "PNG gray+alpha 8": lambda w, h: _png_head(w, h, 8, 4), "PNG gray+alpha 16": lambda w, h: _png_head(w, h, 16, 4),
    "PNG RGB 8": lambda w, h: _png_head(w, h, 8, 2), "PNG RGB 16": lambda w, h: _png_head(w, h, 16, 2),
    "PNG RGBA 8": lambda w, h: _png_head(w, h, 8, 6), "PNG RGBA 16": lambda w, h: _png_head(w, h, 16, 6),
    "PNG palette 8": lambda w, h: _png_head(w, h, 8, 3, plte=True),
    "PNG palette 8 + tRNS": lambda w, h: _png_head(w, h, 8, 3, plte=True, trns=b"\x80"),
    "JPEG gray": lambda w, h: _jpeg_head(w, h, 1), "JPEG colour": lambda w, h: _jpeg_head(w, h, 3),
    "JPEG CMYK": lambda w, h: _jpeg_head(w, h, 4),
    "GIF": lambda w, h: _gif_head(w, h, False), "GIF transparent": lambda w, h: _gif_head(w, h, True),
    "BMP 1 bit": lambda w, h: bmp_bytes(w, h, 1, b"\x00" * 1000, palette=[(0, 0, 0)] * 2),
    "BMP 8": lambda w, h: bmp_bytes(w, h, 8, b"\x00" * 1000, palette=[(0, 0, 0)] * 256),
    "BMP 16": lambda w, h: bmp_bytes(w, h, 16, b"\x00" * 1000), "BMP 24": lambda w, h: bmp_bytes(w, h, 24, b"\x00" * 1000),
    "BMP 32 alpha": lambda w, h: bmp_bytes(w, h, 32, b"\x00" * 1000, header=124, compression=3,
                                           masks=(0xFF0000, 0xFF00, 0xFF, 0xFF000000)),
    "WebP": lambda w, h: _webp_head(w, h, 0), "WebP alpha": lambda w, h: _webp_head(w, h, 1),
    "TIFF RGB 8": lambda w, h: _tif_head(w, h, [8, 8, 8], 2), "TIFF RGB 16": lambda w, h: _tif_head(w, h, [16] * 3, 2),
    "TIFF RGBA 8": lambda w, h: _tif_head(w, h, [8] * 4, 2, {338: (3, [2])}),
    "TIFF gray 8": lambda w, h: _tif_head(w, h, [8], 1), "TIFF gray 16": lambda w, h: _tif_head(w, h, [16], 1),
    "TIFF bilevel": lambda w, h: _tif_head(w, h, [1], 1),
    "TIFF palette 8": lambda w, h: _tif_head(w, h, [8], 3, {320: (3, [0] * 768)}),
}


def limits():
    """For each kind: a header 8192 pixels wide at the largest height that 8 and 4 bytes a pixel allow under the limit,
    and one row more, read by Qt (plain Qt: the limit is QImage's). Qt's refusal by its limit says "Rejecting image";
    the bytes a pixel Qt counts are the ones whose largest height it reads and whose row more it refuses."""
    import tempfile
    from PySide6.QtGui import QImage
    _app, warnings = qt_session()
    folder = tempfile.mkdtemp(prefix="aeq-s8-limits-")
    path = os.path.join(folder, "head")
    try:
        for kind, make in HEADS.items():
            seen = {}
            for bpp in (8, 4):
                rows = LIMIT // (8192 * bpp)
                said = []
                for h in (rows, rows + 1):
                    with open(path, "wb") as fh:
                        fh.write(make(8192, h))
                    warnings.clear()
                    QImage(path)
                    said.append(any("Rejecting" in m for m in warnings))
                seen[bpp] = said
            counted = next((b for b, (a, r) in seen.items() if not a and r), "?")
            print(f"{kind:22s} counted {counted} bytes a pixel   ({seen})", flush=True)
    finally:
        from fixtures_common import recycle
        recycle(folder)


def main():
    if sys.argv[1:] == ["--limits"]:
        limits()
        return
    if sys.argv[1:2] == ["--big"] and len(sys.argv) == 3:
        record_big(os.path.abspath(sys.argv[2]))
        return
    if sys.argv[1:]:
        raise SystemExit(__doc__)
    qt_session()
    files = make_pictures()
    write_pictures(files)
    record(files)
    total = sum(os.path.getsize(os.path.join(d, f)) for d in (PICTURES, QT_OUT) for f in os.listdir(d))
    print(f"{len(files)} pictures; pictures\\ and qt\\ hold {total / 1e6:.2f} MB")


if __name__ == "__main__":
    main()
