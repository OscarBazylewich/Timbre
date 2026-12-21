"""Spike S9's measurements (plan 3.3): the automatic read's drawn numbers from fontdue (this folder's s9-digits) in
place of Qt's (1.7.17's ui\\trace_digits.number), in a copy of python-final (rust\\tools\\fixtures_common.py) with
Qt's offscreen platform, as bench.py and the tests run it. Nothing of yours is written: the results go to OUT.

    PY = "<main folder>\\.venv\\Scripts\\python.exe" -X utf8; first: cargo build --release (in this folder)
    PY measure.py record            tests\\fixtures\\qt-digits.json: Qt's arrays of a few numbers, for cargo test
    PY measure.py compare OUT       every number drawn_labels asks for on a graph up to about 4,200 px wide: Qt's
                                    array against each fontdue look
    PY measure.py real OUT [NAME..] DRAWN measured again: drawn_labels on the 49 real pages as JPEG 60 and at 75 %
                                    size, with Qt's numbers and with fontdue's (glyph.py's measurement)
    PY measure.py bench OUT DRAWER WORDS [N] [JOBS] [LIMITS]
                                    bench.py's cases (N, default 1500) with DRAWER none, qt or rust; WORDS "all" (the
                                    true labels stand in for the text reader, as bench.py) or "hz" (no dB label read:
                                    drawn_labels reads every dB axis); LIMITS "0.5,0.03" (DRAWN, the default)

bench.py is the bench of the automatic read (.claude\\notes\\tracer-2026-12-15, on this PC only), the real pages are
reports\\tracer-2026-12-15\\real (49 pictures of squig.link websites, on this PC only, read only); both are taken from
the project's main folder (the folder of git's common directory).
"""
import json
import os
import subprocess
import sys
import time
from concurrent.futures import ProcessPoolExecutor

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
EXE = os.path.join(HERE, "target", "release", "s9-digits.exe")
FIXTURE = os.path.join(HERE, "tests", "fixtures", "qt-digits.json")
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
# trace_auto.DRAWN_FONTS, and every number drawn_labels draws: its axes are 10 to 140 dB at the top, 5 or 10 dB a
# line, nothing under -40 dB
FONTS = ("Arial", "Segoe UI", "Verdana", "Tahoma")
VALUES = [str(v) for v in range(-40, 141, 5)]
# (s9-digits serve's arguments: the pen, kerning, the edges' gamma, and the size fontdue prepares its outlines for)
LOOKS = {"nearest": ["nearest", "nokern", "1"], "whole": ["whole", "nokern", "1"], "exact": ["exact", "nokern", "1"],
         "whole-kern": ["whole", "kern", "1"], "exact-kern": ["exact", "kern", "1"],
         "nearest-kern": ["nearest", "kern", "1"], "whole-kern-outline-60": ["whole", "kern", "1", "60"],
         "whole-kern-outline-200": ["whole", "kern", "1", "200"]}
sys.path.insert(0, os.path.join(ROOT, "rust", "tools"))
import fixtures_common as fc  # noqa: E402


def main_folder():
    """The project's main folder (a worktree's own .claude has no notes)."""
    common = subprocess.run(["git", "-C", ROOT, "rev-parse", "--git-common-dir"], capture_output=True, text=True,
                            check=True, env=fc.STARTED_ENV, creationflags=NO_WINDOW).stdout.strip()
    return os.path.dirname(os.path.abspath(os.path.join(ROOT, common)))


def qt_app():
    """Qt with no window, finding Windows' fonts, as bench.py and the tests start it."""
    os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
    os.environ.setdefault("QT_QPA_FONTDIR", os.path.join(os.environ.get("WINDIR", r"C:\Windows"), "Fonts"))
    from PySide6.QtGui import QGuiApplication
    return QGuiApplication.instance() or QGuiApplication([])


class Rust:
    """fontdue's numbers through `s9-digits serve` (one process), each drawn once: trace_digits.number's form."""

    def __init__(self, look=()):
        if not os.path.isfile(EXE):
            raise SystemExit(f"{EXE} is missing: run cargo build --release in {HERE}")
        self.p = subprocess.Popen([EXE, "serve", *look], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                  creationflags=NO_WINDOW)
        self.memo = {}

    def number(self, text, font, px):
        key = (text, font, int(px))
        if key not in self.memo:
            self.p.stdin.write(f"{text}\t{font}\t{int(px)}\n".encode())
            self.p.stdin.flush()
            h, w = map(int, self.p.stdout.readline().split())
            ink = np.frombuffer(self.p.stdout.read(h * w), np.uint8).reshape(h, w)
            # (as trace_digits: 1 - gray / 255 in float32, gray = 255 - ink)
            self.memo[key] = 1 - (255 - ink).astype(np.float32) / 255 if h else None
        return self.memo[key]

    def close(self):
        self.p.stdin.close()
        self.p.wait(10)


def memo(fn):
    """fn(text, font, px) drawn once per process (drawn_labels draws the same numbers for every picture)."""
    seen = {}

    def number(text, font, px):
        key = (text, font, int(px))
        if key not in seen:
            seen[key] = fn(text, font, px)
        return seen[key]
    return number


def likeness(a, b):
    """How alike two drawn numbers are: the largest correlation of the two with one moved up to 2 px each way (the
    read compares by correlation, so this is what the read sees), with the move."""
    best = (-1.0, (0, 0))
    h, w = max(a.shape[0], b.shape[0]) + 4, max(a.shape[1], b.shape[1]) + 4
    pa = np.zeros((h, w), np.float64)
    pa[2:2 + a.shape[0], 2:2 + a.shape[1]] = a
    for dy in range(-2, 3):
        for dx in range(-2, 3):
            pb = np.zeros((h, w), np.float64)
            pb[2 + dy:2 + dy + b.shape[0], 2 + dx:2 + dx + b.shape[1]] = b
            r = float(np.corrcoef(pa.ravel(), pb.ravel())[0, 1])
            if r > best[0]:
                best = (r, (dy, dx))
    return best


# ---------------------------------------------------------------- record and compare

def record():
    """Qt's arrays of a few numbers (each text kind: a minus, one, two and three digits, and Arial's kerned "11") at
    three sizes, for the Rust tests: tests\\fixtures\\qt-digits.json, ink as hex (two characters a value, 255 - Qt's
    gray)."""
    with fc.app_copy() as app:
        qt_app()
        from ui import trace_digits
        fc.from_copy(app, trace_digits)
        out = []
        for text in ("-40", "5", "85", "105", "110", "140"):
            for font in FONTS:
                for px in (18, 24, 33):
                    a = trace_digits.number(text, font, px)
                    ink = np.round(a * 255).astype(np.uint8)
                    out.append({"text": text, "font": font, "px": px, "height": int(a.shape[0]),
                                "width": int(a.shape[1]), "ink": ink.tobytes().hex()})
        fc.write_fixture(FIXTURE, {"source": "python-final's trace_digits.number, Qt offscreen, Windows' fonts",
                                   "numbers": out})


def compare(out_dir):
    """Every number drawn_labels asks for on a graph up to about 4,200 px wide, in each font at 15 to 54 px: Qt's
    array against fontdue's in each look of LOOKS (likeness, the height and width), and how long each drawer takes."""
    with fc.app_copy() as app:
        qt_app()
        from ui import trace_digits
        fc.from_copy(app, trace_digits)
        keys = [(t, f, px) for t in VALUES for f in FONTS for px in range(15, 55)]
        t0 = time.perf_counter()
        qt = {k: trace_digits.number(*k) for k in keys}
        qt_s = time.perf_counter() - t0
        rows, times = {}, {}
        for name, look in LOOKS.items():
            r = Rust(look)
            t0 = time.perf_counter()
            rs = {k: r.number(*k) for k in keys}
            times[name] = time.perf_counter() - t0
            r.close()
            rows[name] = [(k, likeness(qt[k], rs[k]), qt[k].shape, rs[k].shape) for k in keys]
        summary = {"numbers": len(keys), "qt_seconds": round(qt_s, 2), "looks": {}}
        for name, got in rows.items():
            lk = np.array([g[1][0] for g in got])
            dh = np.array([g[3][0] - g[2][0] for g in got])
            dw = np.array([g[3][1] - g[2][1] for g in got])
            per_font = {f: round(float(np.mean([g[1][0] for g in got if g[0][1] == f])), 4) for f in FONTS}
            by_size = {f"{lo}-{hi}": round(float(np.mean([g[1][0] for g in got if lo <= g[0][2] <= hi])), 4)
                       for lo, hi in ((15, 20), (21, 30), (31, 40), (41, 54))}
            worst = sorted(got, key=lambda g: g[1][0])[:5]
            summary["looks"][name] = {
                "likeness_mean": round(float(lk.mean()), 4), "likeness_min": round(float(lk.min()), 4),
                "likeness_p01": round(float(np.percentile(lk, 1)), 4), "per_font": per_font, "by_size": by_size,
                "same_size": int(((dh == 0) & (dw == 0)).sum()), "height_off": [int(dh.min()), int(dh.max())],
                "width_off": [int(dw.min()), int(dw.max())], "seconds_through_pipe": round(times[name], 2),
                "worst": [[list(g[0]), round(g[1][0], 4), list(g[2]), list(g[3])] for g in worst]}
        print(json.dumps(summary, indent=1))
        with open(os.path.join(out_dir, "compare.json"), "w", encoding="utf-8") as fh:
            json.dump(summary, fh, indent=1)


# ---------------------------------------------------------------- the real pages

REAL = {}  # (in each worker: the real pages' folder and fontdue's drawer)


def real_worker(base, top, source, real):
    app = fc.worker_copy(base, top, source)
    qt_app()
    from ui import ocr, trace_auto, trace_digits
    fc.from_copy(app, ocr, trace_auto, trace_digits)
    REAL.update(folder=real, rust=Rust())


def rgb_of(png, jpeg=0, scale=1.0):
    """The picture as JPEG of that quality and at that size, as versus.py (glyph.py's) made it with Qt."""
    from PySide6.QtCore import QBuffer, QByteArray, QIODevice, Qt
    from PySide6.QtGui import QImage
    im = QImage(png)
    if scale != 1:
        im = im.scaledToWidth(round(im.width() * scale), Qt.TransformationMode.SmoothTransformation)
    if jpeg:
        ba = QByteArray()
        buf = QBuffer(ba)
        buf.open(QIODevice.OpenModeFlag.WriteOnly)
        im.save(buf, "JPG", jpeg)
        buf.close()
        im = QImage.fromData(ba, "JPG")
    im = im.convertToFormat(QImage.Format.Format_RGB888)
    b = np.frombuffer(im.constBits(), np.uint8).reshape(im.height(), im.bytesPerLine())[:, :im.width() * 3]
    return b.reshape(im.height(), im.width(), 3).copy()


def real_page(name):
    """glyph.py for one page: the true axis read by Windows' text reader on the PNG; then each form's drawn_labels
    with no limits (DRAWN (0, -1)), all labels in one look (the app's DRAWN_ONE_LOOK), with each drawer."""
    from ui import ocr, trace_auto as ta, trace_digits
    rows = []
    png = os.path.join(REAL["folder"], name + ".png")
    full = rgb_of(png)
    ta.draw_number = None
    g = ta.read_db(full, ocr.words, ta.find_plot(full))
    if not g or "k" not in g or not ta.labels_ok(len(g["pairs"]), g["against"]):
        return [{"name": name, "form": "png", "result": "reader-failed"}]
    drawers = {"qt": trace_digits.number, "rust": REAL["rust"].number}
    for q, sc in ((60, 1.0), (0, 0.75)):
        form = "jpeg60" if q else "x0.75"
        rgb = rgb_of(png, q, sc)
        plot = ta.find_plot(rgb)
        lines = sorted(r[0] for r in plot.get("hy", []))
        if not plot.get("ok") or len(lines) < 3:
            rows.append({"name": name, "form": form, "result": "no-rows"})
            continue
        gap = float(np.median(np.diff(lines)))
        for drawer, fn in drawers.items():
            ta.draw_number, ta.DRAWN, ta.DRAWN_ONE_LOOK = fn, (0.0, -1.0), True
            t0 = time.perf_counter()
            b = ta.drawn_labels(rgb, plot, lines, gap)
            secs = time.perf_counter() - t0
            row = {"name": name, "form": form, "drawer": drawer, "s": round(secs, 2)}
            if b is None:
                row["result"] = "none"
            else:
                worst = max(abs(b["v0"] + b["k"] * r - (g["v0"] + g["k"] * r / sc)) for r in lines)
                row.update(result="right" if worst < 0.6 else "wrong", score=round(b["drawn"][0], 4),
                           lead=round(b["drawn"][1], 4), top=round(b["v0"] + b["k"] * lines[0], 1), step=b["step"])
            rows.append(row)
    return rows


def real(out_dir, only=(), jobs=6):
    real_dir = os.path.join(main_folder(), "reports", "tracer-2026-12-15", "real")
    names = [f"{e['tag']}-{e['k']}" for s in ("", "v-", "u-")
             for e in json.load(open(os.path.join(real_dir, s + "index.json"), encoding="utf-8"))]
    names = [n for n in names if n in only] if only else names
    with fc.app_copy() as app:
        t0 = time.time()
        with ProcessPoolExecutor(min(jobs, len(names)), initializer=real_worker,
                                 initargs=(app.base, app.top, app.source, real_dir)) as pool:
            rows = [r for page in pool.map(real_page, names) for r in page]
        for r in rows:
            print(r, flush=True)
        with open(os.path.join(out_dir, "real-some.json" if only else "real.json"), "w", encoding="utf-8") as fh:
            json.dump(rows, fh, indent=1)
        print(f"{len(names)} pages in {time.time() - t0:.0f} s")
        for drawer in ("qt", "rust"):
            got = [r for r in rows if r.get("drawer") == drawer]
            right = [r for r in got if r["result"] == "right"]
            wrong = [r for r in got if r["result"] == "wrong"]
            passes = lambda r, lim=(0.5, 0.03): r["score"] >= lim[0] and r["lead"] >= lim[1]  # noqa: E731
            print(drawer, f"reads {len(got)}: right {len(right)}, wrong {len(wrong)}, none "
                  f"{sum(r['result'] == 'none' for r in got)}; right ones that pass DRAWN (0.5, 0.03): "
                  f"{sum(map(passes, right))}; wrong ones that pass: {sum(map(passes, wrong))}; wrong (score, lead): "
                  f"{[(r['name'], r['form'], r['score'], r['lead']) for r in wrong]}; lowest lead of a right one "
                  f"that passes the score: {min((r['lead'] for r in right if r['score'] >= 0.5), default=None)}")


# ---------------------------------------------------------------- bench.py's cases

DRAWN_SEEN = []  # (each drawn_labels call of the case being read: None, or its best axis's score, lead, right)
CASE = {}


def bench_worker(base, top, source, drawer, words, limits, bench_path):
    """A bench worker in the parent's copy: bench.py's own run() with python-final's look-alikes, the drawer put where
    trace_core.auto_read puts Qt's, and drawn_labels measured with no limits, then held to `limits`."""
    app = fc.worker_copy(base, top, source)
    qt_app()
    sys.path.insert(0, os.path.join(source, "tests"))
    import importlib.util
    spec = importlib.util.spec_from_file_location("bench", bench_path)
    bench = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(bench)
    CASE["bench"] = bench
    from helpers import website_graph as wg
    from ui import trace_auto, trace_digits
    fc.from_copy(app, trace_auto, trace_digits)
    trace_auto.draw_number = {"none": lambda: None, "qt": lambda: memo(trace_digits.number),
                              "rust": lambda: Rust().number}[drawer]()
    trace_auto.DRAWN = limits
    if words == "hz":
        truth_reader = wg.truth_reader
        # (as tests\tracer\test_trace_real_page.py: the reader gives the frequency labels only)
        wg.truth_reader = lambda truth: truth_reader(dict(truth, words=[w for w in truth["words"]
                                                                       if w["y0"] > truth["plot"]["y1"]]))
    real_drawn = trace_auto.drawn_labels

    def drawn_labels(rgb, plot, lines, gap):
        trace_auto.DRAWN = (0.0, -1.0)
        try:
            b = real_drawn(rgb, plot, lines, gap)
        finally:
            trace_auto.DRAWN = limits
        if b is not None and CASE.get("truth") is not None:
            db = CASE["truth"]["db"]
            worst = max(abs(b["v0"] + b["k"] * r - db(r)) for r in lines)
            DRAWN_SEEN.append((b["drawn"][0], b["drawn"][1], worst < 0.6))
        else:
            DRAWN_SEEN.append(None)
        if b is None or limits is None or b["drawn"][0] < limits[0] or b["drawn"][1] < limits[1]:
            return None
        return b
    trace_auto.drawn_labels = drawn_labels
    # (the true dB of each row, for "right": the look-alike's truth, caught as bench.run makes it)
    for name in ("website_graph", "target_graph"):
        made = getattr(wg, name)

        def keep(*a, _made=made, **k):
            img, truth = _made(*a, **k)
            CASE["truth"] = truth
            return img, truth
        setattr(wg, name, keep)


def bench_case(c):
    DRAWN_SEEN.clear()
    CASE["truth"] = None
    r = CASE["bench"].run(c)
    r["drawn_calls"] = len(DRAWN_SEEN)
    # (every read of a case asks with the same picture and grid: the first axis stands for all)
    first = next((d for d in DRAWN_SEEN if d is not None), None)
    if first is not None:
        r["drawn"] = first
    return r


def bench(out_dir, drawer, words, n=1500, jobs=8, limits=(0.5, 0.03)):
    bench_path = os.path.join(main_folder(), ".claude", "notes", "tracer-2026-12-15", "bench.py")
    with fc.app_copy() as app:
        import importlib.util
        spec = importlib.util.spec_from_file_location("bench", bench_path)
        b = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(b)
        cs = b.cases(n)
        t0 = time.time()
        with ProcessPoolExecutor(jobs, initializer=bench_worker,
                                 initargs=(app.base, app.top, app.source, drawer, words, limits, bench_path)) as pool:
            res = list(pool.map(bench_case, cs, chunksize=4))
        for c, r in zip(cs, res, strict=True):
            r["grade"] = b.grade(r)
            r["case"] = c
        name = f"bench-{drawer}-{words}-{n}" + ("" if limits == (0.5, 0.03) else f"-{limits[0]}-{limits[1]}")
        with open(os.path.join(out_dir, name + ".json"), "w", encoding="utf-8") as fh:
            json.dump(res, fh)
        count = {g: sum(r["grade"] == g for r in res) for g in ("good", "soft", "wrong", "lost", "refused")}
        drawn = [r["drawn"] for r in res if "drawn" in r]
        right = [d for d in drawn if d[2]]
        wrong = [d for d in drawn if not d[2]]
        print(f"{name}: {n} cases, {time.time() - t0:.0f} s: {count}; crashes {sum('crash' in r for r in res)}; "
              f"drawn_labels asked in {sum(r.get('drawn_calls', 0) > 0 for r in res)} cases "
              f"({sum(r.get('drawn_calls', 0) for r in res)} calls), an axis in {len(drawn)}: "
              f"right best axis {len(right)}, wrong {len(wrong)}; "
              f"right that pass the limits {sum(d[0] >= limits[0] and d[1] >= limits[1] for d in right)}; "
              f"wrong that pass {sum(d[0] >= limits[0] and d[1] >= limits[1] for d in wrong)}; "
              f"wrong (score, lead) {sorted((round(d[0], 3), round(d[1], 4)) for d in wrong)[-8:]}", flush=True)


if __name__ == "__main__":
    what = sys.argv[1] if len(sys.argv) > 1 else ""
    if what == "record":
        record()
    elif what in ("compare", "real", "bench") and len(sys.argv) > 2:
        out = os.path.abspath(sys.argv[2])
        os.makedirs(out, exist_ok=True)
        if what == "compare":
            compare(out)
        elif what == "real":
            real(out, sys.argv[3:])
        else:
            a = sys.argv[3:]
            lim = tuple(float(x) for x in a[4].split(",")) if len(a) > 4 else (0.5, 0.03)
            bench(out, a[0], a[1], int(a[2]) if len(a) > 2 else 1500, int(a[3]) if len(a) > 3 else 8, lim)
    else:
        print(__doc__)
        sys.exit(2)
