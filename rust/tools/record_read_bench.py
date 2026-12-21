"""bench.py's set of the automatic read (.claude\\notes\\tracer-2026-12-15\\bench.py, on this PC only: 1,500 seeded
look-alikes, sizes 500 to 2400 px, PNG and JPEG 85 to 30, one curve or two channels, six colours, target lines, a
target line alone, pages, three dB axes, the made-up IEM, the forms of a real screen copy and random curves), for
rust\\tracer's slow bench test: each look-alike as the read gets it, its true words and true curve, and python-final's
grade of it, recorded from python-final's own trace_auto and website_graph in a copy of it (fixtures_common.py), in
processes with no window (Qt's offscreen platform, Windows' fonts named for it, read only).

    PY = "<main folder>\\.venv\\Scripts\\python.exe" -X utf8
    PY rust\\tools\\record_read_bench.py [cases] [processes]     1,500 cases on 8 processes: about 10 minutes

Where: tests\\fixtures\\local\\bench\\ (git-ignored, kept on this PC only: about 0.5 GB; the slow test skips, saying
so, where it is missing): <i>.png each look-alike (PNG, lossless; a JPEG form after its decoding), <i>.near its true
curve at each point's frequency (1/48 octave from 20 Hz to 20 kHz), the 9 values from a pixel to its left to a pixel
to its right as bench.py grades a point (little-endian float64), and bench.json: for each, its picture's mark, JPEG quality, kind, width, true words (with whether each is a frequency
label, for the way with no dB label read) and python-final's grade (bench.py's run and grade).
"""
import importlib.util
import json
import math
import os
import sys
import zlib

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
OUT = os.path.join(ROOT, "rust", "tracer", "tests", "fixtures", "local", "bench")


def main_folder():
    """The project's main folder (bench.py is in its .claude\\notes; a worktree has none of its own)."""
    import subprocess
    common = subprocess.run(["git", "-C", ROOT, "rev-parse", "--path-format=absolute", "--git-common-dir"],
                            capture_output=True, text=True, check=True,
                            creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0)).stdout.strip()
    return os.path.dirname(common)


BENCH = os.path.join(main_folder(), ".claude", "notes", "tracer-2026-12-15", "bench.py")
N0, N1 = -270, 207
GRID = [1000 * 2 ** (n / 48) for n in range(N0, N1 + 1)]

sys.path.insert(0, HERE)

_W = {}  # (the worker's modules)


def _bench():
    spec = importlib.util.spec_from_file_location("bench_of_this_pc", BENCH)
    bench = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(bench)
    return bench


def worker_start(base, top, source):
    from fixtures_common import from_copy, worker_copy
    app = worker_copy(base, top, source)
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    os.environ["QT_QPA_FONTDIR"] = os.path.join(os.environ.get("WINDIR", r"C:\Windows"), "Fonts")
    from PySide6.QtGui import QGuiApplication
    _W["qt"] = QGuiApplication.instance() or QGuiApplication([])
    sys.path.insert(0, os.path.join(source, "tests"))
    from helpers import website_graph as wg
    from ui import trace_auto as ta
    from_copy(app, ta)
    _W.update(wg=wg, ta=ta, bench=_bench())


def picture(c):
    """(rgb, truth) of a case, drawn as bench.py's run() draws it."""
    wg, bench = _W["wg"], _W["bench"]
    kw = dict(colours=tuple(c["colours"]), page=c["page"], legend_xy=tuple(c["legend_xy"]))
    if c["kind"] == "target alone":
        img, truth = wg.target_graph(plot_w=c["w"], page=c["page"], target="dashed" if c["dash"] else "solid")
    else:
        lo, hi = c["db_range"]
        kw.update(db_range=(lo, hi), one_curve=c["one"], offset_db=float(c["offset"]), target=c["target"])
        if c["curve"] == "steep":
            kw.update(chan_fns=wg.STEEP_END, clip_db=True, db_range=(40, 80))
        elif c["curve"] == "random":
            kw.update(chan_fns=bench.random_curves(c["seed"], lo, hi))
        elif (lo, hi) != (40, 80):
            kw.update(db_range=(40, 80))
        img, truth = wg.website_graph(plot_w=c["w"], **kw)
    return wg.as_rgb(img, c["jpeg"]), truth


def near_of(fn, w):
    px = 10 ** (3 / w)
    return np.array([fn(f * px ** (k / 4)) for f in GRID for k in range(-4, 5)], "<f8")


def record(c):
    from record_tracer_fixtures import save_png
    bench = _W["bench"]
    rgb, truth = picture(c)
    i = c["i"]
    save_png(rgb, os.path.join(OUT, f"{i}.png"))
    fn = truth["tgt"] if c["kind"] == "target alone" else truth["avg"]
    near_of(fn, c["w"]).tofile(os.path.join(OUT, f"{i}.near.tmp"))
    os.replace(os.path.join(OUT, f"{i}.near.tmp"), os.path.join(OUT, f"{i}.near"))
    b = np.ascontiguousarray(rgb, np.uint8).tobytes()
    h, w = rgb.shape[:2]
    py = bench.run(c)  # (python-final's read and grade, as bench.py gives them)
    py["grade"] = bench.grade(py)
    y1 = truth["plot"]["y1"]
    return {"i": i, "w": c["w"], "jpeg": c["jpeg"], "kind": c["kind"],
            "mark": {"width": int(w), "height": int(h), "crc32": zlib.crc32(b), "adler32": zlib.adler32(b)},
            "words": [{"text": q["text"], **{k: float(q[k]) for k in ("x0", "y0", "x1", "y1")}, "hz": q["y0"] > y1}
                      for q in truth["words"]],
            "py": {k: py.get(k) for k in ("grade", "ok", "fails", "max", "reads")}}


def main():
    from concurrent.futures import ProcessPoolExecutor
    from fixtures_common import app_copy, write_fixture
    n = int(sys.argv[1]) if len(sys.argv) > 1 else 1500
    jobs = int(sys.argv[2]) if len(sys.argv) > 2 else 8
    if not os.path.isfile(BENCH):
        raise SystemExit(f"bench.py is not on this PC ({BENCH}): nothing recorded")
    os.makedirs(OUT, exist_ok=True)
    cases = _bench().cases(n)
    with app_copy() as app:
        with ProcessPoolExecutor(jobs, initializer=worker_start, initargs=(app.base, app.top, app.source)) as pool:
            got = []
            for k, r in enumerate(pool.map(record, cases, chunksize=4)):
                got.append(r)
                if k % 100 == 99:
                    print(f"{k + 1} of {n}", flush=True)
        counts = {g: sum(r["py"]["grade"] == g for r in got) for g in ("good", "soft", "wrong", "lost", "refused")}
        print("python-final:", counts, flush=True)
        write_fixture(os.path.join(OUT, "bench.json"), {"n0": N0, "counts": counts, "cases": got})


if __name__ == "__main__":
    main()
