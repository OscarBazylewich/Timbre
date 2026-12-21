"""Records Best fit as the Python app does it, as the fixtures the Rust fit crate is checked against
(rust/fit/tests/fixtures/fit.json). Run it again after a change to how the app fits (about 8 minutes on 8 worker
processes, with other programs building beside it: measured 2026-12-19):

    ".venv\\Scripts\\python.exe" rust\\tools\\record_fit_fixtures.py [--workers N]
    ".venv\\Scripts\\python.exe" rust\\tools\\record_fit_fixtures.py --sample          times a few of its fits only
    ".venv\\Scripts\\python.exe" rust\\tools\\record_fit_fixtures.py --again NAME ...  runs these runs again and
                                                                                        compares them with fit.json
    ".venv\\Scripts\\python.exe" rust\\tools\\record_fit_fixtures.py --starts          records fit.json's "starts"
                                                                                        only (about 10 seconds), the
                                                                                        rest kept byte for byte
    ".venv\\Scripts\\python.exe" rust\\tools\\record_fit_fixtures.py --self-test       its own checks (no fits)

It works on a temporary copy of the app as the tag python-final has it (fixtures_common.py: never your files,
settings, Equalizer APO or registry) and calls the app's own functions (eq.pipeline, engines, autoset, layouts,
settings).
The fits run in at most 8 worker processes (--workers; other programs build on this PC too), and each whole run with
one fitting worker of its own (AUTOEQSTUDIO_MAX_WORKERS=1): its growing fits share the count where one of them
reached the target, so with several workers which counts are made depends on timing. With one, a run gives the same
results every time (inventory 6, section 4).

fit.json holds:
- grid, curves: the frequency grid and the curves each fit works on (the measurement and the target as Calculate
  loads them, the rig conversion included), at full precision: they are the fits' inputs.
- bench: the fit's core, as rust-fit's bench.py "ref" recorded it (.claude\\notes\\framework-2026-12-15): the 4 sample
  measurements against the 2 sample targets (8 problems), the tasks of the automatic settings of the app's sample
  (each boost limit x Q limit x penalty, peaking filters only) and 3 more with shelves, each grown from 1 to 16
  filters with no early stop; per task and count the error of the EQ (RMS over the fit range, dB). A Rust fit is
  compared with these errors, not value by value.
- params_to_filters: the fit's parameters made filters (merges, rounding, the 0.1 dB floor): for each number of
  filters, bench cases where filters were merged or dropped and one where none was, then crafted ones.
- shelf_q, bounds: the shelves' Q range and the fit's bounds for chosen limits.
- runs: whole runs as Calculate makes them (fits_snapshot.py of 2026-12-04, brought up to date: run_mode, describe
  and device_settings as they are now; its run of the "scratch" build is left out, as that build is not ported):
  the automatic settings on every sample pair; EQ apps with limits; every fixed-band layout; settings by hand, the
  app's sample with each pick (one stops at the target, one doesn't stop early); a range outside an EQ app's;
  Peace's 31 bands; your own bands. Each with its settings, the automatic values and notes, the words of Settings
  to try, the progress, every result (its filters and scores), the pick, and the pick made again under other
  choices of Best result. Results: "same" holds what every result of the run shares, "columns" names the values of
  each row of "rows".
- device_settings: Best fit's settings kept within each EQ app's limits, for each pair of shelves and 3 lists of
  filter counts, with the number of fits each makes.
- layouts: the layout table (each layout's line in the list, its bands, band counts, sliders and limits).
- starts: a few tasks grown as the app grows them (_grow_run), with every least-squares fit they made: its count, its
  filters' types, its start, where it ended, its cost, how many residuals it took and SciPy's status (or the
  numerical trouble the app passed over); at some starts the residual and the Jacobian too, at full precision. The
  Rust fit is checked against them step by step: each count's starts, the residual and the Jacobian bit for bit,
  each fit from Python's start. start_cases() says what each case shows.
"""
import copy
import json
import math
import os
import subprocess
import sys
import time
from concurrent.futures import FIRST_COMPLETED, ProcessPoolExecutor, wait

from fixtures_common import (NO_WINDOW, ROOT, TAG_COMMIT, Checks, app_copy, faults, from_copy, num, stops,
                             worker_copy, write_fixture)

OUT = os.path.join(ROOT, "rust", "fit", "tests", "fixtures", "fit.json")
TOP = 16  # the bench's filter counts, 1 to TOP (bench.py's "top")
MOST_WORKERS = 8
# the two runs of the app's sample by hand, and the number of filters at which it reaches the target (measured:
# fit.json, 2026-12-19); runs_not_as_named() checks that they do what their names say
STOPS = "by hand | the app's sample, audible: stops at the target"
NO_STOP = "by hand | the app's sample, lowest error: no early stop"
REACH_AT = 11
# what result_summary() holds that is a result's own (never moved into a run's "same")
OWN = ("filters", "preamp", "rms", "ear", "ear_at", "n_filters", "max_q", "max_boost")
SCORES = ("preamp", "rms", "ear", "ear_at")  # (worked out from the curves: 7 places; the rest are as the app has them)
# the keys of Best fit's settings that a device's limits change (layouts.device_settings)
FIT_KEYS = ("filter_counts", "freq_range", "gain_min", "gain_max", "q_min", "q_max", "low_shelf", "high_shelf")
# the pick made again under other choices of Best result and Same sound below (engines.pick)
PICKS = [{"pick": "lowest"}, {"pick": "audible", "ear_db": 0.1}, {"pick": "audible", "ear_db": 0.5},
         {"pick": "audible", "ear_db": 1.0},
         {"pick": "audible", "ear_db": 0.25, "priority": ["max_q", "n_filters", "max_boost"]},
         {"pick": "audible", "ear_db": 0.25, "priority": ["max_boost", "max_q", "n_filters"]}]
# the cases of fit.json's "starts" (start_cases()), by what each shows; starts_not_as_named() checks that they do
SHELVES = "the app's sample with both shelves: the shelves' starts"
ALL_STEPS = "the app's sample at the narrowest limits: fits that take all their 600 steps"
NARROW = "the sample's measurement against the other target, Q up to 20: a new filter a fifth of an octave wide"
HOLE = "the app's sample with a 20,000 dB hole from 1 to 1.414 kHz: a start there hits numerical trouble"
MODEL = "the app's sample scored from 1 to 2 kHz with both shelves: residuals and Jacobians"
GROW_NFEV = 600  # (engines.GROW_NFEV: the most residuals of a fit)
# a new filter's Q when the error is narrower than a fifth of an octave (engines._grow_run)
FLOOR_Q = math.sqrt(2 ** 0.2) / (2 ** 0.2 - 1)


def run_specs(devices, targets, sample):
    """Every whole run: (name, measurement folder, target file, the settings given, as the page sends them).
    sample: the app's sample pair (its measurement folder and target)."""
    first = (devices[0], targets[0])
    out = [(f"auto | {d} | {t}", d, t, {"mode": "best_fit"}) for d in devices for t in targets]
    # EQ apps with limits, and fixed bands, with both shelves asked for (an app without shelves drops them). (Each
    # was also run with the lowest error picked in 2026-12-04's snapshot: no task reaches the target within these
    # apps' limits, so those runs made the same results; the lowest error's pick is among each run's "picks".)
    for key in ("moondrop_free_dsp", "voicemeeter", "minidsp_2x4hd", "fxsound", "other_graphic_10"):
        out.append((f"eq_app {key} | audible", *first, {"mode": "best_fit", "eq_app": key,
                                                        "best_fit": {"low_shelf": True, "high_shelf": True}}))
    # every other fixed-band layout: only the gains, on the sliders' steps
    for key in ("other_graphic_15", "other_graphic_31", "spotify", "foobar2000", "eqmac_advanced", "apple_music",
                "soundcore"):
        out.append((f"eq_app {key} | audible", *first, {"mode": "best_fit", "eq_app": key}))
    hand = {"mode": "best_fit", "auto": {"enabled": False}}
    # (the app's sample reaches the target with REACH_AT filters, at the widest limits: with the audible pick every
    # task stops there, before the last count; with the lowest error none stops early)
    reach = {"filter_counts": list(range(1, 13)), "gain_max": [9, 10], "q_max": [3, 5]}
    out += [
        (STOPS, *sample, dict(hand, scoring={"pick": "audible"}, best_fit=reach)),
        (NO_STOP, *sample, dict(hand, scoring={"pick": "lowest"}, best_fit=reach)),
        ("by hand | grow, lowest error", *first, dict(hand, scoring={"pick": "lowest"}, best_fit={
            "filter_counts": [2, 4, 6], "gain_max": [6, 9], "q_max": [2, 3], "low_shelf": True, "high_shelf": False})),
        # (the early stop on settings that stay as they are, both shelves, and another sample rate)
        ("by hand | audible, both shelves, 44.1 kHz", *first, dict(hand, site={"sample_rate": 44100}, best_fit={
            "filter_counts": list(range(1, 9)), "gain_max": [6, 9], "q_max": [2, 4], "low_shelf": True,
            "high_shelf": True})),
        # (your frequency range outside the app's becomes the app's own; gain and Q held to its limits)
        ("by hand | outside Moondrop Free DSP's ranges", *first, dict(hand, eq_app="moondrop_free_dsp", best_fit={
            "filter_counts": [3, 6, 12], "freq_range": [12000, 20000], "gain_min": -16, "gain_max": [6],
            "q_min": 0.1, "q_max": [12, 27]})),
        # (an app whose bands hold its shelves too: 31 bands, 29 peaking filters with both shelves)
        ("auto | Peace, both shelves", *first, {"mode": "best_fit", "eq_app": "peace",
                                               "best_fit": {"low_shelf": True, "high_shelf": True}}),
        ("auto | your own bands", *first, {"mode": "best_fit", "eq_app": "other_bands", "best_fit": {"bands": {
            "freqs": [60, 250, 1000, 4000, 12000], "q": 1.0, "gain_min": -10, "gain_max": 8, "step": 0.5}}}),
    ]
    return out


def longest_first(job):
    """The longest jobs first, so the workers end together: runs that grow EQs with the automatic settings, then the
    bench's tasks and the EQ apps' runs, then the short runs (fixed bands, settings by hand)."""
    kind, s = job
    if kind == "bench" or s[0].startswith(("eq_app moondrop", "eq_app voicemeeter", "eq_app minidsp")):
        return 1
    return 0 if s[0].startswith("auto |") and "your own bands" not in s[0] else 2


# ---------------------------------------------------------------- in the worker processes
_APP = None


def worker_start(base, top, source):
    """A worker process: the parent's copy (fixtures_common.worker_copy)."""
    global _APP
    _APP = worker_copy(base, top, source)


def bench_job(job):
    """One bench task grown from 1 to TOP filters: the fitted parameters at every count (bench.py's grow_keep)."""
    import numpy as np
    from eq import engines
    t0 = time.perf_counter()
    curves = {k: np.array(v, float) for k, v in job["curves"].items()}
    engines.bestfit_worker_init(curves, job["band"], job["fs"], job["penalties"], None)
    kept, real = [], engines._params_to_filters

    def keep(types, x, lb=None, ub=None):
        kept.append(np.array(x, float).tolist())
        return real(types, x, lb, ub)
    engines._params_to_filters = keep
    try:
        engines._grow_run(job["task"])
    finally:
        engines._params_to_filters = real
    return {"kept": kept, "seconds": time.perf_counter() - t0, "faults": faults(_APP)}


def run_job(spec):
    """One whole run as Calculate makes it (service._run_job, then pipeline.run_mode with one fitting worker)."""
    import numpy as np
    from eq import autoset, engines, layouts, pipeline, settings
    t0 = time.perf_counter()
    name, device, target, user = spec
    cfg = settings.with_auto(copy.deepcopy(user))
    folder = os.path.join(_APP.samples, "measurements", device)
    meas = [os.path.join(folder, n) for n in curve_files(folder)]
    curves, meas_texts, _ = pipeline.load(cfg, os.path.join(_APP.samples, "targets", target), meas)
    out = {"name": name, "measurements": device, "target": target, "user": user,
           "rig": {"state": curves["rig"].get("state"), "applied": bool(curves["rig"].get("applied"))}}
    if cfg["auto"]["enabled"]:  # (as service._run_job: the automatic values for these curves)
        an = autoset.analyse(cfg, curves, meas_texts)
        plan = autoset.plan(cfg, an, "best_fit")
        autoset.apply(cfg, plan["values"])
        out.update(analysis=an, auto_values=plan["values"], notes=plan["notes"])
    calls = []
    res = pipeline.run_mode("best_fit", cfg, curves, lambda d, t, m="": calls.append([d, t, m]))
    bf = cfg["best_fit"]
    fixed = layouts.is_fixed(bf["layout"])
    dev = None if fixed else layouts.device_settings(bf)
    band = cfg["scoring"]["band_hz"]
    picks = []
    for p in PICKS:
        chosen, best, case = engines.pick(res["results"], dict(cfg["scoring"], **p), curves, band)
        picks.append({"scoring": p, "pick": chosen["id"], "best": best["id"], "case": case})
    out.update(settings=cfg, fit_settings=dev, describe=autoset.describe(cfg),
               describe_short=autoset.describe_short(cfg), fit_count=None if fixed else engines.fit_count(dev),
               grows=None if fixed else engines.grows(dev),
               # (a growing run's progress between its first and last words depends on when they're asked for)
               progress=calls if fixed else [calls[0], calls[-1]],
               results=results_table(res["results"], pipeline.result_summary), pick=res["pick"]["id"],
               best=res["best"]["id"], pick_case=res.get("pick_case"), picks=picks)
    out["curves"] = {"f": np.asarray(curves["f"], float).tolist(), "meas": np.asarray(curves["meas"], float).tolist(),
                     "target": np.asarray(curves["target"], float).tolist()}
    return {"run": out, "seconds": time.perf_counter() - t0, "faults": faults(_APP)}


def curve_files(folder):
    return sorted(n for n in os.listdir(folder) if n.lower().endswith((".txt", ".csv")))


def plain(v):
    """A value of the app's (numpy numbers too) as JSON has it."""
    if isinstance(v, dict):
        return {k: plain(x) for k, x in v.items()}
    if isinstance(v, (list, tuple)):
        return [plain(x) for x in v]
    if isinstance(v, bool) or v is None or isinstance(v, str):
        return v
    if isinstance(v, int):
        return int(v)
    return num(v, None) if not hasattr(v, "item") else plain(v.item())


def results_table(results, summary):
    rows = []
    for i, r in enumerate(results):
        s = dict(summary(r), fight=r.get("fight"))  # (result_summary leaves the penalty out; the ids follow it)
        if s.pop("id") != i:
            raise SystemExit("a run's results are not in the order of their ids")
        rows.append(s)
    keys = list(dict.fromkeys(k for r in rows for k in r))
    same = {k: rows[0].get(k) for k in keys if k not in OWN and all(r.get(k) == rows[0].get(k) for r in rows)}
    cols = [k for k in keys if k not in same]

    def value(k, v):
        if k == "filters":
            return [[f["type"], plain(f["freq"]), plain(f["gain"]), plain(f["q"])] for f in v]
        return num(v) if k in SCORES else plain(v)
    return {"same": plain(same), "columns": cols, "rows": [[value(k, r.get(k)) for k in cols] for r in rows]}


# ---------------------------------------------------------------- in this process
def spread(items, k):
    """k of the items, the middle one of each of k equal parts (all of them when there are no more than k)."""
    return [items[(2 * i + 1) * len(items) // (2 * k)] for i in range(k)] if len(items) > k else list(items)


def crafted_cases():
    """(what, types, x, lb, ub) of _params_to_filters: merges and their limits, rounding at halves, the 0.1 dB floor."""
    lg, ln = math.log10, math.log
    pk = lambda *fs: [v for f, g, q in fs for v in (lg(f), g, ln(q))]
    lim = lambda n, lo=-12.0, hi=9.0: ([lg(20), lo, ln(0.5)] * n, [lg(16000), hi, ln(5)] * n)
    out = [
        ("two at one place, merged", ["PK", "PK"], pk((1000, 3, 1), (1000, 2, 1)), *lim(2)),
        ("two at one place, past the boost limit: kept as two", ["PK", "PK"], pk((1000, 6, 1), (1000, 6, 1)), *lim(2)),
        ("two at one place, past the cut limit: kept as two", ["PK", "PK"], pk((1000, -10, 1), (1000, -5, 1)), *lim(2)),
        ("near alike (0.014 octave, Q 4 % apart), merged", ["PK", "PK"], pk((1000, 2, 1), (1010, 1.5, 1.04)), *lim(2)),
        ("0.029 octave apart, kept", ["PK", "PK"], pk((1000, 2, 1), (1020, 1.5, 1)), *lim(2)),
        ("Q 6 % apart, kept", ["PK", "PK"], pk((1000, 2, 1), (1000, 1.5, 1.06)), *lim(2)),
        ("three in a row, merged into one", ["PK"] * 3, pk((1000, 1, 1), (1005, 1, 1), (1010, 1, 1)), *lim(3)),
        ("a shelf and a peak at one place, kept", ["LSQ", "PK"], pk((100, 2, 0.7), (100, 2, 0.7)), *lim(2)),
        ("out of order, sorted by frequency", ["PK"] * 3, pk((8000, 3, 2), (100, -4, 1), (1000, 2, 3)), *lim(3)),
        ("no limits given: merged past 9 dB", ["PK", "PK"], pk((1000, 6, 1), (1000, 6, 1)), None, None),
        ("gains at the 0.1 dB floor", ["PK"] * 6,
         pk((100, 0.04, 1), (200, 0.05, 1), (400, -0.05, 1), (800, 0.15, 1), (1600, 0.25, 1), (3200, 0.35, 1)), *lim(6)),
        ("halves: frequency, gain and Q", ["PK"] * 4,
         pk((1000.5, 2.675, 2.675), (1001.5, -2.25, 1.005), (20.5, 0.45, 0.125), (15999.5, 8.85, 4.995)), *lim(4)),
        ("merged into nothing: under 0.1 dB after the merge", ["PK", "PK"], pk((500, 1.0, 2), (500, -0.96, 2)), *lim(2)),
        ("no filters", [], [], [], []),
    ]
    return out


def start_cases(sample, other):
    """fit.json's "starts" cases: (what, the bench problem, the scored range (None: the bench's), the bench task, what
    is changed in it, the filters it grows to, a hole in the measurement (from Hz, to Hz, dB) or None, the fits whose
    residual and Jacobian are noted). sample: the app's sample problem; other: its measurement against the other
    target."""
    return [
        (SHELVES, sample, None, 38, {}, 2, None, []),
        (ALL_STEPS, sample, None, 35, {}, 6, None, []),
        (NARROW, other, None, 0, {"q_max": 20.0}, 4, None, []),
        # (the start in the hole: a boost of about 20,000 dB, too large for a filter's numbers (10^500); the gain
        # limit lets it through)
        (HOLE, sample, None, 0, {"gain_max": 40000.0}, 1, (1000.0, 1414.0, -20000.0), []),
        # (a narrow scored range keeps the matrices small: a count's first start with the shelves at 0 dB, one with
        # every filter fitted, and one whose new filter starts at its Q limit)
        (MODEL, sample, [1000, 2000], 38, {}, 2, None, [0, 2, 3]),
    ]


def grow_fits(engines, curves, band, fs, penalties, task):
    """Every least-squares fit of one task grown as the app grows it (engines._grow_run), in order: its count, its
    filters' types and its start (x0); then where it ended (x), its cost, its residuals (nfev) and SciPy's status, or
    the numerical trouble the app passed over."""
    import numpy as np
    import scipy.optimize
    engines.bestfit_worker_init(curves, band, fs, penalties, None)
    fits, real = [], scipy.optimize.least_squares

    def noted(fun, x0, **kw):
        types = kw["args"][0]
        fit = {"n": types.count("PK"), "types": list(types), "x0": np.asarray(x0, float).tolist()}
        fits.append(fit)
        try:
            sol = real(fun, x0, **kw)
        except (np.linalg.LinAlgError, ValueError) as e:
            fit["trouble"] = f"{type(e).__name__}: {e}"
            raise
        fit.update(x=sol.x.tolist(), cost=float(sol.cost), nfev=int(sol.nfev), status=int(sol.status))
        return sol
    scipy.optimize.least_squares = noted  # (_grow_run takes it from scipy.optimize at each call)
    try:
        engines._grow_run(task)
    finally:
        scipy.optimize.least_squares = real
    return fits


def record_starts(engines, problems, tasks, penalties, band, fs, sample, other):
    """fit.json's "starts" (start_cases()), on the bench's curves and penalties."""
    import numpy as np
    by_name = dict(problems)
    out = []
    for what, name, scored, t, change, top, hole, model_at in start_cases(sample, other):
        c = by_name[name]
        curves = {k: np.array(c[k], float) for k in ("f", "meas", "target")}
        if hole:
            lo, hi, db = hole
            curves["meas"][(curves["f"] >= lo) & (curves["f"] <= hi)] += db
        task = dict(tasks[t], **change, counts=list(range(1, top + 1)))
        scored = scored or band
        fits = grow_fits(engines, curves, scored, fs, penalties, task)
        engines.bestfit_worker_init(curves, scored, fs, penalties, None)
        engines._bf["mu"] = task["fight"]
        model = []
        for i in model_at:
            x0, types = np.array(fits[i]["x0"], float), tuple(fits[i]["types"])
            model.append({"fit": i, "residual": engines._residual(x0, types).tolist(),
                          "jacobian": engines._jacobian(x0, types).tolist()})
        engines._bf["last"] = None
        out.append({"what": what, "curves": name, "hole": list(hole) if hole else None, "band": scored, "fs": fs,
                    "penalties": penalties, "task": task, "fits": fits, "model": model})
        print(f"starts: {what}: {len(fits)} fits", flush=True)
    return plain(out)


def starts_not_as_named(starts):
    """Why fit.json's "starts" don't do what their cases' names say, or []: the shelves start at 105 Hz and 10 kHz, 0 dB,
    Q 0.7 (within their bounds by 1e-9); a fit takes all its 600 steps; a new filter starts a fifth of an octave wide,
    below Q up to; the start in the hole hits numerical trouble and the other place of its count fits; the residuals
    and Jacobians are noted."""
    by_what = {c["what"]: c for c in starts}
    wrong = [f"{w}: not among the cases" for w in (SHELVES, ALL_STEPS, NARROW, HOLE, MODEL) if w not in by_what]

    def near(got, want):
        return all(abs(g - w) <= 1e-8 for g, w in zip(got, want)) and len(got) == len(want)
    if SHELVES in by_what:
        first = by_what[SHELVES]["fits"][0]
        x0 = first["x0"]
        if first["types"] != ["LSQ", "PK", "HSQ"] or not (near(x0[:3], [math.log10(105), 0, math.log(0.7)])
                                                         and near(x0[6:], [4.0, 0, math.log(0.7)])):
            wrong.append(f"{SHELVES}: the first fit starts at {x0}")
    if ALL_STEPS in by_what and not any(f.get("nfev") == GROW_NFEV and f.get("status") == 0
                                        for f in by_what[ALL_STEPS]["fits"]):
        wrong.append(f"{ALL_STEPS}: no fit took {GROW_NFEV} steps")
    if NARROW in by_what:
        case = by_what[NARROW]
        lows = 1 if case["task"]["shelves"]["low"] else 0
        qs = [math.exp(f["x0"][3 * (lows + f["n"] - 1) + 2]) for f in case["fits"]]
        if case["task"]["q_max"] <= FLOOR_Q or not any(abs(q - FLOOR_Q) <= 1e-9 for q in qs):
            wrong.append(f"{NARROW}: no new filter starts with Q {FLOOR_Q:.4f}: {qs}")
    if HOLE in by_what:
        fits = by_what[HOLE]["fits"]
        if not (fits and "trouble" in fits[0] and any(f["n"] == 1 and "x" in f for f in fits[1:])):
            wrong.append(f"{HOLE}: the fits were {[f.get('trouble', f.get('cost')) for f in fits]}")
    if MODEL in by_what:
        model = by_what[MODEL]["model"]
        if len(model) < 3 or any(len(m["residual"]) != len(m["jacobian"]) for m in model):
            wrong.append(f"{MODEL}: {len(model)} residuals and Jacobians")
    return wrong


def add_starts(starts, inputs):
    """fit.json's "starts" put in place of the ones it holds (or added at its end); every other part kept byte for
    byte. inputs: what the starts were recorded on, as fit.json holds it ({"grid": the grid, "curves": {name: curves},
    "bench": {key: value}}): fit.json's own, or the Rust checks would build other fits from it."""
    with open(OUT, encoding="utf-8") as fh:
        old_text = fh.read()
    old = json.loads(old_text)

    def text(data):
        return json.dumps(data, ensure_ascii=False, separators=(",", ":"), allow_nan=False)
    if text(old) != old_text:
        raise SystemExit("fit.json doesn't read back as it was written, so its parts couldn't be kept byte for byte: "
                         "nothing recorded")
    differ = (["grid"] if old.get("grid") != inputs["grid"] else []) + [
        f"curves {n}" for n, c in inputs["curves"].items() if old.get("curves", {}).get(n) != c] + [
        f"bench {k}" for k, v in inputs["bench"].items() if old.get("bench", {}).get(k) != v]
    if differ:
        raise SystemExit(f"fit.json's {', '.join(differ)} are not what the starts were recorded on (record the whole "
                         "of it again): nothing recorded")
    kept = text({k: v for k, v in old.items() if k != "starts"})
    write_fixture(OUT, dict({k: v for k, v in old.items() if k != "starts"}, starts=starts))
    with open(OUT, encoding="utf-8") as fh:
        new_text = fh.read()
    if not new_text.startswith(kept[:-1] + ',"starts":'):
        raise SystemExit("fit.json's other parts changed as its starts were written: put back the fit.json of git")
    print(f"fit.json: {len(old_text) // 1024} KB before, {len(new_text) // 1024} KB now; every other part as it was",
          flush=True)


def parse_args(args):
    """(worker processes, --sample, the run names --again takes, or None, --starts) from the command line. Stops,
    before anything runs, on a word it doesn't know, on --workers without a number, on --again without a run name (it
    would compare nothing and pass), and on --starts with another choice."""
    workers, sample, again, starts, i = MOST_WORKERS, False, None, False, 0
    while i < len(args):
        if args[i] == "--workers":
            n = args[i + 1] if i + 1 < len(args) else ""
            if not (n.isascii() and n.isdigit() and int(n) > 0):
                raise SystemExit(f"--workers needs a number of worker processes (at most {MOST_WORKERS} are used): "
                                 "nothing run")
            workers, i = min(MOST_WORKERS, int(n)), i + 2
        elif args[i] == "--sample":
            sample, i = True, i + 1
        elif args[i] == "--starts":
            starts, i = True, i + 1
        elif args[i] == "--again":
            i += 1
            names = []
            while i < len(args) and not args[i].startswith("--"):
                names.append(args[i])
                i += 1
            if not names:
                raise SystemExit("--again needs the names of the runs to run again (the names in fit.json's runs): "
                                 "nothing run")
            again = list(dict.fromkeys((again or []) + names))
        else:
            raise SystemExit(f"not understood: {args[i]!r} (the start of record_fit_fixtures.py says how it is run): "
                             "nothing run")
    if starts and (sample or again is not None):
        raise SystemExit("--starts records fit.json's starts only: run it without --sample and --again: nothing run")
    return workers, sample, again, starts


def runs_not_as_named(runs):
    """Why the two runs of the app's sample by hand don't do what their names say, or []: STOPS is picked as having
    reached the target, every task stopped after REACH_AT filters, before its last count; NO_STOP made every count of
    every task."""
    by_name = {r["name"]: r for r in runs}
    wrong = []
    for name, stops_at_target in ((STOPS, True), (NO_STOP, False)):
        run = by_name.get(name)
        if run is None:
            wrong.append(f"{name}: not among the runs")
            continue
        res, counts = run["results"], run["settings"]["best_fit"]["filter_counts"]
        n = [row[res["columns"].index("n_filters")] for row in res["rows"]]
        last = REACH_AT if stops_at_target else max(counts)
        made = run["fit_count"] * len([c for c in counts if c <= last])
        if ((run["pick_case"] == "target") != stops_at_target or (last < max(counts)) != stops_at_target
                or max(n, default=0) != last or len(n) != made):
            wrong.append(f"{name}: picked as {run['pick_case']!r}, {len(n)} results up to {max(n, default=0)} filters")
    return wrong


def main():
    workers, sample, again, starts_only = parse_args(sys.argv[1:])
    os.environ["AUTOEQSTUDIO_MAX_WORKERS"] = "1"  # (every run's own pool: one worker; the processes inherit it)
    t_start = time.perf_counter()
    with app_copy() as app:
        import numpy as np
        from eq import autoset, engines, layouts, pipeline, settings
        from_copy(app, autoset, engines, layouts, pipeline, settings)
        devices = sorted(os.listdir(os.path.join(app.samples, "measurements")))
        targets = sorted(n for n in os.listdir(os.path.join(app.samples, "targets")) if n.lower().endswith(".csv"))
        meas_of = {d: [os.path.join(app.samples, "measurements", d, n)
                       for n in curve_files(os.path.join(app.samples, "measurements", d))] for d in devices}

        # ---- the bench's tasks: the automatic settings of the app's sample (app_copy.py's), as bench.py's setup()
        sample_device = os.path.basename(app.tool.SAMPLE_DEVICE)
        sample_target = os.path.basename(app.tool.SAMPLE_TARGET)
        cfg = settings.with_auto({"mode": "best_fit"})
        curves, texts, _ = pipeline.load(cfg, os.path.join(app.samples, "targets", sample_target),
                                         meas_of[sample_device])
        autoset.apply(cfg, autoset.plan(cfg, autoset.analyse(cfg, curves, texts), "best_fit")["values"])
        bf = layouts.device_settings(cfg["best_fit"])
        counts = sorted({n for n in bf["filter_counts"] if n <= TOP})
        lo, hi = bf["freq_range"]
        none = {"low": False, "high": False, "low_freq": bf["low_shelf_freq"], "high_freq": bf["high_shelf_freq"]}
        tasks = [{"counts": counts, "freq_low": lo, "freq_high": hi, "gain_min": bf["gain_min"], "gain_max": g,
                  "q_min": bf["q_min"], "q_max": q, "shelves": none, "stop_ear": None, "fight": fp}
                 for g in sorted(bf["gain_max"], reverse=True) for q in sorted(bf["q_max"], reverse=True)
                 for fp in engines.fight_penalties(bf)]
        tasks += [dict(tasks[0], shelves=dict(none, low=a, high=b)) for a, b in ((True, False), (False, True),
                                                                                (True, True))]
        penalties = {"gain_penalty": bf["gain_penalty"], "fight_penalty": engines.fight_penalties(bf)[0],
                     "treble_guard": bf["treble_guard"]}
        band, fs = cfg["scoring"]["band_hz"], cfg["site"]["sample_rate"]
        base_cfg = settings.with_auto({"mode": "best_fit"})
        problems = []
        for d in devices:
            for t in targets:
                c, _, _ = pipeline.load(base_cfg, os.path.join(app.samples, "targets", t), meas_of[d])
                problems.append((f"{d} | {t}", c))
        sample_problem = f"{sample_device} | {sample_target}"
        other_problem = f"{sample_device} | {next(t for t in targets if t != sample_target)}"

        def starts_part():
            starts = record_starts(engines, problems, tasks, penalties, band, fs, sample_problem, other_problem)
            wrong = starts_not_as_named(starts)
            if wrong:
                raise SystemExit(f"starts that don't do what their names say: {'; '.join(wrong)}: nothing recorded")
            return starts
        if starts_only:
            by_name = dict(problems)
            add_starts(starts_part(), {
                "grid": np.asarray(curves["f"], float).tolist(),
                "curves": {n: {k: np.asarray(by_name[n][k], float).tolist() for k in ("meas", "target")}
                           for n in (sample_problem, other_problem)},
                "bench": plain({"band": band, "fs": fs, "penalties": penalties, "tasks": tasks})})
            print(f"the whole recording took {(time.perf_counter() - t_start) / 60:.1f} min", flush=True)
            return

        specs = run_specs(devices, targets, (sample_device, sample_target))
        jobs = [("run", s) for s in specs]
        jobs += [("bench", (p, i)) for p in range(len(problems)) for i in range(len(tasks))]
        jobs.sort(key=longest_first)
        if sample:  # (the app's sample pair: its automatic run, one by hand, 4 of its bench tasks)
            p0 = next(i for i, (n, _) in enumerate(problems) if n == f"{sample_device} | {sample_target}")
            keep = {f"auto | {sample_device} | {sample_target}", "by hand | grow, lowest error"}
            jobs = [j for j in jobs if (j[0] == "run" and j[1][0] in keep) or
                    (j[0] == "bench" and j[1][0] == p0 and j[1][1] in (0, len(tasks) // 3, 2 * len(tasks) // 3,
                                                                       len(tasks) - 1))]
        if again is not None:
            jobs = [j for j in jobs if j[0] == "run" and j[1][0] in again]
            if len(jobs) != len(again):
                raise SystemExit(f"no such run: {sorted(set(again) - {j[1][0] for j in jobs})}")
        print(f"{len(jobs)} jobs on {workers} worker processes; set up in {time.perf_counter() - t_start:.1f} s",
              flush=True)

        def bench_args(p, i):
            c = problems[p][1]
            return {"curves": {k: np.asarray(c[k], float).tolist() for k in ("f", "meas", "target")}, "band": band,
                    "fs": fs, "penalties": penalties, "task": tasks[i]}
        got, times = {}, {}
        with ProcessPoolExecutor(workers, initializer=worker_start, initargs=(app.base, app.top, app.source)) as pool:
            futures = {pool.submit(run_job, s) if kind == "run" else pool.submit(bench_job, bench_args(*s)): (kind, s)
                       for kind, s in jobs}
            pending = set(futures)
            while pending:
                done, pending = wait(pending, return_when=FIRST_COMPLETED)
                for f in done:
                    kind, s = futures[f]
                    r = f.result()
                    label = s[0] if kind == "run" else f"bench {problems[s[0]][0]}, task {s[1]}"
                    if r["faults"]:
                        pool.shutdown(wait=False, cancel_futures=True)  # (else the jobs not started yet run first)
                        raise SystemExit(f"{label}: {'; '.join(r['faults'])}: nothing recorded")
                    got[(kind, s[0] if kind == "run" else s)] = r
                    times[label] = round(r["seconds"], 1)
                    print(f"[{len(got)}/{len(jobs)}] {label}: {r['seconds']:.1f} s "
                          f"({(time.perf_counter() - t_start) / 60:.1f} min in all)", flush=True)
        if sample or again is not None:
            report_only(got, times, again, t_start)
            return

        grid = np.asarray(curves["f"], float).tolist()
        fx = {"made_by": "rust/tools/record_fit_fixtures.py", "python_final": TAG_COMMIT, "places": 7, "grid": grid,
              "curves": {}}

        def curves_key(name, c, rate=48000):
            """The curves' name in fx["curves"]: the files', the sample rate's too when it isn't 48 kHz, unless the
            same curves are there already (a sample rate leaves them as they are)."""
            entry = {"meas": np.asarray(c["meas"], float).tolist(), "target": np.asarray(c["target"], float).tolist()}
            if np.asarray(c["f"], float).tolist() != grid:
                raise SystemExit(f"{name}: the curves are not on the grid")
            if fx["curves"].get(name) == entry:
                return name
            key = name if rate == 48000 else f"{name} | {rate} Hz"
            if fx["curves"].setdefault(key, entry) != entry:
                raise SystemExit(f"{key}: two loads of the same files gave other curves")
            return key

        # ---- the bench: every task's error at every count, worked out by the app's own scoring
        fx["bench"] = {"sample": {"measurements": sample_device, "target": sample_target},
                       "band": band, "fs": fs, "penalties": penalties, "settings": bf, "top": TOP,
                       "tasks": tasks, "problems": []}
        cases = []
        for p, (pname, c) in enumerate(problems):
            f, m, t = (np.asarray(c[k], float) for k in ("f", "meas", "target"))
            errors = []
            for i, task in enumerate(tasks):
                sh = task["shelves"]
                errs = []
                for k, x in enumerate(got[("bench", (p, i))]["kept"]):
                    types = tuple((["LSQ"] if sh["low"] else []) + ["PK"] * counts[k] + (["HSQ"] if sh["high"] else []))
                    lb, ub, _ = engines._bounds(types, task)
                    filters = engines._params_to_filters(types, np.array(x, float), lb, ub)
                    errs.append(num(engines.rms_error(f, m + engines.eq_gain(f, filters, fs), t, band)))
                    cases.append((len(filters) < len(types), f"bench {pname}, task {i}, {counts[k]} filters", types,
                                  x, lb.tolist(), ub.tolist(), filters))
                errors.append(errs)
            in_band = (f >= band[0]) & (f <= band[1])
            fx["bench"]["problems"].append({"name": pname, "curves": curves_key(pname, c), "nb": int(in_band.sum()),
                                            "na": int(((f > band[1]) & (f <= engines.GUARD_TOP)).sum()),
                                            "rms": errors})

        # ---- _params_to_filters: for each number of filters, 3 of the bench's cases where filters were merged or
        # dropped and 1 where none was (spread over the problems and tasks), then the crafted ones
        special, others = [c for c in cases if c[0]], [c for c in cases if not c[0]]
        chosen = [c for group, k in ((special, 3), (others, 1)) for n in sorted({len(c[2]) for c in cases})
                  for c in spread([c for c in group if len(c[2]) == n], k)]
        fx["params_to_filters"] = [{"what": w, "types": list(ty), "x": x, "lb": lb, "ub": ub,
                                    "filters": [[q["type"], q["freq"], q["gain"], q["q"]] for q in fl]}
                                   for _, w, ty, x, lb, ub, fl in chosen]
        for what, types, x, lb, ub in crafted_cases():
            fl = engines._params_to_filters(tuple(types), np.array(x, float),
                                            None if lb is None else np.array(lb, float),
                                            None if ub is None else np.array(ub, float))
            fx["params_to_filters"].append({"what": "crafted: " + what, "types": types, "x": x, "lb": lb, "ub": ub,
                                            "filters": [[q["type"], q["freq"], q["gain"], q["q"]] for q in fl]})
        print(f"params_to_filters: {len(special)} bench cases merged or dropped filters, {len(others)} did not",
              flush=True)

        # ---- shelves' Q and the fit's bounds
        fx["shelf_q"] = [{"q_min": a, "q_max": b, "range": list(engines.shelf_q({"q_min": a, "q_max": b}))}
                         for a in (0.03, 0.2, 0.4, 0.5, 0.6, 0.7, 0.8, 1.0)
                         for b in (0.3, 0.4, 0.45, 0.6, 0.7, 1.0, 6.0, 27.0) if a < b]
        fx["bounds"] = []
        for task in (tasks[0], dict(tasks[0], q_min=0.8, q_max=6.0, freq_low=40, freq_high=10000, gain_min=-16)):
            types = ("LSQ", "PK", "PK", "HSQ")
            lb, ub, scale = engines._bounds(types, task)
            fx["bounds"].append({"types": list(types), "task": task, "lb": lb.tolist(), "ub": ub.tolist(),
                                 "scale": scale.tolist()})

        # ---- the whole runs
        fx["runs"] = []
        for s in specs:
            run = got[("run", s[0])]["run"]
            c = run.pop("curves")
            run["curves"] = curves_key(f"{s[1]} | {s[2]}", c, run["settings"]["site"]["sample_rate"])
            fx["runs"].append(run)

        # ---- device_settings for every EQ app with limits (fits_snapshot's 216 cases)
        base = settings.with_auto({})["best_fit"]
        fx["device_settings"] = {"base": base, "cases": []}
        for lay in sorted(layouts.DEVICES):
            for a in (False, True):
                for b in (False, True):
                    for fc in ([1], [3, 6, 20], list(range(1, 33))):
                        given = dict(base, layout=lay, low_shelf=a, high_shelf=b, filter_counts=fc)
                        dev = layouts.device_settings(given)
                        if set(dev) != set(given) or any(dev[k] != given[k] for k in dev if k not in FIT_KEYS):
                            raise SystemExit(f"device_settings changed more than {FIT_KEYS} for {lay}")
                        fx["device_settings"]["cases"].append(
                            {"layout": lay, "low_shelf": a, "high_shelf": b, "filter_counts": fc,
                             "out": {k: dev[k] for k in FIT_KEYS}, "fit_count": engines.fit_count(dev),
                             "grows": engines.grows(dev)})

        # ---- the layout table: each layout's line in the list, and what a fit takes from it
        fx["layouts"] = [dict(row, bands=list(layouts.FIXED[row["key"]][1:]) if row["key"] in layouts.FIXED else None,
                              counts={str(n): list(v) for n, v in layouts.COUNTS.get(row["key"], {}).items()} or None,
                              sliders=layouts.SLIDERS.get(row["key"]), device=layouts.DEVICES.get(row["key"]))
                         for row in layouts.listing()]
        fx["starts"] = starts_part()
        wrong = runs_not_as_named(fx["runs"])
        if wrong:
            raise SystemExit(f"runs that don't do what their names say: {'; '.join(wrong)}: nothing recorded")
        write_fixture(OUT, plain(fx))
    report_times(times, workers, t_start)


def report_only(got, times, again, t_start):
    if again is None:
        report_times(times, None, t_start)
        return
    with open(OUT, encoding="utf-8") as fh:
        recorded = {r["name"]: r for r in json.load(fh)["runs"]}
    different = []
    for (_, name), r in got.items():
        if name not in recorded:
            different.append(name + " (not in fit.json: record it first)")
            continue
        run = plain(r["run"])
        run.pop("curves")
        mine = dict(recorded[name])
        mine.pop("curves")
        if json.dumps(run, sort_keys=True) != json.dumps(mine, sort_keys=True):
            different.append(name)
    print("the same as fit.json:" if not different else "DIFFERENT from fit.json:", different or sorted(times),
          flush=True)
    sys.exit(1 if different else 0)


def report_times(times, workers, t_start):
    runs = sorted(((s, n) for n, s in times.items() if not n.startswith("bench ")), reverse=True)
    bench = [s for n, s in times.items() if n.startswith("bench ")]
    print("the longest runs:", ", ".join(f"{n} {s} s" for s, n in runs[:6]))
    if bench:
        print(f"bench tasks: {len(bench)}, {sum(bench):.0f} s of work, mean {sum(bench) / len(bench):.1f} s, "
              f"longest {max(bench):.1f} s")
    print(f"work: {sum(times.values()) / 60:.1f} min; the whole recording took "
          f"{(time.perf_counter() - t_start) / 60:.1f} min" + (f" on {workers} worker processes" if workers else ""))


def self_test():
    """The recorder's own checks, in about a second, with no copy and no fit (exit code 1 when one fails)."""
    t = Checks()
    t.check("the command line: --workers (at most 8 are used), --sample, --again and its names, --starts",
            parse_args([]) == (8, False, None, False)
            and parse_args(["--workers", "3", "--again", "a | b", "c", "a | b"]) == (3, False, ["a | b", "c"], False)
            and parse_args(["--again", "x", "--workers", "20", "--sample"]) == (8, True, ["x"], False)
            and parse_args(["--starts", "--workers", "2"]) == (2, False, None, True))
    t.check("--again with no run name stops before anything runs",
            stops(parse_args, ["--again"]) and stops(parse_args, ["--again", "--workers", "2"]))
    t.check("--starts with --sample or --again stops before anything runs",
            stops(parse_args, ["--starts", "--sample"]) and stops(parse_args, ["--again", "x", "--starts"]))
    t.check("a word it doesn't know, or --workers without a number, stops it before anything runs",
            all(stops(parse_args, a) for a in (["--agian", "x"], ["x"], ["--workers"], ["--workers", "0"],
                                               ["--workers", "two"], ["--workers", "-1"])))
    p = subprocess.run([sys.executable, "-X", "utf8", "-B", os.path.abspath(__file__), "--again"], capture_output=True,
                       text=True, encoding="utf-8", timeout=120, creationflags=NO_WINDOW)
    t.check("run with --again and no run name, it says why, makes no copy of the app and ends with exit code 1",
            p.returncode == 1 and "--again needs the names" in p.stderr and "Recycle Bin" not in p.stdout,
            f"exit code {p.returncode}: {(p.stdout + p.stderr).strip()[-300:]}")
    with open(OUT, encoding="utf-8") as fh:
        fx = json.load(fh)
    wrong = runs_not_as_named(fx["runs"])
    t.check(f"fit.json's runs of the app's sample do what their names say (the target reached with {REACH_AT} "
            "filters)", not wrong, wrong)
    wrong = starts_not_as_named(fx.get("starts", []))
    t.check("fit.json's starts do what their names say (the shelves' starts, a fit of 600 steps, a new filter a fifth "
            "of an octave wide, a start with numerical trouble, residuals and Jacobians)", not wrong, wrong)
    t.end("All the fit recorder's checks passed.")


if __name__ == "__main__":
    if sys.argv[1:] == ["--self-test"]:
        self_test()
    main()
