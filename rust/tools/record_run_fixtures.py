"""Records crafted runs of Best fit that fit.json lacks, as fixtures the Rust fit crate's run is checked against
(rust/fit/tests/fixtures/run.json). Run it again after a change to how the app runs Best fit (about a minute):

    ".venv\\Scripts\\python.exe" rust\\tools\\record_run_fixtures.py
    ".venv\\Scripts\\python.exe" rust\\tools\\record_run_fixtures.py --self-test     its own checks (no fits)

It works on a temporary copy of the app as the tag python-final has it (fixtures_common.py: never your files,
settings, Equalizer APO or registry) and calls the app's own functions (eq.pipeline, settings), each run with one
fitting worker (AUTOEQSTUDIO_MAX_WORKERS=1): a growing run's tasks share the count where one of them reached the
target, so with one worker a run gives the same results every time (inventory 6, section 4).

run.json holds:
- curves: the name of the curves in fit.json the runs and checks work on (the app's sample as Calculate loads it);
  the recorder stops when they aren't fit.json's (record fit.json first).
- runs: small runs on those curves, as fit.json's runs hold them (settings, the dB the measurement was moved by,
  every result, the pick, the first and last progress lines): a task that stops once more filters stop helping (the
  plateau: its lowest ear error not 0.02 dB lower over 6 counts, from 8 filters), and a measurement 20,000 dB below
  the target with boosts allowed up to 40,000 dB, where no start can be fitted, so the run's one result is an EQ
  with no filters. runs_not_as_named() checks that they do what their names say.
- check_run: settings a run refuses before it fits, each with the words Calculate shows (None: accepted): every
  from/to pair in the wrong order, the fit range's two messages, your bands with no frequency, too many EQs.
"""
import copy
import json
import os
import sys
import time

from fixtures_common import Checks, app_copy, from_copy, write_fixture
from record_fit_fixtures import OUT as FIT_JSON, curve_files, plain, results_table

OUT = os.path.join(os.path.dirname(FIT_JSON), "run.json")
PLATEAU = "the app's sample, filters only up to 200 Hz: a task stops once more filters stop helping"
NO_PLACE = "the app's sample 20,000 dB below the target, boosts up to 40,000 dB: no filter can be placed"
TOP = 16  # (the plateau run's most filters)


def run_specs():
    """(what, the settings given, settings put in after with_auto, dB the measurement is moved by)."""
    one = {"best_fit.fight_penalty": [0.01]}  # (one penalty: no setting takes it since 1.7.16)
    # (the plateau: the largest difference lies above 200 Hz, where no filter may go, so the ear error stops coming
    # down)
    return [
        (PLATEAU, {"mode": "best_fit", "auto": {"enabled": False}, "scoring": {"pick": "audible"},
                   "best_fit": {"filter_counts": list(range(1, TOP + 1)), "freq_range": [20, 200], "gain_max": [6],
                                "q_max": [2]}}, one, 0.0),
        (NO_PLACE, {"mode": "best_fit", "auto": {"enabled": False}, "scoring": {"pick": "lowest"},
                    "best_fit": {"filter_counts": [1, 2], "q_max": [2, 5]}},
         {"best_fit.gain_min": -40000, "best_fit.gain_max": [40000]}, -20000.0),
    ]


def check_cases():
    """(what, settings put in after with_auto({"mode": "best_fit"})) for pipeline.check_run."""
    many = lambda n: [1 + 0.5 * i for i in range(1, n + 1)]
    return [
        ("the defaults: accepted", {}),
        ("Filters from above Filters up to", {"best_fit.freq_range": [16000, 20]}),
        ("Gain from above the smallest boost limit", {"best_fit.gain_min": 7, "best_fit.gain_max": [6, 9]}),
        ("Q from at the smallest Q limit", {"best_fit.q_min": 1, "best_fit.q_max": [1, 2]}),
        ("Q from with many digits", {"best_fit.q_min": 0.123456789, "best_fit.q_max": [0.1]}),
        ("the high shelf's frequencies the wrong way round", {"best_fit.high_shelf_freq": [16000, 1000]}),
        ("the sliders' range empty", {"best_fit.bands.gain_min": 0, "best_fit.bands.gain_max": 0}),
        ("Fit from above Fit up to", {"scoring.band_hz": [10005, 10000]}),
        ("Fit from at Fit up to", {"scoring.band_hz": [1000, 1000]}),
        ("a fit range between two points of the curves", {"scoring.band_hz": [19900, 19950]}),
        ("a fit range above the curves", {"scoring.band_hz": [30000, 40000]}),
        ("a fit range below the curves, in fractions of a hertz", {"scoring.band_hz": [0.5, 0.75]}),
        ("your bands with no frequency", {"best_fit.layout": "bands", "best_fit.bands.freqs": []}),
        ("your bands: accepted", {"best_fit.layout": "bands", "best_fit.bands.freqs": [100, 1000]}),
        ("too many EQs: 36 boost limits, 30 Q limits, 2 penalties",
         {"best_fit.gain_max": many(36), "best_fit.q_max": many(30)}),
        ("2,000 EQs: accepted", {"best_fit.gain_max": many(25), "best_fit.q_max": many(40)}),
    ]


def runs_not_as_named(runs):
    """Why the runs don't do what their names say, or []: the plateau run's task stopped after 8 to 15 filters without
    reaching the target; the other's one result has no filters."""
    by_name = {r["what"]: r for r in runs}
    wrong = []
    plateau, none = by_name.get(PLATEAU), by_name.get(NO_PLACE)
    if plateau is None or none is None:
        return [f"{w}: not among the runs" for w in (PLATEAU, NO_PLACE) if w not in by_name]
    res = plateau["results"]
    n = [row[res["columns"].index("rows")] for row in res["rows"]] if "rows" in res["columns"] else []
    if not (n and 8 <= max(n) < TOP and plateau["pick_case"] == "best"):
        wrong.append(f"{PLATEAU}: counts {n}, picked as {plateau['pick_case']!r}")
    res = none["results"]
    rows = [dict(res["same"], **dict(zip(res["columns"], row))) for row in res["rows"]]
    if not (len(rows) == 1 and rows[0]["rows"] == 0 and rows[0]["filters"] == []):
        wrong.append(f"{NO_PLACE}: {len(rows)} results")
    return wrong


def main():
    os.environ["AUTOEQSTUDIO_MAX_WORKERS"] = "1"  # (each run's own pool: one worker)
    t_start = time.perf_counter()
    with open(FIT_JSON, encoding="utf-8") as fh:
        fit = json.load(fh)
    with app_copy() as app:
        import numpy as np
        from eq import engines, pipeline, settings
        from_copy(app, engines, pipeline, settings)
        device, target = os.path.basename(app.tool.SAMPLE_DEVICE), os.path.basename(app.tool.SAMPLE_TARGET)
        folder = os.path.join(app.samples, "measurements", device)
        cfg = settings.with_auto({"mode": "best_fit"})
        curves, _, _ = pipeline.load(cfg, os.path.join(app.samples, "targets", target),
                                     [os.path.join(folder, n) for n in curve_files(folder)])
        name = f"{device} | {target}"
        theirs = fit["curves"].get(name)
        mine = {k: np.asarray(curves[k], float).tolist() for k in ("meas", "target")}
        if theirs != mine or fit["grid"] != np.asarray(curves["f"], float).tolist():
            raise SystemExit(f"the sample's curves are not fit.json's {name!r} (record fit.json first): nothing recorded")
        runs = []
        for what, user, then, shift in run_specs():
            run_cfg = settings.with_auto(copy.deepcopy(user))
            for path, value in then.items():
                settings.set_path(run_cfg, path, copy.deepcopy(value))
            moved = dict(curves, meas=np.asarray(curves["meas"], float) + shift)
            calls = []
            res = pipeline.run_mode("best_fit", run_cfg, moved,
                                    lambda d, t, m="", calls=calls: calls.append([d, t, m]))
            runs.append(plain({"what": what, "settings": run_cfg, "shift": shift,
                               "results": results_table(res["results"], pipeline.result_summary),
                               "pick": res["pick"]["id"], "best": res["best"]["id"], "pick_case": res.get("pick_case"),
                               "progress": [calls[0], calls[-1]]}))
            print(f"{what}: {len(res['results'])} results ({time.perf_counter() - t_start:.1f} s in all)", flush=True)
        wrong = runs_not_as_named(runs)
        if wrong:
            raise SystemExit(f"runs that don't do what their names say: {'; '.join(wrong)}: nothing recorded")
        checks = []
        for what, then in check_cases():
            case_cfg = settings.with_auto({"mode": "best_fit"})
            for path, value in then.items():
                settings.set_path(case_cfg, path, copy.deepcopy(value))
            try:
                pipeline.check_run("best_fit", case_cfg, curves)
                words = None
            except ValueError as e:
                words = str(e)
            checks.append({"what": what, "set": plain(then), "words": words})
        write_fixture(OUT, {"made_by": "rust/tools/record_run_fixtures.py", "curves": name, "runs": runs,
                            "check_run": checks})
    print(f"the whole recording took {(time.perf_counter() - t_start) / 60:.1f} min", flush=True)


def self_test():
    """The recorder's own checks, in about a second, with no copy and no fit (exit code 1 when one fails)."""
    t = Checks()
    with open(OUT, encoding="utf-8") as fh:
        fx = json.load(fh)
    wrong = runs_not_as_named(fx["runs"])
    t.check("run.json's runs do what their names say (a plateau stop between 8 and 15 filters, a run with no filter "
            "placed)", not wrong, wrong)
    said = {c["what"]: c["words"] for c in fx["check_run"]}
    accepted = sorted(w for w, words in said.items() if words is None)
    t.check("run.json's check_run cases: each refused with words, but the three that say accepted",
            accepted == sorted(w for w, _ in check_cases() if w.endswith("accepted")) and len(said) == len(check_cases()),
            accepted)
    t.end("All the run recorder's checks passed.")


if __name__ == "__main__":
    if sys.argv[1:] == ["--self-test"]:
        self_test()
    elif sys.argv[1:]:
        raise SystemExit(f"not understood: {sys.argv[1:]} (the start of record_run_fixtures.py says how it is run): "
                         "nothing run")
    main()
