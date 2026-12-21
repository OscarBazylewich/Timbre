"""The fixtures of rust\\tracer's tracing, curves and saving (tests\\fixtures\\trace.json), recorded from python-final's
own trace_core and trace_window in a copy of it (fixtures_common.py), in a process with no window (Qt's offscreen
platform). Its pictures are the sample graph's forms that record_tracer_fixtures.py saved (tests\\fixtures\\
sample-*.png, read here as the tracer gets them); the sample graph is drawn again here, its curves' true values kept,
and checked against its saved picture.

    PY = "<main folder>\\.venv\\Scripts\\python.exe" -X utf8
    PY rust\\tools\\record_trace_fixtures.py        about 15 s; no text reader needed

What it records, each step's words and the curves after it (each curve's rows as a CRC-32 of their bits, with their
count, first and last column; every row of the sample graph's curves after Trace automatically, and of a curve
smoothed):
- Trace automatically 4 times on each form, its dB values typed (90 and 40), and the points of each curve, with the
  sample graph's true values at fixed frequencies; the sample as a JPEG of quality 50, set to the clean sample's
  lines and values, traced 3 times (tests\\tracer\\test_trace_core.py's steps);
- clicks at fixed places (on the curves, in a dash's gap, beside them, outside the plot, on a grid line, on the
  title), with the user's own values or the automatic settings off, and in a row with the other tools: Add a curve,
  select, rename, remove, Undo and Redo past 80 steps, Smooth, Draw, Erase (also beside the picture), Clear, Trace
  automatically at 6 curves;
- follow() from fixed places with given colours, tolerances (also with a fraction) and tints; pick_colour with and
  without a hue; hue_bin and hue_bins of fixed colours; auto_seed with and without a curve skipped;
- points and file_text for 12 to 96 points per octave and several ranges (with errors), with a target added back
  (trace_window's compensation, through a stand-in for the window); outputs' names, files and errors; gaps_text;
- trace_window's what_words for each type of graph, through a stand-in for the window.
Numbers keep every digit (the Rust checks compare them bit for bit); NaN is the word "NaN".
"""
import math
import os
import random
import sys
import zlib
from types import SimpleNamespace

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
FIXTURES = os.path.join(ROOT, "rust", "tracer", "tests", "fixtures")
OUT = os.path.join(FIXTURES, "trace.json")
SEED = 20261221
FORMS = [("sample", False), ("shrunk-60", False), ("jpeg-50", True), ("shrunk-60-jpeg-50", True), ("blurred", False),
         ("enlarged-1.8", False), ("jpeg-75", True), ("shrunk-75", False)]

sys.path.insert(0, HERE)


def full(x):
    """A number with every digit (NaN and the infinities as words)."""
    from fixtures_common import num
    return num(x, None)


def crc_of(ys):
    """CRC-32 of a curve's rows as little-endian float64, every NaN as NumPy's own NaN."""
    a = np.where(np.isnan(ys), np.nan, np.asarray(ys, float)).astype("<f8")
    return zlib.crc32(a.tobytes())


def rows_of(ys, every=False):
    fin = np.flatnonzero(np.isfinite(ys))
    rec = {"n": int(len(fin)), "first": int(fin[0]) if len(fin) else None,
           "last": int(fin[-1]) if len(fin) else None, "crc": crc_of(ys), "len": int(len(ys))}
    if every:
        rec["ys"] = [full(v) for v in ys]
    return rec


def curve_of(c, every=False):
    return {"label": c["label"], "colour": None if c["colour"] is None else [int(v) for v in c["colour"]],
            "target": bool(c.get("target")), "website_line": bool(c.get("website_line")),
            "rows": rows_of(c["ys"], every)}


def state(t, every=()):
    """What the tracing changes in a Tracer (every: the curves whose every row is kept)."""
    ta = t.ta
    return {"cur": t.cur, "curves": [curve_of(c, i in every) for i, c in enumerate(t.curves)],
            "dashed": bool(t.v["dashed"]), "tol": int(t.v["tol"]), "dashed_found": bool(ta["dashed_found"]),
            "manual": sorted(ta["manual"]), "notes": {k: ta["notes"][k] for k in sorted(ta["notes"])},
            "auto": {k: int(ta["auto"][k]) for k in sorted(ta["auto"])},
            "undo": len(t.undo_stack), "redo": len(t.redo_stack)}


def picture(name):
    """A saved form of the sample graph as the tracer gets it: RGB, rows top first."""
    from PySide6.QtGui import QImage
    q = QImage(os.path.join(FIXTURES, f"sample-{name}.png"))
    if q.isNull():
        raise SystemExit(f"sample-{name}.png can't be read: run record_tracer_fixtures.py first")
    q = q.convertToFormat(QImage.Format_RGB888)
    a = np.frombuffer(q.constBits(), np.uint8, count=q.bytesPerLine() * q.height()).reshape(q.height(), -1)
    return a[:, :q.width() * 3].reshape(q.height(), q.width(), 3).copy()


def setup_tracer(tc, rgb, jpeg, setup):
    """A tracer with the picture and the case's setup, as the Rust check makes it: the automatic settings on or off,
    the picture loaded, the dB values typed (the defaults fitted), then the values and marks given."""
    t = tc.Tracer()
    t.ta["enabled"] = setup.get("enabled", True)
    t.load(rgb, setup.get("name", "Sample IEM"), jpeg)
    t.v.update(d1=setup.get("d1", "90"), d2=setup.get("d2", "40"))
    t.typed["d"] = True
    t.fit_settings()
    for k in ("tol", "dashed", "ppo", "fmin", "fmax", "every"):
        if k in setup:
            t.v[k] = setup[k]
    if "manual" in setup:
        t.ta["manual"] = set(setup["manual"])
    return t


def act(t, a):
    """One step of a case on the tracer, as the window makes it; its words (or what it gave)."""
    kind = a[0]
    if kind == "auto":
        return t.auto_trace()
    if kind == "click":
        return t.trace_at(a[1], a[2], a[3])
    if kind == "add":
        return t.add_curve()
    if kind == "select":
        t.cur = a[1]
        return None
    if kind == "rename":  # (the window's renamed(): the label, and a renamed target line is a measurement curve)
        c = t.curves[a[1]]
        c["label"] = a[2].strip()
        if c.get("target"):
            t.user_edit(a[1])
        return None
    if kind == "mark":  # (what the automatic read marks: its target line)
        t.curves[a[1]]["target"] = True
        t.curves[a[1]]["website_line"] = True
        return None
    if kind == "remove":
        return t.remove_curve(a[1])
    if kind in ("undo", "redo", "smooth"):
        return getattr(t, kind)()
    if kind == "clear":
        return t.clear()
    if kind == "press":  # (Draw's press: one Undo step, then a piece of no length)
        t.push_undo()
        return t.draw_segment(a[1], a[2], a[1], a[2])
    if kind == "draw":
        return t.draw_segment(a[1], a[2], a[3], a[4])
    if kind == "erase":
        return t.erase(a[1], a[2], a[3], a[4])
    if kind == "seed":
        s = t.auto_seed(None if a[1] == "cur" else a[1])
        return None if s is None else [int(s[0]), full(s[1]), None if s[2] is None else int(s[2])]
    raise SystemExit(f"no step {kind}")


def run_case(tc, pictures, case, last_rows=False):
    """A case's steps on a new tracer: each step's words and the state after it (a case marked "brief": the state of
    every 20th step and the last 5 only). Every row of a curve smoothed is kept, and with last_rows of every curve at
    the last step."""
    rgb, jpeg = pictures[case["form"]]
    t = setup_tracer(tc, rgb, jpeg, case.get("setup", {}))
    steps = []
    n = len(case["actions"])
    for i, a in enumerate(case["actions"]):
        said = act(t, a)
        rows = range(len(t.curves)) if last_rows and i == n - 1 else (t.cur,) if a[0] == "smooth" else ()
        kept = not case.get("brief") or i % 20 == 0 or i >= n - 5
        steps.append({"said": said, "state": state(t, rows) if kept else None})
    return dict(case, steps=steps), t


# ---------------------------------------------------------------- the cases

def truths(tw):
    """The sample graph drawn again (checked against its saved picture by the caller), its true curves' values at
    fixed frequencies, and where its curves are in the picture at others (for the clicks)."""
    img, truth = tw.sample_image()
    fs = [20, 31.5, 100, 440, 1000, 2700, 7800, 12500, 15000, 20000]
    values = [[full(f), full(truth["chans"][0](f)), full(truth["chans"][1](f)), full(truth["tgt"](f))] for f in fs]
    return img, truth, values


def clicks(truth):
    """Click cases: on the sample graph's curves, beside them and outside the plot, with the automatic settings on,
    with the user's own values, and off."""
    X = lambda f: 96 + (math.log10(f) - math.log10(20)) / 3 * (1200 - 96 - 40)
    Y = lambda v: 76 + (90 - v) / 50 * (720 - 76 - 84)
    on = lambda fn, f: (X(f), Y(fn(f)))
    left, right, tgt = truth["chans"][0], truth["chans"][1], truth["tgt"]
    where = {"L at 100 Hz": on(left, 100), "L at 1 kHz": on(left, 1000), "R at 5 kHz": on(right, 5000),
             "R at 300 Hz": on(right, 300), "the target at 300 Hz": on(tgt, 300),
             "the target at 2 kHz": on(tgt, 2000), "a gap of the target": on(tgt, 52),
             "beside the curves": (600.0, 600.0), "outside the plot": (30.0, 300.0), "the title": (130.0, 36.0),
             "a dB grid line": (700.0, Y(45)), "below the plot": (600.0, 660.0)}
    setups = {"default": {}, "dashed is yours": {"dashed": False, "manual": ["dashed"]},
              "tolerance is yours": {"tol": 30, "manual": ["tol"]},
              "both are yours": {"tol": 45, "dashed": False, "manual": ["dashed", "tol"]},
              "automatic settings off": {"enabled": False}, "dashed on": {"dashed": True, "manual": ["dashed"]}}
    cases = []
    for place, (x, y) in where.items():
        for name, setup in setups.items():
            if name != "default" and place not in ("L at 100 Hz", "the target at 300 Hz", "a gap of the target"):
                continue
            for form in ("sample", "jpeg-50") if name == "default" else ("sample",):
                f = 0.6 if form.startswith("shrunk-60") else 1
                cases.append({"name": f"{place}, {name}, {form}", "form": form, "setup": setup,
                              "actions": [["click", x * f, y * f, None]]})
    # (with a hue, as Trace automatically picks: the orange curve's hue on the right channel's place picks nothing)
    cases.append({"name": "the left channel's hue at L", "form": "sample", "setup": {},
                  "actions": [["click", *where["L at 1 kHz"], 1]]})
    cases.append({"name": "the left channel's hue at R", "form": "sample", "setup": {},
                  "actions": [["click", *where["R at 5 kHz"], 1]]})
    cases.append({"name": "a click on each curve in turn, each in a new curve, the target last", "form": "sample",
                  "setup": {}, "actions": [["click", *where["L at 1 kHz"], None], ["add"],
                                           ["click", *where["R at 5 kHz"], None], ["add"],
                                           ["click", *where["the target at 2 kHz"], None], ["seed", -1],
                                           ["seed", "cur"]]})
    cases.append({"name": "a click on each curve of the JPEG, the target first", "form": "jpeg-50", "setup": {},
                  "actions": [["click", *where["the target at 2 kHz"], None], ["add"],
                              ["click", *where["L at 100 Hz"], None], ["add"],
                              ["click", *where["R at 300 Hz"], None]]})
    cases.append({"name": "a click again on the same curve extends it", "form": "shrunk-60", "setup": {},
                  "actions": [["click", where["L at 100 Hz"][0] * 0.6, where["L at 100 Hz"][1] * 0.6, None],
                              ["click", where["L at 1 kHz"][0] * 0.6, where["L at 1 kHz"][1] * 0.6, None]]})
    return cases


def edits():
    """The tools in a row on the sample graph: the steps of test_trace_core.py and more."""
    return [
        {"name": "Erase beside the picture, Erase all, Undo, Smooth, Undo, Redo", "form": "sample", "setup": {},
         "actions": [["auto"], ["auto"], ["erase", -50, 0, -10, 720], ["erase", 0, 0, 1200, 720], ["undo"],
                     ["smooth"], ["undo"], ["redo"], ["undo"], ["redo"], ["redo"]]},
        {"name": "Add a curve, names, select, remove, the last curve emptied", "form": "sample", "setup": {},
         "actions": [["auto"], ["add"], ["add"], ["remove", 1], ["select", 0], ["rename", 0, "  Left side  "],
                     ["add"], ["remove", 0], ["remove", 1], ["remove", 0], ["undo"], ["undo"], ["redo"], ["add"],
                     ["add"], ["add"], ["add"], ["add"], ["add"], ["add"], ["auto"]]},
        {"name": "Draw a drag, Erase a box, Clear, Smooth with no points", "form": "shrunk-75", "setup": {},
         "actions": [["press", 100.4, 200.2], ["draw", 100.4, 200.2, 160.6, 230.0], ["draw", 160.6, 230.0, 150.0, 260.0],
                     ["draw", 150.0, 260.0, 150.0, 270.0], ["draw", 880.0, 100.0, 1000.0, 120.0],
                     ["erase", 140, 210, 155, 300], ["erase", 300, 300, 310, 310], ["clear"], ["clear"],
                     ["smooth"], ["undo"], ["undo"], ["undo"], ["redo"]]},
        {"name": "Undo keeps 80 steps", "form": "shrunk-60", "setup": {},
         "actions": [["add"] for _ in range(5)] + [["remove", 1] for _ in range(4)]
         + [["press", 200.0 + i, 150.0] for i in range(80)] + [["undo"] for _ in range(82)] + [["redo"]],
         "brief": True},
        {"name": "Trace automatically at 6 curves", "form": "shrunk-75", "setup": {},
         "actions": [["auto"], ["auto"], ["auto"], ["add"], ["press", 300.0, 100.0], ["draw", 300.0, 100.0, 400.0, 110.0],
                     ["add"], ["press", 300.0, 120.0], ["draw", 300.0, 120.0, 400.0, 130.0], ["add"],
                     ["press", 300.0, 140.0], ["draw", 300.0, 140.0, 400.0, 150.0], ["auto"], ["select", 3], ["clear"],
                     ["auto"]]},
        {"name": "Trace automatically's target line marked, then traced over, renamed, cleared", "form": "sample",
         "setup": {}, "actions": [["auto"], ["auto"], ["auto"], ["mark", 2], ["select", 2], ["smooth"], ["undo"],
                                  ["rename", 2, "T"], ["mark", 2], ["erase", 0, 0, 300, 720], ["mark", 2],
                                  ["clear"], ["undo"], ["auto"]]},
    ]


def follows(tc, pictures):
    """follow() from fixed places, with colours picked there and given tolerances and tints."""
    out = []
    places = [("sample", 400, 300), ("sample", 700, 250), ("sample", 300, 370), ("jpeg-50", 400, 300),
              ("jpeg-50", 900, 300), ("shrunk-60-jpeg-50", 300, 200), ("blurred", 500, 300)]
    for form, x, y in places:
        rgb, jpeg = pictures[form]
        t = setup_tracer(tc, rgb, jpeg, {})
        for dx, dy in ((0, 0), (3, -2), (-4, 4)):
            for hue in (None, 1, 4):
                c = t.pick_colour(x + dx, y + dy, hue)
                out.append({"kind": "pick", "form": form, "x": x + dx, "y": y + dy, "hue": hue,
                            "colour": None if c is None else [int(v) for v in c]})
        c = t.pick_colour(x, y)
        if c is None:
            continue
        grey = (int(round(sum(c) / 3)),) * 3
        for colour in (c, grey):
            for dashed, tol, tint in ((None, None, 0), (True, None, 0), (False, 33.3, 0), (True, 20.0, 10),
                                      (False, 80, 25), (True, 128, -5)):
                g = t.follow(x, float(y) + 0.4, tuple(int(v) for v in colour), dashed=dashed, tol=tol, tint=tint)
                rec = None
                if g is not None:
                    ks = sorted(g)
                    rec = {"n": len(g), "first": ks[0], "last": ks[-1],
                           "crc": zlib.crc32(np.array([[k, g[k]] for k in ks], "<f8").tobytes())}
                out.append({"kind": "follow", "form": form, "x": x, "y": full(float(y) + 0.4),
                            "colour": [int(v) for v in colour], "dashed": dashed,
                            "tol": None if tol is None else full(tol), "tint": tint, "got": rec})
    return out


def hues(tc, rnd):
    colours = [(0, 0, 0), (255, 0, 0), (0, 255, 0), (0, 0, 255), (255, 255, 0), (255, 0, 255), (0, 255, 255),
               (232, 116, 59), (47, 158, 91), (136, 136, 136), (255, 128, 0), (128, 255, 0), (1, 0, 0), (0, 1, 0),
               (0, 0, 1), (255, 254, 254), (100, 100, 99), (255, 0, 1)]
    colours += [tuple(rnd.randrange(256) for _ in range(3)) for _ in range(300)]
    arr = np.array(colours, np.int32)
    bins = tc.Tracer.hue_bins(arr)
    return [[*map(int, c), int(tc.Tracer.hue_bin(*c)), int(b)] for c, b in zip(colours, bins)]


def comp_of(tw, vals, name="Harman IE 2019.txt"):
    """trace_window's compensation through a stand-in for the window: the target's curve read as the preview gives
    it, and the note."""
    box = lambda data, n: SimpleNamespace(currentData=lambda: data, count=lambda: n)
    win = SimpleNamespace(shows=box("difference", 4), comp=box(name, 3),
                          page=SimpleNamespace(svc=SimpleNamespace(call=lambda path, body: {"vals": vals}), S={}))
    return tw.TraceWindow.compensation(win)


def saving(tc, tw, pictures):
    """points, file_text, outputs and gaps_text on the sample graph traced (L, R, and the target as L2)."""
    rgb, jpeg = pictures["sample"]
    t = setup_tracer(tc, rgb, jpeg, {})
    for _ in range(3):
        t.auto_trace()
    vals = [5 * math.sin(i / 30) + i / 100 - 3 for i in range(480)]
    comp, note = comp_of(tw, vals)
    comp_at = [[full(f), full(comp(f))] for f in (10, 20, 20.5, 100, 1000, 1234.5, 19999, 20000, 20200, 30000)]
    points = []
    ranges = [("20", "20000"), ("30", "15000"), ("", ""), ("0", "0"), ("1000", "900"), ("5000", "5100"),
              (" 100 ", "200.5"), ("20", "1e9"), ("nan", "inf")]
    for ppo in (12, 24, 48, 96):
        for fmin, fmax in ranges:
            for with_comp in (False, True):
                if with_comp and (ppo, fmin) not in ((48, "20"), (12, "30"), (96, "")):
                    continue
                t.v.update(ppo=ppo, fmin=fmin, fmax=fmax)
                rec = {"ppo": ppo, "fmin": fmin, "fmax": fmax, "comp": with_comp}
                try:
                    pts, gaps = t.points(t.curves[0]["ys"], comp if with_comp else None)
                    text = t.file_text(pts, note if with_comp else "")
                    rec.update(n=len(pts), crc=zlib.crc32(np.array(pts, "<f8").tobytes()),
                               text_crc=zlib.crc32(text.encode()), gaps=[[full(a), full(b)] for a, b in gaps])
                    if (ppo, fmin, with_comp) in ((48, "20", False), (12, "30", True)):
                        rec["text"] = text
                except ValueError as e:
                    rec["error"] = str(e)
                points.append(rec)
    t.v.update(ppo=48, fmin="20", fmax="20000")
    # (gaps: parts of the left channel erased)
    t.cur = 0
    t.erase(300, 0, 345, 720)
    t.erase(600, 0, 641, 720)
    t.erase(800, 0, 839, 720)
    pts, gaps = t.points(t.curves[0]["ys"])
    gapped = {"gaps": [[full(a), full(b)] for a, b in gaps], "crc": zlib.crc32(np.array(pts, "<f8").tobytes()),
              "n": len(pts)}
    t.undo()
    t.undo()
    t.undo()
    outputs = []

    def out_case(name, prepare, only_current=False, comp_on=False, name_arg=None):
        """outputs() after the changes `prepare` names (labels, a curve marked as the target line, the selected curve,
        curves emptied, a curve cut to 25 columns, values of the boxes), then everything as it was."""
        saved = [(dict(c), c["ys"].copy()) for c in t.curves], t.cur, dict(t.v)
        prepare()
        rec = {"name": name, "prepare": prepare.kw, "only_current": only_current, "comp": comp_on, "name_arg": name_arg,
               "labels": [c["label"] for c in t.curves], "targets": [bool(c.get("target")) for c in t.curves],
               "v_name": t.v["name"], "cur": t.cur}
        try:
            outs = t.outputs(only_current, comp if comp_on else None, note if comp_on else "", name=name_arg)
            rec["outs"] = [{"file": o["file"], "label": o["label"], "text_crc": zlib.crc32(o["text"].encode()),
                            "gaps": [[full(a), full(b)] for a, b in o["gaps"]]} for o in outs]
            rec["gaps_text"] = t.gaps_text(outs)
        except ValueError as e:
            rec["error"] = str(e)
        outputs.append(rec)
        curves, t.cur, v = saved
        t.curves = []
        for c, ys in curves:
            c["ys"] = ys
            t.curves.append(c)
        t.v.clear()
        t.v.update(v)

    def setter(**kw):
        def go():
            for k, v in kw.items():
                if k == "labels":
                    for c, l in zip(t.curves, v):
                        c["label"] = l
                elif k == "target":
                    t.curves[v]["target"] = True
                elif k == "cur":
                    t.cur = v
                elif k == "empty":
                    for i in v:
                        t.curves[i]["ys"][:] = np.nan
                elif k == "few":
                    ys = t.curves[v]["ys"]
                    keep = ys.copy()
                    ys[:] = np.nan
                    ys[500:525] = keep[500:525]
                else:
                    t.v[k] = v
        go.kw = kw
        return go
    out_case("three curves", setter())
    out_case("three curves, no name", setter(name=""))
    out_case("three curves, a name of odd characters", setter(name='  <My>: "IEM"/\\|?*  '))
    out_case("a name given", setter(), name_arg="Given name")
    out_case("labels alike in another case", setter(labels=["l", "L", "R"]))
    out_case("labels of odd characters and none", setter(labels=["A/B", "", " ? "]))
    out_case("the target line marked", setter(target=2))
    out_case("the target line marked, it selected alone", setter(target=2, cur=2), only_current=True)
    out_case("the selected curve only", setter(cur=1), only_current=True)
    out_case("a target added back", setter(), comp_on=True)
    out_case("one curve too short of several", setter(few=1))
    out_case("one curve too short of several, no label", setter(few=1, labels=["L", "", "L2"]))
    out_case("one curve too short alone", setter(few=0, empty=[1], target=2))
    out_case("no curve with points", setter(empty=[0, 1], target=2, cur=1))
    out_case("the selected curve empty", setter(empty=[1], cur=1), only_current=True)
    out_case("no dB value", setter(d1=""))
    out_case("the range outside the curve", setter(fmin="20", fmax="20.5"))
    out_case("few points per octave", setter(ppo=12, fmin="1000", fmax="3000"))
    return {"comp_vals": [full(v) for v in vals], "comp_note": note, "comp_at": comp_at, "points": points,
            "gapped": gapped, "outputs": outputs}


def what_words(tc, tw, pictures):
    """trace_window's what_words for each type of graph and curves, through a stand-in for the window."""
    rgb, jpeg = pictures["sample"]
    t = setup_tracer(tc, rgb, jpeg, {})
    states = {"one curve": [["auto"]], "two curves": [["auto"], ["auto"]],
              "a curve and the target line": [["auto"], ["auto"], ["auto"], ["remove", 1], ["mark", 1]],
              "two curves and the target line": [["auto"], ["auto"], ["auto"], ["mark", 2]],
              "nothing traced": []}
    out = []
    box = lambda data, n: SimpleNamespace(currentData=lambda: data, count=lambda: n)
    for name, actions in states.items():
        t = setup_tracer(tc, rgb, jpeg, {})
        for a in actions:
            act(t, a)
        for kind, _words in tw.SHOWS:
            for chosen, count in ((None, 0), (None, 2), ("Harman IE 2019.txt", 2)):
                win = SimpleNamespace(t=t, shows=box(kind, 4), comp=box(chosen, count))
                out.append({"state": name, "actions": actions, "kind": kind, "chosen": chosen is not None,
                            "targets": count > 0, "words": tw.TraceWindow.what_words(win)})
    return {"cases": out, "shows": [list(s) for s in tw.SHOWS]}


def main():
    from fixtures_common import app_copy, from_copy, write_fixture
    from record_tracer_pictures import qt_session
    # (the sample graph's labels are drawn in Arial: Qt's offscreen platform has no fonts of its own, so it takes
    # Windows' folder, read only)
    os.environ["QT_QPA_FONTDIR"] = os.path.join(os.environ.get("WINDIR", r"C:\\Windows"), "Fonts")
    qt_session()
    with app_copy() as app:
        from ui import trace_core as tc, trace_window as tw
        from_copy(app, tc, tw)
        rnd = random.Random(SEED)
        pictures = {name: (picture(name), jpeg) for name, jpeg in FORMS}
        img, truth, truth_values = truths(tw)
        drawn = tw.rgb_of(img)
        if not np.array_equal(drawn, pictures["sample"][0]):
            raise SystemExit("the sample graph drawn here isn't its saved picture (another font?): nothing recorded")
        data = {"forms": [[n, j] for n, j in FORMS], "truth": truth_values}
        auto = []
        for name, _jpeg in FORMS:
            rec, t = run_case(tc, pictures, {"name": f"Trace automatically on {name}", "form": name,
                                             "actions": [["auto"]] * 4}, last_rows=name == "sample")
            rec["points"] = []
            for c in t.curves:
                try:
                    pts, gaps = t.points(c["ys"])
                    rec["points"].append({"crc": zlib.crc32(np.array(pts, "<f8").tobytes()), "n": len(pts)})
                except ValueError as e:
                    rec["points"].append({"error": str(e)})
            auto.append(rec)
            print(name, [s["said"] for s in rec["steps"]], flush=True)
        data["auto"] = auto
        # (test_grey_target_in_a_jpeg: the JPEG with the clean sample's lines and values)
        clean = setup_tracer(tc, *pictures["sample"], {})
        tj = tc.Tracer()
        tj.load(pictures["jpeg-50"][0], "Sample IEM (JPEG)", True)
        tj.cal, tj.v["d1"], tj.v["d2"], tj.v["f1"], tj.v["f2"] = (dict(clean.cal), clean.v["d1"], clean.v["d2"],
                                                                 clean.v["f1"], clean.v["f2"])
        steps = []
        for _ in range(3):
            said = tj.auto_trace()
            steps.append({"said": said, "state": state(tj)})
        grey = [c for c in tj.curves if c["colour"] and max(c["colour"]) - min(c["colour"]) < 45]
        data["jpeg_grey"] = {"cal": [full(clean.cal[k]) for k in ("y1", "y2", "x1", "x2")], "steps": steps,
                             "grey": None if not grey else tj.curves.index(grey[0])}
        data["clicks"] = [run_case(tc, pictures, c)[0] for c in clicks(truth)]
        data["edits"] = [run_case(tc, pictures, c)[0] for c in edits()]
        data["follows"] = follows(tc, pictures)
        data["hues"] = hues(tc, rnd)
        data["saving"] = saving(tc, tw, pictures)
        data["what_words"] = what_words(tc, tw, pictures)
        write_fixture(OUT, data)


if __name__ == "__main__":
    main()
