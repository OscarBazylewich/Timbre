"""The fixtures of rust\\tracer's axes, labels and values (tests\\fixtures\\core.json and the sample graph's forms as
PNG), recorded from python-final's own trace_core in a copy of it (fixtures_common.py), in a process with no window
(Qt's offscreen platform). The pictures' own fixtures are record_tracer_pictures.py's.

    PY = "<main folder>\\.venv\\Scripts\\python.exe" -X utf8
    PY rust\\tools\\record_tracer_fixtures.py        about 20 s; needs Windows' text reader (an English OCR language)

What it records:
- the sample graph (trace_window.sample_image, then rgb_of) and its forms, made as the benchmark of 2026-10-12 makes
  them (.claude\\notes\\benchmarks\\scripts\\2026-10-12\\trace_test.py, whose own path points at an older folder:
  its recipe is here): shrunk to 60 %, a JPEG of quality 50, both, blurred, enlarged 1.8 times, a JPEG of quality 75
  and shrunk to 75 %; each saved as the RGB picture the tracer gets (PNG, lossless), so the JPEG decoding and Qt's
  scale stay out of the comparison;
- for each form: the state Tracer.load leaves (background, grid lines, frame, calibration lines, the grid's
  frequencies and note, the colour noise, the default values and how each was set), the calibration at fixed points
  once the dB values are typed, and the label read with Windows' own text reader: each part given to the reader (its
  place, its enlargement, the size and CRC-32 of the enlarged picture) with the words it gave, what read_labels made
  of them, and what use_labels did;
- the functions on recorded inputs: the frequency axis (freq_values, sequence_axis, uniform_axis on line lists),
  nice_log, Piecewise, the numbers' words (_js_round, _round_3_digits at their halves, fmt_hz, fmt_db, sentences), the
  labels' numbers (db_num, hz_num), join_words, pairs_on_one_line, db_pairs, hz_pairs, SciPy's ndimage.zoom of order
  1 on small pictures, NumPy's sums;
- the Tracer on hostile pictures (1 pixel, a row, a column, all white, noise, none), lines moved and snapped, and
  the default values and their marks (fit_settings, mark_your_value, make_auto, take);
- the sample graph's label read taken by a tracer whose dB or Hz values were typed, or whose red or blue line was
  dragged, while it read;
- the arrow keys on a selected red or blue line, through 1.7.17's own TraceWindow.keyPressEvent with a stand-in
  for the window (as record_tracer_pictures.py calls open_file).
Numbers keep every digit (the Rust checks compare them bit for bit); NaN is the word "NaN".
"""
import math
import os
import random
import sys
import zlib

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
OUT = os.path.join(ROOT, "rust", "tracer", "tests", "fixtures")
SEED = 20261220

sys.path.insert(0, HERE)


def full(x):
    """A number with every digit (NaN and the infinities as words)."""
    from fixtures_common import num
    return num(x, None)


def fulls(xs):
    return [full(x) for x in xs]


def word(w):
    return {"text": w["text"], "x0": full(w["x0"]), "y0": full(w["y0"]), "x1": full(w["x1"]), "y1": full(w["y1"])}


def pairs_of(ps):
    return None if ps is None else [{"p": full(p["p"]), "v": full(p["v"]), "w": word(p["w"])} for p in ps]


def lines_of(ls):
    return [[full(l["pos"]), int(l["a"]), int(l["b"])] for l in ls]


def state(t):
    """What a Tracer holds, as the Rust checks compare it."""
    v = t.v
    ta = t.ta
    return {
        "W": t.W, "H": t.H, "bg": [int(c) for c in t.bg],
        "h_lines": lines_of(t.h_lines), "v_lines": lines_of(t.v_lines),
        "grid_x": [[full(g["p"]), full(g["v"])] for g in t.grid_x],
        "box": None if t.box is None else [int(t.box[k]) for k in ("x0", "x1", "y0", "y1")],
        "cal": [full(t.cal[k]) for k in ("y1", "y2", "x1", "x2")],
        "v": {"d1": v["d1"], "d2": v["d2"], "f1": v["f1"], "f2": v["f2"], "tol": int(v["tol"]), "ppo": int(v["ppo"]),
              "fmin": str(v["fmin"]), "fmax": str(v["fmax"]), "dashed": bool(v["dashed"]), "snap": bool(v["snap"]),
              "every": bool(v["every"]), "name": v["name"]},
        "ta": {"enabled": bool(ta["enabled"]), "manual": sorted(ta["manual"]), "noise": full(ta["noise"]),
               "jpeg": bool(ta["jpeg"]), "px_oct": full(ta["px_oct"]), "dashed_found": bool(ta["dashed_found"]),
               "notes": {k: ta["notes"][k] for k in sorted(ta["notes"])},
               "auto": {k: int(ta["auto"][k]) for k in sorted(ta["auto"])}},
        "axis_note": t.axis_note, "detect_note": t.detect_note, "src_name": t.src_name,
        "label_words": [word(w) for w in t.label_words],
        "curves": [[c["label"], len(c["ys"])] for c in t.curves], "cur": t.cur,
        "typed": [t.typed["d"], t.typed["f"]], "moved": [t.moved["d"], t.moved["f"]],
        "dbg_sum": None if t.dbg is None else int(t.dbg.sum()),
    }


def calib_at(t):
    """The calibration at fixed places: Hz at 9 columns, the column of 7 frequencies, dB at 9 rows (None: no
    calibration)."""
    k = t.calib()
    if k is None:
        return None
    xs = [t.W * i / 8 for i in range(9)]
    ys = [t.H * i / 8 for i in range(9)]
    return {"hz_at": fulls(k.hz_at(x) for x in xs), "x_at": fulls(k.x_at(f) for f in (20, 50, 100, 1000, 2000, 9876,
                                                                                         20000)),
            "db_at": fulls(k.db_at(y) for y in ys)}


# ---------------------------------------------------------------- the sample graph and its forms

def forms(tw):
    """[(name, QImage, jpeg)]: the sample graph and its forms, as trace_test.py makes them."""
    from PySide6.QtCore import QBuffer, QIODevice, Qt
    from PySide6.QtGui import QImage
    img, _truth = tw.sample_image()

    def jpeg(q, quality):
        buf = QBuffer()
        buf.open(QIODevice.WriteOnly)
        q.save(buf, "JPG", quality)
        out = QImage()
        out.loadFromData(bytes(buf.data()), "JPG")
        return out

    def blur(q):
        a = tw.rgb_of(q).astype(float)
        k = np.ones(3) / 3
        for ax in (0, 1):
            a = np.apply_along_axis(lambda m: np.convolve(m, k, mode="same"), ax, a)
        a = np.clip(a, 0, 255).astype(np.uint8)
        h, w = a.shape[:2]
        return QImage(a.tobytes(), w, h, 3 * w, QImage.Format_RGB888).copy()

    def scaled(q, f):
        return q.scaled(int(q.width() * f), int(q.height() * f), Qt.IgnoreAspectRatio, Qt.SmoothTransformation)
    return [("sample", img, False), ("shrunk-60", scaled(img, 0.6), False), ("jpeg-50", jpeg(img, 50), True),
            ("shrunk-60-jpeg-50", jpeg(scaled(img, 0.6), 50), True), ("blurred", blur(img), False),
            ("enlarged-1.8", scaled(img, 1.8), False), ("jpeg-75", jpeg(img, 75), True),
            ("shrunk-75", scaled(img, 0.75), False)]


def save_png(rgb, path):
    """An RGB array saved as an 8-bit RGB PNG by Qt's writer, at its smallest (lossless)."""
    from PySide6.QtGui import QImage
    h, w = rgb.shape[:2]
    data = np.ascontiguousarray(rgb, np.uint8).tobytes()
    img = QImage(data, w, h, 3 * w, QImage.Format_RGB888)
    if not img.save(path + ".tmp", "PNG", 0):
        raise SystemExit(f"could not write {path}")
    os.replace(path + ".tmp", path)


def read_and_record(tc, t, ocr_words):
    """t.read_labels with ocr_words, each part given to the reader recorded: [{region, scale, k, shape, crc, words}]
    (the words in the enlarged part's pixels), and the answer."""
    calls = []
    real = tc.Tracer.read_region

    def recording(self, words_of, x0, y0, x1, y1, scale):
        cx0, cy0 = max(0, math.floor(x0)), max(0, math.floor(y0))
        cx1, cy1 = min(self.W, math.ceil(x1)), min(self.H, math.ceil(y1))

        def words(big):
            got = words_of(big)
            side = max(cx1 - cx0, cy1 - cy0)
            k = tc.OCR_SIDE / side if side > tc.OCR_SIDE else max(1.0, min(scale, 4000 / side))
            calls.append({"region": [cx0, cy0, cx1, cy1], "scale": full(scale), "k": full(k),
                          "shape": [int(big.shape[0]), int(big.shape[1])],
                          "crc": zlib.crc32(np.ascontiguousarray(big, np.uint8).tobytes()),
                          "words": [word(w) for w in got]})
            return got
        return real(self, words, x0, y0, x1, y1, scale)
    tc.Tracer.read_region = recording
    try:
        res = t.read_labels(ocr_words)
    finally:
        tc.Tracer.read_region = real
    return calls, res


def pictures(tc, tw, ocr):
    """The recorded forms, and the sample graph's picture with its label read's answer (for marked_reads)."""
    out, sample = [], None
    for name, q, jpeg in forms(tw):
        rgb = tw.rgb_of(q)
        file = f"sample-{name}.png"
        save_png(rgb, os.path.join(OUT, file))
        t = tc.Tracer()
        note = t.load(rgb, "Sample IEM", jpeg)
        loaded = state(t)
        # (the label read as the window starts it: its token, then read_labels and use_labels)
        before = t.detect_note
        t.moved = {"d": False, "f": False}
        t.label_token += 1
        calls, res = read_and_record(tc, t, ocr.words)
        said = t.use_labels(res, before)
        read = state(t)
        # (the dB values typed where the read gave none: the calibration and the defaults with all 4 values)
        typed = tc.Tracer()
        typed.load(rgb, "Sample IEM", jpeg)
        typed.v.update(d1="90", d2="40")
        typed.typed["d"] = True
        typed.fit_settings()
        out.append({"name": name, "file": file, "jpeg": jpeg, "note": note, "loaded": loaded,
                    "reads": calls, "res": {"token": res["token"] - t.label_token, "hz": pairs_of(res["hz"]),
                                            "db": pairs_of(res["db"])},
                    "said": said, "read": read, "read_calib": calib_at(t),
                    "typed": state(typed), "typed_calib": calib_at(typed)})
        if sample is None:
            sample = (rgb, res)
        print(name, rgb.shape, len(calls), "reads;", said, flush=True)
    return out, sample


def marked_reads(tc, sample):
    """The sample graph's label read (its answer as pictures() read it) taken by a tracer whose dB or Hz values were
    typed while it read (value_typed's part of the tracer: the value, its mark, the defaults fitted), or whose red or
    blue line was dragged while it read (move_line, then the defaults fitted at the release)."""
    rgb, res = sample
    users = {"dB typed": [("d1", "80"), ("d2", "30")], "Hz typed": [("f1", "25"), ("f2", "16000")],
             "a red line dragged": ("y1", 150.0), "a blue line dragged": ("x2", 900.0)}
    out = []
    for name, what in users.items():
        t = tc.Tracer()
        t.load(rgb, "Sample IEM")
        before = t.detect_note
        t.moved = {"d": False, "f": False}  # (the window's read_labels as it starts)
        t.label_token += 1
        if name.endswith("typed"):
            for key, text in what:
                t.v[key] = text
                t.typed[key[0]] = True
                t.fit_settings()
        else:
            t.move_line(*what)
            t.fit_settings()
        said = t.use_labels(dict(res, token=t.label_token), before)
        out.append({"name": name, "said": said, "state": state(t), "calib": calib_at(t)})
    return out


class KeyWindow:
    """What TraceWindow.keyPressEvent uses of the window for an arrow key on a selected line: the stage (its selected
    line and zoom), the tracer, whether a read or a load runs, show_tab, and fit_and_show (TraceWindow's own:
    fit_settings, then the window's redraws, none here)."""

    def __init__(self, tw, t, line, zoom):
        from types import SimpleNamespace
        self.tw, self.t = tw, t
        self.stage = SimpleNamespace(sel_line=line, view={"s": zoom}, space=False)
        self.reading_graph = self.loading = False
        self.tabs = []

    def show_tab(self, i):
        self.tabs.append(i)

    def fit_and_show(self):
        self.tw.TraceWindow.fit_and_show(self)

    def show_values(self):
        pass

    def render_auto_settings(self):
        pass

    def update_ui(self):
        pass


def arrows(tc, tw):
    """The arrow keys on a selected red or blue line of the sample graph (its dB values given), through 1.7.17's own
    TraceWindow.keyPressEvent: each case its line, its keys (with Shift or not), the stage's zoom (screen pixels a
    picture pixel) and Align with grid lines and Follow all grid lines; the tabs shown, the state and the calibration
    after. The blue lines start on the 20 Hz and 20 kHz grid lines (96 and 1160), the red ones on +90 and +40 dB (76
    and 636); the 30 Hz grid line is at 158."""
    from PySide6.QtCore import QEvent, Qt
    from PySide6.QtGui import QKeyEvent
    img, _truth = tw.sample_image()
    rgb = tw.rgb_of(img)
    keys = {"up": Qt.Key_Up, "down": Qt.Key_Down, "left": Qt.Key_Left, "right": Qt.Key_Right}
    cases = [("x1", [("right", False)], 1.0, True, True), ("x1", [("right", True)], 1.0, True, True),
             ("x1", [("left", False)], 4.0, True, True), ("x1", [("left", True)], 2.5, True, True),
             ("x2", [("right", True)] * 6, 0.5, True, True), ("x2", [("left", False)], 1.0, False, False),
             ("y1", [("up", False)], 1.0, True, True), ("y2", [("down", True)], 3.0, True, True),
             ("y1", [("up", True)] * 8, 1.0, True, True), ("y1", [("left", False), ("right", True)], 1.0, True, True),
             ("x2", [("up", True), ("down", False)], 1.0, True, True),
             ("x1", [("right", True)] * 6 + [("right", False)] * 2, 1.0, True, True),
             ("y2", [("up", False), ("up", False), ("down", True)], 1.5, True, False)]
    out = []
    for line, presses, zoom, snap, every in cases:
        t = tc.Tracer()
        t.load(rgb, "Sample IEM")
        t.v.update(d1="90", d2="40", snap=snap, every=every)
        t.fit_settings()
        win = KeyWindow(tw, t, line, zoom)
        tabs = []
        for key, shift in presses:
            win.tabs = []
            tw.TraceWindow.keyPressEvent(win, QKeyEvent(QEvent.KeyPress, keys[key],
                                                        Qt.ShiftModifier if shift else Qt.NoModifier))
            tabs.append(win.tabs)
        out.append({"line": line, "keys": [[k, s] for k, s in presses], "zoom": full(zoom), "snap": snap,
                    "every": every, "tabs": tabs, "state": state(t), "calib": calib_at(t)})
    return out


# ---------------------------------------------------------------- the functions on recorded inputs

def axis_lists(rnd):
    """Lists of grid line positions: log patterns drawn evenly and unevenly, 1-2-5 patterns, offsets, noise, a few
    lines, odd ones."""
    lists = [[0, 10, 20, 30, 40, 50, 60, 70, 80, 90, 100, 110, 400, 410, 420], [], [5.0], [1, 2, 3], [0, 1, 2, 3, 4, 5],
             [10, 20, 40, 80, 160, 320, 640], [0, 0, 0, 0, 0, 0, 0]]
    for _ in range(60):
        dec = rnd.uniform(80, 500)
        x0 = rnd.uniform(-50, 300)
        first = rnd.choice([1, 2, 5, 10, 20, 50])
        pattern = rnd.choice([[1, 2, 3, 4, 5, 6, 7, 8, 9], [1, 2, 5], [1, 2, 4, 6, 8], [1, 3], [1, 2, 3, 5, 7]])
        vals = [m * 10 ** e for e in range(-1, 5) for m in pattern]
        vals = [v for v in vals if first <= v <= first * 10 ** rnd.randint(2, 4)]
        xs = [x0 + math.log10(v / first) * dec for v in vals]
        noise = rnd.choice([0, 0, 0.3, 1.0, 2.5])
        xs = sorted(x + rnd.uniform(-noise, noise) for x in xs)
        if rnd.random() < 0.3 and len(xs) > 6:  # (a few lines missing)
            for _ in range(rnd.randint(1, 3)):
                xs.pop(rnd.randrange(1, len(xs) - 1))
        if rnd.random() < 0.2:  # (drawn unevenly: each decade its own length)
            xs = [x * (1 + 0.1 * math.sin(x / 50)) for x in xs]
        lists.append([round(x, rnd.choice([0, 1, 3])) for x in xs])
    return lists


def number_cases():
    halves = [0.5, 1.5, 2.5, -0.5, -1.5, -2.5, 1e15 + 0.5, 3.4999999999999996, 0.49999999999999994, 1234.5, -0.0]
    threes = [0, 1, 1.005, 1.115, 1.125, 2.675, 20, 999.5, 9995, 9994.9999, 12345, 0.0001234, 1e-7, 1e21, 123456789,
              -2.345, 20000, 19999.999, 31.25, 1000, 1e300, float("inf"), float("nan")]
    hz = [1, 19.95, 20, 99.95, 999.4, 999.5, 1000, 1499, 1500, 1250, 10000, 12345, 20000, 99999, 1e6, 0.5]
    db = [5, -10, 0, -0.0, 90, 2.5, 1e-5, 123456789, -1e20, 0.1]
    sentences = [[], ["a"], ["a", "b"], ["No grid found", "Copy a new graph image."], ["a.", "b"], ["a…", "b", ""],
                 ["", "", "x"], ["a?", "b!"], ["Axes: 20 Hz to 20 kHz", "Reading axis labels…"]]
    return halves, threes, hz, db, sentences


def label_texts():
    return ["-10", "+5", "\u221210 dB", "\u201310", "\u201410dB", "85dB", "85 dB", "90", "9" * 6, "9" * 7, "9" * 300,
            "9" * 400, "1.5", "1.123456", "1.1234567", "+-5", "--5", "5.", ".5", "", "dB", "-0", "\u0661\u0665",
            "\uff13\uff10", "12DB", "12db", "12b", "12Bd", "1e3", "1_000", " 5", "5 ", "5\n", "inf", "nan", "20", "1k",
            "1.5kHz", "1.5 kHz", "20Hz", "20hz", "20HZ", "2K", "100k", "1000000", "1234567", "9" * 300 + "k", "0",
            "0.0k", "k", "Hz", "20 Hz", "\u0662\u0660k", "1.5khz", "1.5KHZ", "3.33333k"]


def word_lists(rnd):
    """Words as a text reader gives them: pieces of one label side by side, labels in rows and columns."""
    lists = []
    for _ in range(25):
        ws = []
        for _ in range(rnd.randint(0, 9)):
            x, y, h = rnd.uniform(0, 300), rnd.uniform(0, 200), rnd.uniform(8, 20)
            text = rnd.choice(["-", "10", "+", "5", "dB", "1", "k", "20", "Hz", "0", "-10", "80"])
            ws.append({"text": text, "x0": x, "y0": y, "x1": x + rnd.uniform(4, 30), "y1": y + h})
            if rnd.random() < 0.5:  # (a piece right after it)
                x2 = ws[-1]["x1"] + rnd.uniform(-2, h)
                ws.append({"text": rnd.choice(["0", "5", "dB", "k"]), "x0": x2, "y0": y + rnd.uniform(-3, 3),
                           "x1": x2 + rnd.uniform(4, 20), "y1": y + h + rnd.uniform(-3, 3)})
        lists.append(ws)
    return lists


def pair_lists(rnd):
    lists = [[], [{"p": 1, "v": 1}], [{"p": 1, "v": 1}, {"p": 1, "v": 2}], [{"p": 1, "v": 5}, {"p": 2, "v": 5}]]
    for _ in range(30):
        n = rnd.randint(2, 8)
        k, b = rnd.choice([-5, -2.5, 1, 10]) / rnd.choice([10, 37, 50]), rnd.uniform(-20, 90)
        ps = []
        for i in range(n):
            p = rnd.choice([i * 40.0, i * 40.0 + rnd.uniform(-1, 1), rnd.uniform(0, 400)])
            v = round(b + k * p, rnd.choice([0, 1])) if rnd.random() < 0.8 else rnd.uniform(-50, 120)
            ps.append({"p": p, "v": v})
        if rnd.random() < 0.2:
            ps.append(dict(ps[0]))
        lists.append(ps)
    return [[dict(p, w={"text": str(i), "x0": 0, "y0": 0, "x1": 1, "y1": 1}) for i, p in enumerate(ps)] for ps in lists]


def label_word_sets(rnd, t):
    """Words around the sample graph's plot (as a reader might give them, some off, some not numbers) for db_pairs
    and hz_pairs with the sample's grid lines."""
    box = t.box
    sets = []
    for _ in range(25):
        ws = []
        for l in t.h_lines:
            if rnd.random() < 0.7:
                v = rnd.choice([90 - 5 * t.h_lines.index(l), rnd.randint(-20, 120)])
                y = l["pos"] + rnd.uniform(-6, 6)
                x1 = box["x0"] - rnd.uniform(2, 30)
                ws.append({"text": rnd.choice([str(v), f"{v}dB", "x", f"\u2212{v}"]), "x0": x1 - 24, "y0": y - 9,
                           "x1": x1, "y1": y + 9})
        for l in t.v_lines:
            if rnd.random() < 0.5:
                x = l["pos"] + rnd.uniform(-8, 8)
                text = rnd.choice(["20", "50", "100", "1k", "2k", "10k", "20k", "500", "x", "5k", "200"])
                ws.append({"text": text, "x0": x - 12, "y0": box["y1"] + 14, "x1": x + 12, "y1": box["y1"] + 34})
        sets.append(ws)
    return sets


def zoom_picture(h, w):
    """A small picture for the zoom, made the same way in the Rust check: a ramp, a checkerboard and a quadratic
    pattern, one in each channel."""
    y, x = np.mgrid[0:h, 0:w]
    return np.dstack([(x * 47 + y * 13) % 256, 255 * ((x + y) % 2), (x * x * 31 + y * 17 + x * y) % 256]).astype(
        np.uint8)


def zoom_cases(rnd):
    """Small pictures and enlargements for SciPy's ndimage.zoom of order 1, also sizes whose last position, worked out
    in floating point, lands a hair past the input's last pixel: the size and the zoomed picture's bytes."""
    from scipy import ndimage
    cases = []
    shapes = [(8, 8, 4.0), (9, 13, 4.0), (13, 9, 2.0), (17, 10, 1.5), (10, 31, 3.7), (12, 12, 0.75), (40, 9, 0.3),
              (8, 11, 2.25), (101, 8, 0.5), (8, 8, 1.0001)]
    for n in range(8, 60):
        for k in (4.0, 2.0, 3.3):
            out = int(round(n * k))
            if out > 1 and (out - 1) * ((n - 1) / (out - 1)) > n - 1 and len(shapes) < 16:
                shapes.append((3, n, k))
    for h, w, k in shapes:
        big = ndimage.zoom(zoom_picture(h, w), (k, k, 1), order=1)
        cases.append({"h": h, "w": w, "k": full(k), "shape": list(big.shape[:2]), "output": big.tobytes().hex()})
    return cases


def sum_values(n):
    """n numbers of very different sizes, made the same way in the Rust check (no list stored):
    ((i * 7919 + 13) % 1009) / 7 times 1, 1e-8 or 1e8 in turn."""
    return [((i * 7919 + 13) % 1009) / 7.0 * (1.0, 1e-8, 1e8)[i % 3] for i in range(n)]


def sums(rnd):
    """np.sum and np.mean of float64 numbers, as the colour noise and uniform_axis add them (pairwise, in blocks)."""
    out = []
    for n in (0, 1, 5, 7, 8, 9, 16, 17, 100, 127, 128, 129, 300, 1000, 8191, 8192, 8193, 20000, 70000, 100000):
        arr = np.array(sum_values(n), float)
        out.append({"n": n, "sum": full(float(arr.sum())), "mean": full(float(arr.mean())) if n else None})
    return out


def functions(tc, rnd):
    lists = axis_lists(rnd)
    axes = []
    for xs in lists:
        try:
            seq = tc.sequence_axis(xs)
            uni = tc.uniform_axis(xs)
            fv = tc.freq_values(xs)
            err = None
        except Exception as e:  # (said, as the Rust check compares)
            seq = uni = fv = None
            err = type(e).__name__
        axes.append({"xs": fulls(xs), "sequence": None if seq is None else [full(v) if v is not None else None
                                                                              for v in seq],
                     "uniform": None if uni is None else [full(v) if v is not None else None for v in uni],
                     "freq": None if fv is None else [full(v) if v is not None else None for v in fv], "error": err})
    nice = []
    for _ in range(200):
        u, tol = rnd.uniform(-3, 6), rnd.choice([0.015, 0.05, 0.001])
        r = tc.nice_log(u, tol)
        nice.append([full(u), full(tol), None if r is None else full(r)])
    piece = []
    for _ in range(40):
        n = rnd.randint(2, 6)
        log = rnd.random() < 0.5
        ps = sorted(rnd.uniform(0, 1000) for _ in range(n))
        if rnd.random() < 0.2:
            rnd.shuffle(ps)
        vs = sorted(rnd.uniform(10, 20000) if log else rnd.uniform(-50, 120) for _ in range(n))
        if rnd.random() < 0.5:
            vs.reverse()
        if rnd.random() < 0.15:
            vs[-1] = vs[0]
        anchors = [{"p": p, "v": v} for p, v in zip(ps, vs)]
        exp = lambda u: math.exp(min(u, 700.0))
        pw = tc.Piecewise.make(anchors, math.log, exp) if log else tc.Piecewise.make(anchors, lambda x: x,
                                                                                    lambda x: x)
        at = [rnd.uniform(-200, 1200) for _ in range(6)]
        vals = [rnd.uniform(10, 20000) if log else rnd.uniform(-60, 130) for _ in range(6)]
        def at_or_none(fn, x):
            try:
                return full(fn(x))
            except ZeroDivisionError:  # (a flat piece: Python stops; never made by calib, which needs two values)
                return None
        piece.append({"anchors": [[full(a["p"]), full(a["v"])] for a in anchors], "log": log, "made": pw is not None,
                      "val": None if pw is None else [[full(p), at_or_none(pw.val, p)] for p in at],
                      "pos": None if pw is None else [[full(v), at_or_none(pw.pos, v)] for v in vals]})
    halves, threes, hz, db, parts = number_cases()
    numbers = {"js_round": [[full(v), full(tc._js_round(v))] for v in halves],
               "round_3": [[full(v), full(tc._round_3_digits(v))] for v in threes],
               "fmt_hz": [[full(v), tc.fmt_hz(v)] for v in hz], "fmt_db": [[full(v), tc.fmt_db(v)] for v in db],
               "sentences": [[p, tc.sentences(p)] for p in parts],
               "constants": {"LOG_DIGITS": fulls(tc.LOG_DIGITS.tolist()), "NICE": fulls(tc.NICE),
                             "log10_20": full(math.log10(20)), "log10_20000": full(math.log10(20000))}}
    texts = label_texts()
    labels = {"db_num": [[s, full(tc.db_num(s)) if tc.db_num(s) is not None else None] for s in texts],
              "hz_num": [[s, full(tc.hz_num(s)) if tc.hz_num(s) is not None else None] for s in texts]}
    joins = [{"words": [word(w) for w in ws], "joined": [word(w) for w in tc.join_words(ws)]} for ws in word_lists(rnd)]
    on_line = []
    for ps in pair_lists(rnd):
        got = tc.pairs_on_one_line(ps)
        on_line.append({"pairs": [[full(p["p"]), full(p["v"])] for p in ps],
                        "kept": None if got is None else [ps.index(p) for p in got]})
    return {"axes": axes, "nice_log": nice, "piecewise": piece, "numbers": numbers, "labels": labels,
            "join_words": joins, "pairs_on_one_line": on_line, "zoom": zoom_cases(rnd), "sums": sums(rnd)}


def label_pairs(tc, tw, rnd):
    """db_pairs and hz_pairs with the sample graph's grid lines and frame, on words placed around its plot."""
    img, _truth = tw.sample_image()
    t = tc.Tracer()
    t.load(tw.rgb_of(img), "Sample IEM")
    out = []
    for ws in label_word_sets(rnd, t):
        out.append({"words": [word(w) for w in ws], "db_left": pairs_of(t.db_pairs(ws, True)),
                    "db_right": pairs_of(t.db_pairs(ws, False)), "hz": pairs_of(t.hz_pairs(ws))})
    # (with fewer than 2 or 3 lines: the labels' own places)
    t.h_lines, t.v_lines = t.h_lines[:1], t.v_lines[:2]
    for ws in label_word_sets(rnd, t)[:5]:
        out.append({"words": [word(w) for w in ws], "few_lines": True, "db_left": pairs_of(t.db_pairs(ws, True)),
                    "db_right": pairs_of(t.db_pairs(ws, False)), "hz": pairs_of(t.hz_pairs(ws))})
    return out


# ---------------------------------------------------------------- the Tracer on small and hostile pictures, the moves

def hostile_pictures():
    """{name: picture}: small and hostile pictures, all but the noise made the same way in the Rust check (a fill, or
    stripes of two colours)."""
    two = np.where(np.indices((30, 40)).sum(0)[..., None] % 3 == 0, 20, 240).astype(np.uint8) * np.ones(3, np.uint8)
    noise = np.frombuffer(random.Random(SEED + 1).randbytes(40 * 50 * 3), np.uint8).reshape(40, 50, 3)
    return {"one pixel": np.full((1, 1, 3), 7, np.uint8), "a row": np.full((1, 50, 3), 200, np.uint8),
            "a column": np.full((50, 1, 3), 30, np.uint8), "white": np.full((300, 400, 3), 255, np.uint8),
            "none": np.zeros((0, 0, 3), np.uint8), "noise": noise, "two colours": two}


def hostile(tc, rnd):
    out = []
    for name, a in hostile_pictures().items():
        t = tc.Tracer()
        note = t.load(a, f"  {name}\u202e  ")
        out.append({"name": name, "h": a.shape[0], "w": a.shape[1],
                    "pixels": a.tobytes().hex() if name == "noise" else None, "note": note, "state": state(t)})
    return out


def moves(tc, tw):
    """Lines dragged on the sample graph: snapped (8 screen pixels: 8 / scale picture pixels) or not, kept on the
    picture, a blue line on a grid line of known frequency taking its value (with Follow all grid lines)."""
    img, _truth = tw.sample_image()
    rgb = tw.rgb_of(img)
    out = []
    for key, value, scale, snap, every in (("x1", 300.2, 1.0, True, True), ("x1", 300.2, 4.0, True, True),
                                           ("x2", 1000, 0.5, True, True), ("x2", 1000, 1.0, False, True),
                                           ("y1", 150, 1.0, True, True), ("y2", -40, 1.0, True, True),
                                           ("x1", 5000, 1.0, True, True), ("x1", 400, 1.0, True, False),
                                           ("y1", 700.6, 2.0, True, True), ("x2", 155.0, 0.25, True, True)):
        t = tc.Tracer()
        t.load(rgb, "Sample IEM")
        t.v.update(d1="90", d2="40", snap=snap, every=every)
        t.move_line(key, value, scale)
        t.fit_settings()
        out.append({"key": key, "value": full(value), "scale": full(scale), "snap": snap, "every": every,
                    "state": state(t), "calib": calib_at(t)})
    return out


def values(tc, tw):
    """The default values and their marks: a value set is the user's until set back to the default (as text) or handed
    back; a new picture brings its own defaults; take() of another tracer's picture."""
    img, _truth = tw.sample_image()
    rgb = tw.rgb_of(img)
    steps = []
    t = tc.Tracer()
    t.load(rgb, "Sample IEM")
    t.v.update(d1="90", d2="40")
    t.fit_settings()

    def note(what):
        steps.append({"step": what, "state": state(t)})
    note("loaded, dB typed")
    t.v["tol"] = 70
    t.mark_your_value("tol")
    note("tol 70 marked")
    t.load(t.px, "Again")
    t.v["d1"], t.v["d2"] = "90", "40"
    t.fit_settings()
    note("another picture")
    t.v["tol"] = 70
    t.mark_your_value("tol")
    t.fit_settings()
    note("tol 70 kept by fit_settings")
    t.make_auto("tol")
    note("tol handed back")
    t.v["fmin"] = " 30 "
    t.mark_your_value("fmin")
    note("fmin 30 typed")
    t.v["fmin"] = "20"
    t.mark_your_value("fmin")
    note("fmin back to 20")
    t.v["fmax"] = "20000.0"
    t.mark_your_value("fmax")
    note("fmax 20000.0 is not the default's text")
    t.v["dashed"] = True
    t.mark_your_value("dashed")
    t.v["ppo"] = 24
    t.mark_your_value("ppo")
    note("dashed and ppo marked")
    t.make_auto(None)
    note("revert to defaults")
    t.v.update(f1="1000", f2="1001")
    t.cal.update(x1=200.0, x2=203.0)
    t.fit_settings()
    note("Hz far from two close blue lines")
    t.ta["enabled"] = False
    t.v["tol"] = 99
    t.mark_your_value("tol")
    t.load(rgb, "off")
    note("automatic settings off")
    # (take: a white picture with its axes; another tracer with no axis values; take brings its own defaults)
    white = np.full((300, 400, 3), 255, np.uint8)
    a = tc.Tracer()
    a.load(white, "Traced graph")
    a.v.update(f1="20", f2="20000", d1="90", d2="40")
    a.cal.update(x1=10.0, x2=390.0, y1=10.0, y2=290.0)
    a.fit_settings()
    before = state(a)
    b = tc.Tracer()
    b.load(white, "Traced graph")
    b.v["tol"] = 77
    b.mark_your_value("tol")
    a.v["snap"], a.v["ppo"] = False, 12
    a.take(b)
    after = state(a)
    a.v["fmax"] = str(before["ta"]["auto"].get("fmax"))
    a.mark_your_value("fmax")
    take = {"before": before, "taken": state(b), "after": after, "fmax_yours": a.is_your_value("fmax")}
    return {"steps": steps, "take": take}


def main():
    from fixtures_common import app_copy, from_copy, write_fixture
    from record_tracer_pictures import qt_session
    # (the sample graph's labels are drawn in Arial: Qt's offscreen platform has no fonts of its own, so it takes
    # Windows' folder, read only, as the benchmarks did)
    os.environ["QT_QPA_FONTDIR"] = os.path.join(os.environ.get("WINDIR", r"C:\\Windows"), "Fonts")
    qt_session()  # (Qt first, then the text reader: the other order crashed Python)
    with app_copy() as app:
        from ui import ocr, trace_core as tc, trace_window as tw
        from_copy(app, tc, tw, ocr)
        try:
            ocr._get_engine()
        except ocr.Unavailable as e:
            raise SystemExit(f"Windows' text reader is needed to record the label reads: {e}") from None
        rnd = random.Random(SEED)
        import PySide6
        import scipy
        from PySide6.QtCore import qVersion
        forms_read, sample = pictures(tc, tw, ocr)
        data = {"about": {"qt": qVersion(), "pyside6": PySide6.__version__, "numpy": np.__version__,
                          "scipy": scipy.__version__},
                "pictures": forms_read}
        data.update(functions(tc, rnd))
        data["label_pairs"] = label_pairs(tc, tw, rnd)
        data["hostile"] = hostile(tc, rnd)
        data["moves"] = moves(tc, tw)
        data["values"] = values(tc, tw)
        data["marked_reads"] = marked_reads(tc, sample)
        data["arrows"] = arrows(tc, tw)
        write_fixture(os.path.join(OUT, "core.json"), data)


if __name__ == "__main__":
    main()
