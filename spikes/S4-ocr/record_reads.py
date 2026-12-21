"""Spike S4: Windows' text reader as 1.7.17's tracer uses it, recorded on the sample graph (plan 3.3, S4).

    PY = "<main folder>\\.venv\\Scripts\\python.exe" -X utf8
    PY spikes\\S4-ocr\\record_reads.py              records python\\ (about 15 s; needs Windows' text reader)
    PY spikes\\S4-ocr\\record_reads.py --out DIR    records into DIR instead (DIR is made; it must not be there)

In a copy of python-final (rust\\tools\\fixtures_common.py), in a process with no window (Qt's offscreen platform,
loaded before the reader: AGENTS.md's trap, the reader started first and Qt after it crashes Python), the sample
graph (trace_window.sample_image, as the tracer gets it through rgb_of) is read the ways 1.7.17 reads labels:

- the label read, as the tracer's window does it (Tracer.load, then read_labels with ui\\ocr.words, then
  use_labels): each read_region call is kept (the part, the scale, the enlarged picture given to the reader, the
  words that came back), and what the read gave (the values, the note, the green boxes);
- the automatic read (trace_core.auto_read, as a picture from a website gets it): each read_strip call is kept (the
  part, k, the treatment, the copies, the picture, the words), and its two label checks;
- read_strip's treatments on the sample's own label places (treatments() says which), as the automatic read finds
  no dB label in the sample.

Each picture given to the reader is read 3 times: whether its words are the same each time, and the times. The
enlarged parts of the label read are kept by size, CRC-32 and Adler-32 only (the spike makes them again from
python\\sample.png); the other pictures as PNG (python\\auto-<n>.png, treated-<n>.png), as no zoom of the spike makes
them.

Also measured, for DECISION.md: how long a reader takes to make; what Windows does with a picture under 40 px and
with a side over its limit; two reads at the same time from two threads without ocr.words' lock.
"""
import asyncio
import json
import os
import platform
import sys
import threading
import time
import zlib

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
OUT = os.path.join(HERE, "python")
REPEAT = 3  # (each picture read so many times)
# The "90" dB label of the sample graph at its own size (rows 64 to 87, columns 50 to 85): a picture under 40 px.
SMALL_LABEL = (64, 88, 50, 86)

sys.path.insert(0, os.path.join(ROOT, "rust", "tools"))


def qt_session():
    """Qt with no window (the offscreen platform), loaded before Windows' text reader. Windows' fonts are named for
    it, as tests\\helpers\\session.py does: without them the offscreen platform draws no text at all (the sample
    graph had no labels)."""
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    os.environ["QT_QPA_FONTDIR"] = os.path.join(os.environ.get("WINDIR", r"C:\Windows"), "Fonts")
    from PySide6.QtWidgets import QApplication
    return QApplication.instance() or QApplication([])


def mark(a):
    """A picture's size and check sums (CRC-32 and Adler-32 of its RGB bytes, rows from the top)."""
    b = np.ascontiguousarray(a, np.uint8).tobytes()
    h, w = a.shape[:2]
    return {"width": int(w), "height": int(h), "crc32": zlib.crc32(b), "adler32": zlib.adler32(b)}


def key_of(m):
    return f"{m['width']}x{m['height']}-{m['crc32']:08x}-{m['adler32']:08x}"


def word(w):
    """A word as the reader or the tracer gives it: its text and box, and read_strip's copy when it has one."""
    out = {"text": w["text"], "x0": float(w["x0"]), "y0": float(w["y0"]), "x1": float(w["x1"]),
           "y1": float(w["y1"])}
    if "copy" in w:
        out["copy"] = int(w["copy"])
    return out


def save_rgb(rgb, path):
    """An RGB array saved as a PNG by Qt's writer (lossless): 8-bit gray when each pixel's three values are the same
    (the "dark text on white" treatment: a third of the size), else 8-bit RGB."""
    from PySide6.QtGui import QImage
    h, w = rgb.shape[:2]
    rgb = np.ascontiguousarray(rgb, np.uint8)
    if np.array_equal(rgb[..., 0], rgb[..., 1]) and np.array_equal(rgb[..., 0], rgb[..., 2]):
        data = np.ascontiguousarray(rgb[..., 0]).tobytes()
        img = QImage(data, w, h, w, QImage.Format_Grayscale8)
    else:
        data = rgb.tobytes()
        img = QImage(data, w, h, 3 * w, QImage.Format_RGB888)
    if not img.save(path + ".tmp", "PNG"):
        raise SystemExit(f"could not write {path}")
    os.replace(path + ".tmp", path)


class Reader:
    """The ocr_words given to the tracer: 1.7.17's own reader (ui\\ocr.words), each new picture read REPEAT times
    (pictures: its key -> its record; arrays: its key -> the picture). seen(fn) gives fn with the key of each
    picture it is given put in `last`: the automatic read's memo answers a picture read before without calling
    words()."""

    def __init__(self, ocr):
        self.ocr, self.pictures, self.arrays, self.last = ocr, {}, {}, None

    def seen(self, ocr_words):
        def call(a):
            self.last = key_of(mark(a))
            return ocr_words(a)
        return call

    def words(self, a):
        a = np.ascontiguousarray(a, np.uint8)
        m = mark(a)
        k = key_of(m)
        if k not in self.pictures:
            runs, times = [], []
            for _ in range(REPEAT):
                t0 = time.perf_counter()
                runs.append([word(w) for w in self.ocr.words(a)])
                times.append(round(time.perf_counter() - t0, 4))
            self.pictures[k] = dict(m, words=runs[0], same_each_time=all(r == runs[0] for r in runs), seconds=times)
            self.arrays[k] = a
        return [dict(w) for w in self.pictures[k]["words"]]


def part_name(box, x0, y0, x1, y1):
    """read_labels' name for a part (its own comments): left, right, below or inside the plot."""
    if x0 == box["x0"]:
        return "inside"
    if y0 == box["y1"] + 2:
        return "below"
    if x0 == 0:
        return "left"
    return "right"


def label_read(tc, reader, rgb):
    """The label read as the tracer's window makes it for a picture you open (take_picture, then read_labels)."""
    t = tc.Tracer()
    t.load(rgb, "Sample IEM", False)
    before = t.detect_note
    regions = []
    real = t.read_region

    def read_region(ocr_words, x0, y0, x1, y1, scale):
        reader.last = None
        out = real(reader.seen(ocr_words), x0, y0, x1, y1, scale)
        regions.append({"part": part_name(t.box, x0, y0, x1, y1), "region": [float(v) for v in (x0, y0, x1, y1)],
                        "scale": float(scale), "picture": reader.last, "words": [word(w) for w in out]})
        return out
    t.read_region = read_region
    t.moved = {"d": False, "f": False}
    t.label_token += 1
    res = t.read_labels(reader.words)
    note = t.use_labels(res, before)

    def pairs(ps):
        return [{"p": float(p["p"]), "v": float(p["v"]), "text": p["w"]["text"]} for p in ps or []]
    return {"box": {k: float(v) for k, v in t.box.items()}, "W": t.W, "H": t.H, "detect_note": before,
            "regions": regions, "db": pairs(res["db"]), "hz": pairs(res["hz"]),
            "values": {k: t.v[k] for k in ("d1", "d2", "f1", "f2")}, "axis_note": note,
            "label_words": [word(w) for w in t.label_words]}


def auto_read(tc, ta, reader, rgb):
    """The automatic read of the sample graph (trace_core.auto_read, as for a picture from a website)."""
    strips, done = [], set()
    real = ta.read_strip

    def read_strip(rgb_, ocr_words, x0, y0, x1, y1, k, gray, copies=1):
        reader.last = None
        out = real(rgb_, reader.seen(ocr_words), x0, y0, x1, y1, k, gray, copies)
        key = (float(x0), float(y0), float(x1), float(y1), float(k), gray, int(copies))
        if key not in done:  # (a later read of the same part: the memo's)
            done.add(key)
            strips.append({"region": [float(v) for v in (x0, y0, x1, y1)], "k": float(k), "gray": gray,
                           "copies": int(copies), "picture": reader.last, "words": [word(w) for w in out]})
        return out
    ta.read_strip = read_strip
    try:
        t0 = time.perf_counter()
        r = tc.auto_read(rgb, reader.words, False, "Sample IEM")
        seconds = time.perf_counter() - t0
    finally:
        ta.read_strip = real
    checks = {c.name: {"ok": bool(c.ok), "reason": c.reason} for c in r.checks
              if c.name in ("axes_hz_labels", "axes_db_labels")}
    return {"strips": strips, "checks": checks, "ok": bool(r.ok), "seconds": round(seconds, 3)}


def treatments(ta, reader, rgb, labels, auto):
    """read_strip's treatments on the sample graph's own label places, each read as the automatic read reads a part
    (k: the treatment's, times 600 / the grid's width, as read_hz and read_db scale it). The automatic read looks for
    dB labels inside the plot (a CrinGraph page's place) and the sample has them left of it, so it read none: here the
    Hz labels' row (read_hz's first part) with each of TREATMENTS, the dB labels' column left of the plot with each of
    TREATMENTS, and the 90 and 60 dB labels each by itself on its grid line, as read_db's second way, with each of
    LABEL_TREATMENTS and SHARP_TREATMENTS, LABEL_COPIES copies side by side."""
    box = labels["box"]
    f = 600.0 / max(ta.SMALL_GRID, box["x1"] - box["x0"])
    parts = []

    def one(region, k, gray, copies=1):
        reader.last = None
        k = max(1.0, k)
        out = ta.read_strip(rgb, reader.seen(reader.words), *region, k, gray, copies)
        parts.append({"region": [float(v) for v in region], "k": float(k), "gray": gray, "copies": int(copies),
                      "picture": reader.last, "words": [word(w) for w in out]})
    for k, gray in ta.TREATMENTS:
        one(auto["strips"][0]["region"], k * f, gray)
    for k, gray in ta.TREATMENTS:
        one([1.0, box["y0"], box["x0"] - 2, box["y1"]], k * f, gray)
    gap = (box["y1"] - box["y0"]) / 10  # (the dB lines every 5 dB, 90 to 40)
    for r in (box["y0"], box["y0"] + 6 * gap):
        for k, gray in ta.LABEL_TREATMENTS + ta.SHARP_TREATMENTS:
            one([1.0, r - 0.5 * gap, box["x0"] - 2, r + 0.5 * gap], k * f, gray, ta.LABEL_COPIES)
    return parts


def seeded_bytes(seed, n):
    """n bytes from a seed, the same in the spike's Rust check (tests\\against_python.rs): x = x * 1103515245 + 12345
    modulo 2^31, each byte bits 16 to 23 of x."""
    out, x = bytearray(n), seed
    for i in range(n):
        x = (x * 1103515245 + 12345) & 0x7FFFFFFF
        out[i] = (x >> 16) & 0xFF
    return bytes(out)


def zoom_cases(n=300, seed=20261220):
    """SciPy's ndimage.zoom(part, (k, k, 1), order=1), as read_region calls it, on n seeded pictures: sides 1 to 60
    px, k from read_region's (4, 2, 4000 / side, 9000 / side for a part over 9,000 px) and others from 0.5 to 6; every
    third picture black and white only. Each case: the picture's seed and size, k, and SciPy's result by size and
    check sums; "black_end": SciPy left the last row or column black (its place past the last pixel by a rounding)."""
    import random
    from scipy import ndimage
    rnd = random.Random(seed)
    cases = []
    for i in range(n):
        w, h = rnd.randint(1, 60), rnd.randint(1, 60)
        k = rnd.choice([4.0, 2.0, 4000 / rnd.randint(1000, 4000), 9000 / rnd.randint(9001, 12000),
                        rnd.uniform(0.5, 6.0), rnd.uniform(1.0, 6.0)])
        s = rnd.randrange(2 ** 31)
        a = np.frombuffer(seeded_bytes(s, w * h * 3), np.uint8).reshape(h, w, 3)
        if i % 3 == 0:
            a = (a >> 7) * np.uint8(255)
        big = ndimage.zoom(a, (k, k, 1), order=1)
        oh, ow = big.shape[:2]
        ends = lambda n_in, n_out: n_out > 1 and (n_out - 1) * ((n_in - 1) / (n_out - 1)) > n_in - 1
        cases.append(dict(mark(big), seed=s, w=w, h=h, k=k, bilevel=i % 3 == 0,
                          black_end=bool(ends(h, oh) or ends(w, ow))))
    return cases


def outcome(fn):
    """What a call of the reader gave: {"words": [texts]} or {"error": its words}."""
    try:
        return {"words": [w["text"] for w in fn()]}
    except Exception as e:  # (Windows' own words are what is measured)
        return {"error": f"{type(e).__name__}: {e}"}


def measured(ocr, rgb):
    """What Windows' reader does at its edges, through 1.7.17's own calls (ocr._read is one read, without words()'s
    padding and lock)."""
    from winrt.windows.media.ocr import OcrEngine

    def read(a):
        return lambda: asyncio.run(ocr._read(np.ascontiguousarray(a, np.uint8)))
    starts = []
    for _ in range(3):
        t0 = time.perf_counter()
        eng = OcrEngine.try_create_from_user_profile_languages()
        starts.append(round(time.perf_counter() - t0, 4))
    white = lambda h, w: np.full((h, w, 3), 255, np.uint8)
    y0, y1, x0, x1 = SMALL_LABEL
    label = rgb[y0:y1, x0:x1]
    small = {f"white {w} x {h}": outcome(read(white(h, w))) for h, w in ((1, 1), (20, 20), (39, 39), (39, 100),
                                                                          (100, 39), (40, 40))}
    small[f"the 90 label, {x1 - x0} x {y1 - y0}, as it is"] = outcome(read(label))
    small[f"the 90 label, {x1 - x0} x {y1 - y0}, padded by ocr.words"] = outcome(lambda: ocr.words(label))
    side = {f"white {w} x {h}": outcome(read(white(h, w))) for h, w in ((40, 10000), (40, 10001), (10000, 40),
                                                                         (10001, 40))}
    # two reads at the same time, each in its own thread, without words()'s lock
    big = np.ascontiguousarray(np.tile(rgb, (2, 2, 1)))
    rounds = []

    def work(i, gate, got):
        gate.wait()
        got[i] = outcome(read(big))
    for _ in range(3):
        gate, got = threading.Barrier(2), [None, None]
        threads = [threading.Thread(target=work, args=(i, gate, got)) for i in range(2)]
        for th in threads:
            th.start()
        for th in threads:
            th.join(60)
        # (sorted: which thread wins changes from run to run)
        rounds.append(sorted(("error: " + g["error"]) if "error" in g else f"{len(g['words'])} words" for g in got))
    return {"engine_seconds": starts, "language": eng.recognizer_language.language_tag,
            "max_image_dimension": OcrEngine.max_image_dimension, "small": small, "side": side,
            "two_at_once": rounds}


def main():
    args = sys.argv[1:]
    if args and (len(args) != 2 or args[0] != "--out" or os.path.exists(args[1])):
        raise SystemExit(__doc__)
    out = os.path.abspath(args[1]) if args else OUT
    qt_session()
    from fixtures_common import app_copy, from_copy, recycle, write_fixture
    with app_copy() as app:
        from ui import ocr, trace_auto as ta, trace_core as tc, trace_window as tw
        from_copy(app, ocr, ta, tc, tw)
        t0 = time.perf_counter()
        try:
            ocr._get_engine()
        except ocr.Unavailable as e:
            raise SystemExit(f"this PC has no text reader for its language ({e}): nothing recorded") from None
        first = round(time.perf_counter() - t0, 4)
        img, _truth = tw.sample_image()
        rgb = tw.rgb_of(img)
        reader = Reader(ocr)
        labels = label_read(tc, reader, rgb)
        auto = auto_read(tc, ta, reader, rgb)
        treated = treatments(ta, reader, rgb, labels, auto)
        edges = measured(ocr, rgb)
        zooms = zoom_cases()
        if out == OUT and os.path.isdir(OUT):  # (the record before, whole, to the Recycle Bin: nothing of it stays)
            recycle(OUT)
        os.makedirs(out)
        save_rgb(rgb, os.path.join(out, "sample.png"))
        for prefix, parts in (("auto", auto["strips"]), ("treated", treated)):
            n = 0
            for s in parts:
                rec = reader.pictures[s["picture"]] if s["picture"] else None
                if rec is not None and "png" not in rec:
                    rec["png"] = f"{prefix}-{n:02d}.png"
                    save_rgb(reader.arrays[s["picture"]], os.path.join(out, rec["png"]))
                    n += 1
        import PySide6
        import scipy
        from importlib.metadata import version
        write_fixture(os.path.join(out, "reads.json"), {
            "about": {"windows": platform.version(), "python": platform.python_version(), "numpy": np.__version__,
                      "scipy": scipy.__version__, "pyside6": PySide6.__version__,
                      "winrt": version("winrt-Windows.Media.Ocr"), "first_words_call_seconds": first,
                      "ocr_side": tc.OCR_SIDE, "sample": dict(mark(rgb), png="sample.png")},
            "label_read": labels, "auto_read": auto, "treatments": treated, "pictures": reader.pictures,
            "measured": edges, "zoom_cases": zooms})
        print(json.dumps({"values": labels["values"], "note": labels["axis_note"], "checks": auto["checks"],
                          "pictures": len(reader.pictures),
                          "treated": [" ".join(w["text"] for w in t["words"]) for t in treated]}, ensure_ascii=False))
        print(json.dumps(edges, ensure_ascii=False))
        print(f"zoom cases: {len(zooms)}, {sum(z['black_end'] for z in zooms)} with SciPy's black last row or column")


if __name__ == "__main__":
    main()
