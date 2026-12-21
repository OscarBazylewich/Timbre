"""The fixtures of rust\\tracer's automatic read, part 1 (the grid, the labels, the drawn numbers and the axes'
checks), recorded from python-final's own trace_auto in a copy of it (fixtures_common.py), in a process with no
window (Qt's offscreen platform, Windows' fonts named for it, read only).

    PY = "<main folder>\\.venv\\Scripts\\python.exe" -X utf8
    cargo build -p tracer --release --example drawn_numbers      (in rust\\; the drawn numbers' server)
    PY rust\\tools\\record_auto_fixtures.py        about 45 s; needs Windows' text reader (an English OCR language)

Where: tests\\fixtures\\auto\\ the core look-alikes (committed: the owner's decision O2, "Only the core ones") and
auto.json; tests\\fixtures\\local\\ the other look-alikes and local.json, kept on this PC only (git-ignored: their
checks skip, saying so, where the folder is missing, as on GitHub).

What it records:
- the look-alikes of a CrinGraph graph the checks use (python-final's tests\\helpers\\website_graph.py, drawn with
  Qt and Consolas), each saved as the RGB picture the read gets (PNG, lossless; a JPEG form after its decoding), with
  its truth (the true words of its labels, the grid's true edges, the dB grid rows, the ticks' columns); for each:
  find_plot (and the first pass's distances and filters, by CRC-32, so a difference points at its step), read_hz and
  read_db with the true words in place of the text reader (helpers.website_graph.truth_reader, drawn_labels off as
  in tests\\tracer\\conftest.py), and auto_read's checks and axis values with the true words;
- drawn_labels with the tracer's own drawn numbers (fontdue, through the drawn_numbers example) in place of Qt's, on
  look-alikes whose dB labels the reader doesn't read (spikes\\S9-digits\\DECISION.md, rule 7);
- the sample graph (tests\\fixtures\\sample-sample.png) read by the automatic read with Windows' text reader: each
  part given to the reader (its place, enlargement, treatment and copies; the enlarged picture's size, CRC-32 and
  Adler-32; the words), and read_strip's treatments on the sample's own labels (spikes\\S4-ocr's 63 and 26 pictures);
- SciPy's and NumPy's routines on small seeded inputs (bit for bit): zoom of order 3 and its spline filter,
  gaussian_filter, uniform_filter1d, median_filter, median, percentile; the Gaussian weights and log10 of the ticks;
- the grid's and the labels' functions on seeded inputs: tick_fit, few_lines, heavy_fit, narrow_err, uniform_rows,
  votes, db_fit, hz_loose and db_loose.
Numbers keep every digit (the Rust checks compare them bit for bit or within 1e-6); NaN is the word "NaN".
"""
import math
import os
import random
import subprocess
import sys
import zlib

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
FIXTURES = os.path.join(ROOT, "rust", "tracer", "tests", "fixtures")
CORE = os.path.join(FIXTURES, "auto")
LOCAL = os.path.join(FIXTURES, "local")
EXE = os.path.join(ROOT, "rust", "target", "release", "examples", "drawn_numbers.exe")
SEED = 20261222
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)

sys.path.insert(0, HERE)

NO_WORDS = lambda rgb: []  # (an ocr_words that reads nothing: the stand-in gives the words)
# (a real page: the page #fafafa or #f9f9f9, the graph white, the grid's lines light gray: test_trace_real_page.py)
PAGE = {"page": True, "background": "#fafafa", "graph_fill": "#ffffff", "grid": ("#f0f0f0", "#f7f7f7")}
PALE_PAGE = {"page": True, "background": "#f9f9f9", "graph_fill": "#ffffff", "grid": ("#f8f8f8", "#f6f6f6")}
ONE_WEBSITE = [30, 50, 80, 150, 300, 500, 800, 1500, 3000, 5000, 8000, 15000]
SMALL_GRAPH = [20, 30, 50, 100, 200, 500, 1000, 2000, 5000, 10000, 15000, 20000]
LIGHT_LABELS = {"background": "#ffffff", "grid": ("#ececec", "#f4f4f4"), "hz_labels": ("#c4c4c4", 335)}
TICKS_INNER = [30, 40, 50, 60, 80, 100, 150, 200, 300, 400, 500, 600, 800, 1000, 1500, 2000, 3000, 4000, 5000, 6000,
               8000, 10000, 15000]

# (name, core, website_graph's options, JPEG quality or None); the core ones are the pictures the checks of
# test_trace_website.py and test_trace_real_page.py need
CASES = [
    ("w1000", True, {"plot_w": 1000}, None),
    ("w1000-page", True, {"plot_w": 1000, "page": True}, None),
    ("w600-page", True, {"plot_w": 600, "page": True}, None),
    ("w700-gray-page", True, dict(plot_w=700, **PAGE), None),
    ("w1000-gray-page", True, dict(plot_w=1000, **PAGE), None),
    ("w700-pale-page", True, dict(plot_w=700, **PALE_PAGE), None),
    ("w1000-pale-page", True, dict(plot_w=1000, **PALE_PAGE), None),
    ("w1000-no-ends", True, {"plot_w": 1000, "lines": TICKS_INNER}, None),
    ("w700-small-graph", True, {"plot_w": 700, "lines": SMALL_GRAPH}, None),
    ("w1300-light-labels", True, dict(plot_w=1300, **LIGHT_LABELS), None),
    ("w1000-labels-on-lines", True, {"plot_w": 1000, "db_label_dy": 3.3}, None),
    ("w450", True, {"plot_w": 450}, None),
    ("w1000-db-60-72", True, {"plot_w": 1000, "db_range": (60, 72), "db_step": 2}, None),
    ("w1000-db-55-95", True, {"plot_w": 1000, "db_range": (55, 95)}, None),
    ("w1000-jpeg60", False, {"plot_w": 1000}, 60),
    ("w600", False, {"plot_w": 600}, None),
    ("w600-jpeg60", False, {"plot_w": 600}, 60),
    ("w1400", False, {"plot_w": 1400}, None),
    ("w1400-jpeg60", False, {"plot_w": 1400}, 60),
    ("w1000-one-website", False, {"plot_w": 1000, "lines": ONE_WEBSITE}, None),
    ("w700-small-graph-16", False, {"plot_w": 700, "lines": sorted(SMALL_GRAPH + [300, 1500, 3000, 8000])}, None),
    ("w1000-ten-times-high", False, {"plot_w": 1000, "decade": 1}, None),
    ("w1000-ten-times-low", False, {"plot_w": 1000, "decade": -1}, None),
    ("w1000-page-jpeg50", False, {"plot_w": 1000, "page": True}, 50),
    ("w2400-jpeg85", False, {"plot_w": 2400}, 85),
]
# (the look-alikes drawn_labels is recorded on: its dB labels not read)
DRAWN_CASES = ["w1000", "w700-gray-page", "w1300-light-labels", "w450", "w1000-jpeg60", "w600-jpeg60"]


def full(x):
    """A number with every digit (NaN and the infinities as words)."""
    from fixtures_common import num
    return num(x, None)


def fulls(xs):
    return [full(x) for x in xs]


def word(w):
    return {"text": w["text"], "x0": full(w["x0"]), "y0": full(w["y0"]), "x1": full(w["x1"]), "y1": full(w["y1"])}


def mark(a):
    """A picture's size and check sums (CRC-32 and Adler-32 of its RGB bytes, rows from the top)."""
    b = np.ascontiguousarray(a, np.uint8).tobytes()
    h, w = a.shape[:2]
    return {"width": int(w), "height": int(h), "crc32": zlib.crc32(b), "adler32": zlib.adler32(b)}


def crc(a, dtype):
    return zlib.crc32(np.ascontiguousarray(a, dtype).tobytes())


def hexed(a, dtype):
    return np.ascontiguousarray(a, dtype).tobytes().hex()


# ---------------------------------------------------------------- what the read gave, as the Rust checks read it

def fit_of(f):
    return None if f is None else {"a": full(f["a"]), "b": full(f["b"]), "hits": int(f["hits"]),
                                   "extra": int(f["extra"]), "err": full(f["err"]), "resid": fulls(f["resid"]),
                                   "few": bool(f.get("few", False))}


def plot_of(p):
    if not p["ok"]:
        return {"ok": False, "why": p["why"], "n": int(p["n"])}
    return {"ok": True, "x0": full(p["x0"]), "x1": full(p["x1"]), "y0": int(p["y0"]), "y1": int(p["y1"]),
            "fit": fit_of(p["fit"]), "hy": [[full(r), full(h)] for r, h in p["hy"]],
            "vx": [[full(x), full(h)] for x, h in p["vx"]], "bg": fulls(p["bg"]), "noise": full(p["noise"]),
            "d": crc(p["d"], "<f4")}


def first_pass(ta, rgb):
    """plot_with's first steps from the picture's most common colour: the colour, each pixel's distance from it, the
    ridge across vertical lines, its mean down 21 rows (CRC-32 of each float32 picture)."""
    from scipy import ndimage
    bg = ta.background(rgb)
    d = ta.distance(rgb, bg)
    rv = ta.ridge(d, 1)
    m = ndimage.uniform_filter1d(rv, 21, axis=0, mode="nearest")
    return {"bg": fulls(bg), "d": crc(d, "<f4"), "rv": crc(rv, "<f4"), "m": crc(m, "<f4")}


def label_of(q, tick=True):
    out = {"v": full(q["v"]), "x": full(q["x"]), "n": int(q["n"]), "strict": bool(q["strict"]), "w": word(q["w"])}
    if tick:
        out["tick"] = full(q["tick"])
    return out


def hz_of(g):
    return None if g is None else {
        "shift": g["shift"], "agree": fulls(g["agree"]), "against": int(g["against"]), "tries": int(g.get("tries", 0)),
        "words": [label_of(q) for q in g["words"]], "other": [label_of(q, False) for q in g["other"]]}


def cand_of(q):
    return None if q is None else {"p": full(q["p"]), "v": full(q["v"]), "strict": bool(q["strict"]),
                                   "n": int(q["n"]), "w": word(q["w"])}


def db_of(b):
    if b is None:
        return None
    return {"pairs": [cand_of(q) for q in b["pairs"]], "step": full(b.get("step")), "against": int(b["against"]),
            "k": full(b.get("k")), "v0": full(b.get("v0")), "rows": int(b["rows"]), "tries": int(b.get("tries", 0)),
            "single": cand_of(b.get("single")), "wrong": len(b["wrong"]),
            "drawn": None if b.get("drawn") is None else fulls(b["drawn"])}


def read_of(r):
    t = r.tracer
    return {"ok": bool(r.ok), "checks": [[c.name, bool(c.ok), c.reason] for c in r.checks],
            "plot": None if r.plot is None else [int(r.plot[k]) for k in ("x0", "y0", "x1", "y1")],
            "v": {k: t.v[k] for k in ("f1", "f2", "d1", "d2")}, "axis_note": t.axis_note,
            "label_words": [word(w) for w in t.label_words]}


# ---------------------------------------------------------------- the look-alikes

def save_png(rgb, path):
    from record_tracer_fixtures import save_png as save
    save(rgb, path)


def truth_of(wg, truth):
    return {"words": [word(w) for w in truth["words"]], "plot": {k: full(v) for k, v in truth["plot"].items()},
            "db_rows": fulls(truth["db_rows"]), "ticks": fulls(truth["x"](f) for f in wg.TICKS),
            "scale": full(truth["scale"])}


def look_alikes(ta, tc, wg, core):
    """Each look-alike of CASES (the core ones, or the others): its picture saved, and what the read gives."""
    out = []
    real_strip, real_drawn = ta.read_strip, ta.DRAWN
    folder = CORE if core else LOCAL
    os.makedirs(folder, exist_ok=True)
    try:
        ta.DRAWN = None  # (as tests\tracer\conftest.py: the look-alikes' sharp labels are read by the stand-in)
        for name, is_core, kw, jpeg in CASES:
            if is_core != core:
                continue
            img, truth = wg.website_graph(**kw)
            rgb = wg.as_rgb(img, jpeg)
            file = f"{name}.png"
            save_png(rgb, os.path.join(folder, file))
            plot = ta.find_plot(rgb)
            ta.read_strip = wg.truth_reader(truth)
            hz = ta.read_hz(rgb, NO_WORDS, plot) if plot["ok"] else None
            db = ta.read_db(rgb, NO_WORDS, plot) if plot["ok"] else None
            r = tc.auto_read(rgb, NO_WORDS, bool(jpeg), "Sample IEM")
            ta.read_strip = real_strip
            out.append({"name": name, "file": file, "jpeg": jpeg, "shape": [int(v) for v in rgb.shape[:2]],
                        "mark": mark(rgb), "truth": truth_of(wg, truth), "plot": plot_of(plot),
                        "first": first_pass(ta, rgb), "hz": hz_of(hz), "db": db_of(db), "read": read_of(r)})
            print(name, rgb.shape, "grid" if plot["ok"] else plot["why"], flush=True)
    finally:
        ta.read_strip, ta.DRAWN = real_strip, real_drawn
    return out


def not_a_graph():
    """The text-only page of test_not_a_graph (Qt draws it with Arial), and the plot it gives."""
    from PySide6.QtGui import QColor, QFont, QImage, QPainter
    img = QImage(600, 400, QImage.Format_RGB888)
    img.fill(QColor("white"))
    p = QPainter(img)
    p.setFont(QFont("Arial", 14))
    for i in range(12):
        p.drawText(20, 30 + i * 30, "This is a page of text with no graph in it, line %d of 12." % (i + 1))
    p.end()
    return img


class Rust:
    """The tracer's drawn numbers through its drawn_numbers example (one process), each drawn once: trace_digits.number's
    form (1 - gray / 255 in float32, gray = 255 - ink)."""

    def __init__(self):
        if not os.path.isfile(EXE):
            raise SystemExit(f"{EXE} is missing: run cargo build -p tracer --release --example drawn_numbers in rust\\")
        fonts = os.path.join(os.environ.get("WINDIR", r"C:\Windows"), "Fonts")
        self.p = subprocess.Popen([EXE, fonts], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  creationflags=NO_WINDOW)
        self.memo = {}

    def number(self, text, font, px):
        key = (text, font, int(px))
        if key not in self.memo:
            self.p.stdin.write(f"{text}\t{font}\t{int(px)}\n".encode())
            self.p.stdin.flush()
            h, w = map(int, self.p.stdout.readline().split())
            ink = np.frombuffer(self.p.stdout.read(h * w), np.uint8).reshape(h, w)
            self.memo[key] = 1 - (255 - ink).astype(np.float32) / 255 if h else None
        return self.memo[key]

    def close(self):
        self.p.stdin.close()
        self.p.wait(10)


def drawn(ta, wg, cases):
    """read_db with fontdue's numbers and DRAWN on, the dB labels left out of the true words (only the frequency
    labels are read), on the look-alikes of DRAWN_CASES."""
    by_name = {c["name"]: c for c in cases}
    rust = Rust()
    real = ta.read_strip, ta.DRAWN, ta.draw_number
    out = []
    try:
        ta.draw_number = rust.number
        for name in DRAWN_CASES:
            if name not in by_name:
                continue
            kw, jpeg = next((k, j) for n, _c, k, j in CASES if n == name)
            img, truth = wg.website_graph(**kw)
            rgb = wg.as_rgb(img, jpeg)
            plot = ta.find_plot(rgb)
            hz = [w for w in truth["words"] if w["y0"] > truth["plot"]["y1"]]
            ta.read_strip = wg.truth_reader(dict(truth, words=hz))
            ta.DRAWN = real[1]
            db = ta.read_db(rgb, NO_WORDS, plot)
            ta.DRAWN = None
            out.append({"name": name, "db": db_of(db)})
            print("drawn", name, db and db.get("drawn"), flush=True)
    finally:
        ta.read_strip, ta.DRAWN, ta.draw_number = real
        rust.close()
    return out


# ---------------------------------------------------------------- the sample graph with Windows' text reader

def strip_of(region, k, gray, copies, picture, words):
    return {"region": fulls(region), "k": full(k), "gray": gray if isinstance(gray, str) else bool(gray),
            "copies": int(copies), "picture": picture, "words": [word(w) for w in words]}


def sample_strips(ta, tc, ocr, rgb):
    """The automatic read of the sample graph with Windows' reader (drawn_labels off): each read_strip call (the
    reader's words in the enlarged picture's pixels), and read_hz, read_db and the checks; then read_strip's
    treatments on the sample's own labels (as spikes\\S4-ocr\\record_reads.py's treatments())."""
    real_strip, real_drawn = ta.read_strip, ta.DRAWN
    strips, done = [], set()

    def read_strip(rgb_, ocr_words, x0, y0, x1, y1, k, gray, copies=1):
        seen = {}

        def words(a):
            seen["mark"] = mark(a)
            got = ocr_words(a)
            seen["words"] = got
            return got
        out = real_strip(rgb_, words, x0, y0, x1, y1, k, gray, copies)
        key = (float(x0), float(y0), float(x1), float(y1), float(k), str(gray), int(copies))
        if key not in done and "mark" in seen:
            done.add(key)
            strips.append(strip_of((x0, y0, x1, y1), k, gray, copies, seen["mark"], seen["words"]))
        return out
    memo = {}

    def reader(a):
        key = (a.shape, hash(a.tobytes()))
        if key not in memo:
            memo[key] = ocr.words(a)
        return [dict(w) for w in memo[key]]
    try:
        ta.DRAWN = None
        ta.read_strip = read_strip
        plot = ta.find_plot(rgb)
        hz = ta.read_hz(rgb, reader, plot)
        db = ta.read_db(rgb, reader, plot)
        r = tc.auto_read(rgb, reader, False, "Sample IEM")
    finally:
        ta.read_strip, ta.DRAWN = real_strip, real_drawn
    t = tc.Tracer()
    t.load(rgb, "Sample IEM", False)
    box = t.box
    f = 600.0 / max(ta.SMALL_GRID, box["x1"] - box["x0"])
    treated = []

    def one(region, k, gray, copies=1):
        seen = {}

        def words(a):
            seen["mark"] = mark(a)
            seen["words"] = reader(a)
            return seen["words"]
        k = max(1.0, k)
        ta.read_strip(rgb, words, *region, k, gray, copies)
        treated.append(strip_of(region, k, gray, copies, seen.get("mark"), seen.get("words", [])))
    first = strips[0]["region"]
    for k, gray in ta.TREATMENTS:
        one(first, k * f, gray)
    for k, gray in ta.TREATMENTS:
        one([1.0, box["y0"], box["x0"] - 2, box["y1"]], k * f, gray)
    gap = (box["y1"] - box["y0"]) / 10  # (the dB lines every 5 dB, 90 to 40)
    for row in (box["y0"], box["y0"] + 6 * gap):
        for k, gray in ta.LABEL_TREATMENTS + ta.SHARP_TREATMENTS:
            one([1.0, row - 0.5 * gap, box["x0"] - 2, row + 0.5 * gap], k * f, gray, ta.LABEL_COPIES)
    print("sample:", len(strips), "parts read,", len(treated), "treated", flush=True)
    return {"mark": mark(rgb), "plot": plot_of(plot), "strips": strips, "hz": hz_of(hz), "db": db_of(db),
            "read": read_of(r), "treated": treated}


# ---------------------------------------------------------------- SciPy's and NumPy's routines

def seeded(rnd, shape, lo=0.0, hi=255.0, grid=None):
    a = np.array([rnd.uniform(lo, hi) for _ in range(int(np.prod(shape)))], np.float32).reshape(shape)
    if grid:
        a = np.round(a / grid) * grid  # (whole levels: ties in the medians)
    return a.astype(np.float32)


def routines(rnd):
    from scipy import ndimage
    from scipy.ndimage import _filters
    out = {"gauss_3": hexed(_filters._gaussian_kernel1d(3, 0, 12)[::-1], "<f8")}
    zooms = []
    for h, w, k in ((4, 9, 2.4), (5, 7, 3.6), (8, 8, 4.0), (6, 13, 2.25), (12, 5, 1.5), (3, 20, 3.3), (6, 11, 4.8),
                    (2, 10, 6.0), (1, 12, 3.0), (7, 7, 1.0), (10, 21, 2.6), (5, 8, 0.7)):
        a = seeded(rnd, (h, w), grid=1.0 if h % 2 else None)
        z = ndimage.zoom(a, k, order=3)
        sf = ndimage.spline_filter(a, 3, output=np.float64, mode="constant")
        zooms.append({"h": h, "w": w, "k": full(k), "input": hexed(a, "<f4"), "spline": hexed(sf, "<f8"),
                      "shape": list(z.shape), "output": hexed(z, "<f4")})
    out["zoom"] = zooms
    gauss = []
    for h, w in ((5, 7), (10, 30), (40, 13), (30, 30), (3, 50)):
        a = seeded(rnd, (h, w))
        gauss.append({"h": h, "w": w, "input": hexed(a, "<f4"), "output": hexed(ndimage.gaussian_filter(a, 3), "<f4")})
    out["gaussian"] = gauss
    uni = []
    for h, w in ((30, 5), (8, 3), (100, 2), (21, 4), (60, 7)):
        a = seeded(rnd, (h, w), -20.0, 20.0)
        uni.append({"h": h, "w": w, "input": hexed(a, "<f4"),
                    "output": hexed(ndimage.uniform_filter1d(a, 21, axis=0, mode="nearest"), "<f4")})
    out["uniform"] = uni
    med = []
    for n in (15, 16, 20, 31, 40, 200):
        a = seeded(rnd, (n,), -5.0, 5.0, grid=0.5 if n % 2 else None)
        med.append({"n": n, "input": hexed(a, "<f4"),
                    "output": hexed(ndimage.median_filter(a, 31, mode="nearest"), "<f4")})
    out["median_filter"] = med
    stats = []
    for n in (1, 2, 3, 4, 7, 8, 9, 20, 199, 200, 1000, 1001):
        a = seeded(rnd, (n,), 0.0, 100.0, grid=1.0 if n % 3 == 0 else None)
        stats.append({"n": n, "input": hexed(a, "<f4"), "median": hexed(np.median(a), "<f4"),
                      "percentile": full(float(np.percentile(a, 99.5)))})
    out["stats"] = stats
    return out


# ---------------------------------------------------------------- the grid's and the labels' functions

def grid_functions(ta, rnd):
    ticks = [100 + 300 * float(v) for v in ta.LOGT]
    fits = []
    for _ in range(50):
        b = rnd.uniform(100, 600)
        a = rnd.uniform(-20, 300)
        xs = [a + b * float(v) + rnd.choice([0, 0, 0.3, 1.0, 2.0]) * rnd.uniform(-1, 1) for v in ta.LOGT]
        if rnd.random() < 0.3:
            xs = xs[1:-1]
        for _ in range(rnd.randint(0, 6)):
            xs.pop(rnd.randrange(len(xs)))
        for _ in range(rnd.randint(0, 4)):
            xs.append(rnd.uniform(a - 50, a + 3 * b + 50))
        ends = rnd.choice([ta.ALL_ENDS, ta.FAINT_ENDS])
        least, extra = rnd.choice([(15, None), (ta.FEW_TICKS, 0), (15, 2)])
        span = rnd.choice([0.3, 0.6]) * (3 * b + 100)
        fit = ta.tick_fit(xs, span, ends, least, extra)
        few = ta.few_lines(fit, xs) if fit else None
        fits.append({"xs": fulls(xs), "min_span": full(span), "ends": [list(e) for e in ends], "least": least,
                     "extra": extra, "fit": fit_of(fit), "few": few})
    rows = []
    for _ in range(40):
        gap = rnd.uniform(20, 60)
        n = rnd.randint(2, 10)
        py = [(50 + gap * j + rnd.uniform(-0.8, 0.8), rnd.uniform(3, 20)) for j in range(n)]
        for _ in range(rnd.randint(0, 3)):
            py.append((rnd.uniform(40, 50 + gap * n), rnd.uniform(1, 25)))
        if rnd.random() < 0.3:
            py.append((py[0][0] + rnd.uniform(0.5, 2.5), py[0][1] * rnd.uniform(0.7, 1.0)))
        rows.append({"py": [fulls(q) for q in py], "rows": [fulls(q) for q in ta.uniform_rows(py)]})
    heavy, narrow = [], []
    for _ in range(20):
        b = rnd.uniform(200, 500)
        px = [(100 + b * float(v) + rnd.uniform(-2.5, 2.5), rnd.uniform(2, 100)) for v in ta.LOGT]
        fit = ta.tick_fit([q[0] for q in px], 300)
        if fit:
            heavy.append({"px": [fulls(q) for q in px], "fit": fit_of(fit), "heavy": fit_of(ta.heavy_fit(fit, px))})
        p = np.zeros(int(100 + 3 * b + 40), np.float32)
        for x, h in px:
            p[int(round(x))] = h
            p[int(round(x)) + rnd.choice([-1, 1])] = h * rnd.uniform(0.2, 0.9)
        if fit:
            bad = dict(fit, err=rnd.uniform(1.0, 4.0))
            # (the profile as its values that aren't 0: [place, value])
            narrow.append({"n": len(p), "p": [[int(i), full(p[i])] for i in np.flatnonzero(p)], "thr": 1.0,
                           "fit": fit_of(bad), "narrow": fit_of(ta.narrow_err(bad, p, 1.0))})
    return {"ticks": fulls(ticks), "logt": hexed(ta.LOGT, "<f8"), "tick_fit": fits, "uniform_rows": rows,
            "heavy_fit": heavy, "narrow_err": narrow}


def label_functions(ta, rnd):
    texts = ["1.5k", "4o", "2oHt", "1ok", "Hz", "2e", "20", "20Hz", "20kHz", "0", "o", "1OOk", "2O0H2", "5ookHz",
             "15k", "1.5", "lk", "|5k", "BO", "x", "20 Hz", "2kH", "200HZ", "12Hz", "3OOo", "", "k", "1k5"]
    loose = {"hz": [[s, *(lambda r: [full(r[0]) if r[0] is not None else None, r[1]])(ta.hz_loose(s))] for s in texts],
             "db": [[s, full(ta.db_loose(s)) if ta.db_loose(s) is not None else None]
                    for s in texts + ["65", "SS", "oos", "-1O", "\u22125", "4O dB", "8B", "Q"]]}
    votes = []
    for _ in range(40):
        a, b = rnd.uniform(0, 200), rnd.uniform(150, 600)
        seen = {}
        for j, f in enumerate(ta.TICKS):
            if rnd.random() < 0.5:
                continue
            shift = rnd.choice([0, 0, 0, 0, 1, -3]) if f >= 1000 else rnd.choice([0, 0, 0, 1, -1])
            v = f * 10.0 ** shift if rnd.random() < 0.9 else f * rnd.uniform(0.5, 3)
            x = a + b * math.log10(f / 20) + rnd.uniform(-1, 1) * rnd.choice([0.5, 2, 8, 40])
            seen[(j, v)] = {"v": v, "x": x, "n": rnd.randint(1, 3), "w": {"text": str(len(seen))},
                            "strict": rnd.random() < 0.8}
        g = ta.votes(seen, a, b)
        order = list(seen.values())
        votes.append({"a": full(a), "b": full(b), "seen": [{"v": full(q["v"]), "x": full(q["x"]), "n": q["n"],
                                                             "strict": q["strict"]} for q in order],
                      "shift": g["shift"], "agree": fulls(g["agree"]), "against": int(g["against"]),
                      "words": [int(q["w"]["text"]) for q in g["words"]],
                      "other": [int(q["w"]["text"]) for q in g["other"]]})
    fits = []
    for _ in range(60):
        gap = rnd.choice([30.0, 40.0, 45.5])
        step = rnd.choice([-5, -10, -2.5])
        top = rnd.choice([80, 90, 100, 60])
        cands = []
        for r in range(rnd.randint(1, 9)):
            for _ in range(rnd.choice([1, 1, 1, 2])):
                v = top + step * r
                if rnd.random() < 0.2:
                    v += rnd.choice([10, -5, 60, 2.5, 1])
                cands.append({"p": 100 + gap * r + rnd.uniform(-0.4, 0.4), "v": float(v),
                              "w": {"text": str(len(cands))}, "strict": rnd.random() < 0.8, "n": rnd.randint(1, 3)})
        got = ta.db_fit(cands, gap)
        index = lambda q: int(q["w"]["text"])
        fits.append({"gap": full(gap), "cands": [{"p": full(q["p"]), "v": full(q["v"]), "strict": q["strict"],
                                                  "n": q["n"]} for q in cands],
                     "pairs": [index(q) for q in got["pairs"]], "step": full(got.get("step")),
                     "against": int(got["against"]), "k": full(got.get("k")), "v0": full(got.get("v0")),
                     "rows": int(got["rows"]), "single": None if got.get("single") is None else index(got["single"]),
                     "wrong": [index(q) for q in got["wrong"]]})
    return {"loose": loose, "votes": votes, "db_fit": fits}


def main():
    from fixtures_common import app_copy, from_copy, write_fixture
    from record_tracer_pictures import qt_session
    # (the look-alikes are drawn in Consolas, the text page in Arial: Qt's offscreen platform has no fonts of its
    # own, so it takes Windows' folder, read only, as the tests do)
    os.environ["QT_QPA_FONTDIR"] = os.path.join(os.environ.get("WINDIR", r"C:\\Windows"), "Fonts")
    qt_session()  # (Qt first, then the text reader: the other order crashed Python)
    with app_copy() as app:
        from ui import ocr, trace_auto as ta, trace_core as tc, trace_window as tw
        from_copy(app, ta, tc, tw, ocr)
        try:
            ocr._get_engine()
        except ocr.Unavailable as e:
            raise SystemExit(f"Windows' text reader is needed to record the sample graph's reads: {e}") from None
        from fixtures_common import _load
        wg = _load("website_graph_of_python_final", os.path.join(app.source, "tests", "helpers", "website_graph.py"))
        rnd = random.Random(SEED)
        import PySide6
        import scipy
        from PySide6.QtGui import QImage
        img, _truth = tw.sample_image()
        sample = tw.rgb_of(img)
        on_disk = tw.rgb_of(QImage(os.path.join(FIXTURES, "sample-sample.png")))
        if not np.array_equal(sample, on_disk):
            raise SystemExit("the sample graph drawn here differs from tests\\fixtures\\sample-sample.png: nothing "
                             "recorded (record_tracer_fixtures.py first)")
        core = look_alikes(ta, tc, wg, True)
        local = look_alikes(ta, tc, wg, False)
        text = tw.rgb_of(not_a_graph())
        save_png(text, os.path.join(CORE, "text-only.png"))
        data = {"about": {"pyside6": PySide6.__version__, "numpy": np.__version__, "scipy": scipy.__version__},
                "cases": core,
                "text_only": {"file": "text-only.png", "mark": mark(text), "plot": plot_of(ta.find_plot(text))},
                "drawn": drawn(ta, wg, core),
                "sample": sample_strips(ta, tc, ocr, sample),
                "routines": routines(rnd), "grid": grid_functions(ta, rnd), "labels": label_functions(ta, rnd)}
        write_fixture(os.path.join(CORE, "auto.json"), data)
        write_fixture(os.path.join(LOCAL, "local.json"), {"cases": local, "drawn": drawn(ta, wg, local)})


if __name__ == "__main__":
    main()
