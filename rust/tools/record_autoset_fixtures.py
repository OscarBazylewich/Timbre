"""Records what the app's automatic settings do today, as the fixtures the Rust autoset crate is checked against
(rust/autoset/tests/fixtures/autoset.json). Run it again after a change to eq\\autoset.py (a few seconds):

    ".venv\\Scripts\\python.exe" -X utf8 rust\\tools\\record_autoset_fixtures.py
    ".venv\\Scripts\\python.exe" -X utf8 rust\\tools\\record_autoset_fixtures.py --self-test    its own checks

It works on a temporary copy of the app as the tag python-final has it (fixtures_common.py: never your files,
settings, Equalizer APO or registry) and calls the app's own functions (eq.autoset, eq.pipeline, eq.engines,
eq.settings, scipy.signal), its numbers as Python has them (the curves, the spread and the correction to 10 places),
so the Rust checks can be exact:
- peaks: SciPy's find_peaks (prominence 1) and peak_widths (half and full height) on seeded random walks, flat tops,
  ties and edges.
- file_tops: autoset._file_top of texts that try its regular expression (Unicode spaces and digits, one column,
  exponents, separators, nothing found, a number past any float).
- grid, curves, targets, devs and cases: autoset.analyse of every sample pair as Calculate loads them
  (pipeline.load: the rig conversion where it applies), and of odd curves made here (one file, data to 8 and to
  5 kHz, channels that disagree, four files that agree, a measurement on its target, a narrow peak, the bass far
  below): each with the curves it saw, the files' spread and the 1/12-octave correction it worked out (10 places;
  each kept once and named by an id), its key (analysis_key), its plan and auto_result (without the values, notes
  and analysis it repeats). Settings variants: your own Fit up to, Fit from above the automatic Fit up to, automatic
  settings off, a target adjustment, another sample rate.
- apps: plan and auto_result of two sample analyses for every EQ app (Your EQ app) and every layout.
- made_up, note_settings and notes: plan of made-up analyses (each kind of fit range, no peaks, no sharp peak, a Q
  past the ceiling, gains past their limits, the bass above and below) with settings that make every kind of note
  (EQ apps with and without shelves and limits, graphic layouts, FxSound, your own Fit from, Filters from and Q
  from), each by its place in those two lists.
- describe: describe and describe_short of the test file's settings (one EQ, one filter, penalties, the stop).
- timing: estimate and learn on a timing.json (each file's bytes after each run), and the factors read from damaged
  or hand-edited files; fmt_time of times around each of its limits.
Estimates are made with CORES CPU cores (performance.cores), so the worker count is the same on every PC; each
record keeps the workers Python counted.
"""
import copy
import json
import math
import os
import random
import sys

from fixtures_common import ROOT, Checks, app_copy, from_copy, num, write_fixture

OUT = os.path.join(ROOT, "rust", "autoset", "tests", "fixtures", "autoset.json")
CORES = 3
SAMPLE = ("Truthear GATe - B&K 5128, 10 seatings", "Diffuse field 5128 -1dB per octave (AutoEq).csv")
OTHER = ("Truthear Gate - 711 coupler (oratory1990)", "HMS II.3 AutoEq in-ear (AutoEq).csv")


def exact(xs):
    return [num(x, None) for x in xs]


def ten(xs):
    return [num(x, 10) for x in xs]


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


# ---------------------------------------------------------------- inputs made here
def peak_arrays(rng):
    """Arrays for find_peaks and peak_widths: random walks, flat tops, ties, edges, the empty and short ones."""
    out = []
    for n in (3, 5, 12, 60, 240):
        for scale in (0.4, 1.5, 5.0):
            x = [0.0]
            for _ in range(n - 1):
                x.append(x[-1] + rng.gauss(0, scale))
            out.append(x)
    out += [[], [1.0], [1.0, 2.0], [0, 1, 1, 1, 0], [0, 1, 1, 2, 2, 1, 0], [1, 1, 1, 1], [0, 2, 0, 2, 0], [3, 1, 3],
            [0, 1, 1, 0, 1, 1, 0], [0, 5, 5, 4, 5, 5, 0], [2, 1, 2, 1, 2], [0, 3, 3, 3, 3, 0, 3, 3, 0],
            [5, 0, 1, 0, 6, 0, 2, 0, 5], [0, 1.5, 0.5, 3, -1, 2.5, 2.5, 0], [0, 1, 1], [0, 2, 1, 2, 2],
            [0, 1, 1, 1], [3, 3, 1, 3, 3, 3]]
    for n in (20, 80):
        out.append([float(rng.randint(-3, 3)) for _ in range(n)])
    return [[float(v) for v in x] for x in out]


TOP_TEXTS = [
    "20 1\n20000 2\n", "  100\t5\n200,3\n", "1e3 5\n2E+4;1\n", "\u00a0300 2\n", "\u2003 400 2", "20\n30\n40\n",
    "abc\n50 x\n60 -1\n", "1.5e 4\n", "1.5.3 4\n", "12,5 3\n", "7e\u0663 2\n", "", "no numbers at all", "-20 5\n",
    "+30 5\n", ".5 5\n", "0 0\n0 1\n", "\x1c 70 1\n", "\r\n80 1\r\n90 2\r\n", "100 1\n\n\n200 2", "5\t\t\t-3\n",
    "1e999 5\n", "8000\t+1\n9000 .5\n7000 -2", "300 1 2 3\n\n   \n40000.5 4", "2e-1 5\n1E2\t\t;5",
    "\u0661\u0662 5\n33 5\n", "44 \u00a05\n", "55\u2028 6\n66 7",
]


def synthetic(seed, top=20000.0, lift=None, narrow=None, bass=0.0, noise=0.3):
    """A measurement file's text made here: 1/20-octave rows from 20 Hz up to `top`, two broad bumps, a seeded wobble
    of `noise` dB; lift (Hz, dB) raises everything above a frequency, narrow (Hz, dB) adds a peak one row wide, bass
    raises everything below 100 Hz."""
    rng = random.Random(seed)
    rows = []
    for i in range(201):
        f = 20.0 * 2 ** (i / 20)
        if f > top * 1.0001:
            break
        o = math.log2(f / 1000)
        db = 80 + 6 * math.exp(-((o - 1.5) / 0.6) ** 2) - 4 * math.exp(-((o + 2.5) / 0.8) ** 2) + rng.gauss(0, noise)
        if lift and f >= lift[0]:
            db += lift[1]
        if narrow and abs(f - narrow[0]) / narrow[0] < 0.017:  # (rows are 3.5 % apart: one row)
            db += narrow[1]
        if f < 100:
            db += bass
        rows.append(f"{f:.2f}\t{db:.2f}")
    return "Frequency\tdB\n" + "\n".join(rows) + "\n"


def odd_cases():
    """(what, measurement texts, target: a sample target's name or a text)."""
    t = SAMPLE[1]
    return [
        ("one file", [synthetic(1)], t),
        ("data to 8 kHz", [synthetic(2, top=8100), synthetic(3, top=8100)], t),
        ("data to 5 kHz", [synthetic(4, top=5200)], t),
        ("channels that disagree", [synthetic(5), synthetic(6, lift=(6000, 5.0))], t),
        ("four files that agree", [synthetic(7 + i, noise=0.1) for i in range(4)], t),
        ("a measurement on its target", [synthetic(11)], synthetic(11)),
        ("a very narrow peak", [synthetic(12, narrow=(3000, 15.0))], t),
        ("the bass far below the target", [synthetic(13, bass=-9.0), synthetic(14, bass=-9.0)], OTHER[1]),
    ]


def settings_variants():
    """(what, settings given) tried on the sample pair besides the defaults."""
    return [
        ("your own Fit up to", {"mode": "best_fit", "scoring": {"band_hz": [20, 16000]},
                                "auto": {"manual": ["scoring.band_hz.1"]}}),
        ("Fit from above the automatic Fit up to", {"mode": "best_fit", "scoring": {"band_hz": [12000, 20000]},
                                                    "auto": {"manual": ["scoring.band_hz.0"]}}),
        ("automatic settings off", {"mode": "best_fit", "auto": {"enabled": False}}),
        ("a target adjustment", {"mode": "best_fit", "target_adjust": {"tilt": -1.0, "bass_gain": 4.0}}),
        ("another sample rate", {"mode": "best_fit", "site": {"sample_rate": 96000}}),
    ]


# a made-up analysis (tests\eq\test_autoset.py's AN) and the changes the notes' cases make to it
AN = {"features": 12, "no_eq_rms": 3, "band_top": 10000, "band_why": "default", "n_files": 1, "unstable_from": None,
      "need_boost": 8, "boost_at": 3000, "need_cut": -6, "cut_at": 100, "q_need": 3, "q_at": 2000, "bass_step": 0,
      "treble_step": 0, "data_top": 20000, "agree_to": None}
AN_CHANGES = [
    {}, {"band_why": "agree", "band_top": 16000, "n_files": 4, "score_top": 16000},
    {"band_why": "data", "band_top": 8000, "data_top": 8500}, {"band_why": "data", "band_top": 5000, "data_top": 5300},
    {"band_why": "unstable", "band_top": 8000, "unstable_from": 8600, "n_files": 3},
    {"unstable_from": 5600, "n_files": 10, "treble_step": 4}, {"features": 0, "q_at": None, "q_need": 1.0},
    {"features": 1, "q_need": 1.2}, {"q_need": 25, "q_at": 7000}, {"q_need": 3.9}, {"need_boost": 40, "need_cut": -30},
    {"need_boost": 0.4, "need_cut": -0.2}, {"bass_step": -4}, {"bass_step": 3.04}, {"bass_step": 2.99},
    {"score_top": 12000}, {"score_top": 12001},
]
NOTE_SETTINGS = [
    {"mode": "best_fit"}, {"mode": "best_fit", "best_fit": {"layout": "app:moondrop_free_dsp"}},
    {"mode": "best_fit", "best_fit": {"layout": "app:minidsp_2x4hd"}},
    {"mode": "best_fit", "best_fit": {"layout": "app:minidsp_il_dsp"}}, {"mode": "best_fit", "eq_app": "hiby"},
    {"mode": "best_fit", "eq_app": "roon"}, {"mode": "best_fit", "best_fit": {"layout": "graphic_10"}},
    {"mode": "best_fit", "eq_app": "fxsound"}, {"mode": "best_fit", "auto": {"enabled": False}},
    {"mode": "best_fit", "scoring": {"band_hz": [12000, 20000]}, "auto": {"manual": ["scoring.band_hz.0"]}},
    {"mode": "best_fit", "best_fit": {"freq_range": [17000, 20000]}, "auto": {"manual": []}},
    {"mode": "best_fit", "best_fit": {"q_min": 4}, "auto": {"manual": []}},
    {"mode": "best_fit", "best_fit": {"q_min": 6}, "auto": {"manual": []}},
    {"mode": "best_fit", "best_fit": {"gain_max": [3], "q_max": [2]}, "auto": {"manual": ["best_fit.gain_max",
                                                                                          "best_fit.q_max"]}},
    {"mode": "best_fit", "scoring": {"pick": "lowest"}, "auto": {"manual": ["scoring.pick"]}},
]


def describe_settings():
    """The settings test_autoset.py describes (Best fit with one boost limit, one Q limit and one penalty, these
    over), with_auto first, then the changes, as the test makes them."""
    def short(**bf):
        return {"then": dict({"gain_max": [6], "q_max": [2], "fight_penalty": [0.01]}, **bf)}
    return [
        ("one growing EQ", {"mode": "best_fit"}, short(filter_counts=[4])),
        ("up to one", {"mode": "best_fit"}, short(filter_counts=[1])),
        ("no filter counts", {"mode": "best_fit"}, short(filter_counts=[])),
        ("grown, two penalties, an app's limits", {"mode": "best_fit"},
         short(filter_counts=[2, 3], layout="app:moondrop_free_dsp", fight_penalty=[0.003, 0.01])),
        ("grown, two penalties, the lowest error", {"mode": "best_fit", "scoring": {"pick": "lowest"}},
         short(filter_counts=[2, 3], layout="app:moondrop_free_dsp", fight_penalty=[0.003, 0.01])),
        ("graphic layout", {"mode": "best_fit"}, short(layout="graphic_10")),
        ("FxSound, automatic settings on", {"mode": "best_fit", "auto": {"enabled": True},
                                            "best_fit": {"layout": "app:fxsound"}}, {"then": {}}),
        ("FxSound, automatic settings off", {"mode": "best_fit", "auto": {"enabled": False},
                                             "best_fit": {"layout": "app:fxsound"}}, {"then": {}}),
        ("your bands", {"mode": "best_fit", "best_fit": {"layout": "bands"}}, {"then": {}}),
    ]


TIMES = [0, 0.4, 1.49, 1.5, 2.5, 3.5, 20, 89.4, 89.5, 89.6, 90, 120, 5399, 5400, 7200, 1e6, float("nan"),
         float("inf")]
TIMING_FILES = [
    '{"fit": 9.0}', '{"fit_k": true, "grow_k": "2"}', '[1, 2]', 'not json', '{"grow_k": 1e400}', '{"grow_k": NaN}',
    '{"fit_k": 2, "grow_k": 0.25, "other": 1}', '\ufeff{"grow_k": 3.5}', '{"grow_k": -1}', '{}', '',
]


# ---------------------------------------------------------------- recording
def record_peaks(rng, find_peaks, peak_widths, peak_prominences):
    out = []
    for x in peak_arrays(rng):
        allp, _ = find_peaks(x)
        prom = peak_prominences(x, allp)
        pk, pr = find_peaks(x, prominence=1.0)
        rec = {"x": exact(x), "maxima": [int(i) for i in allp], "prominences": exact(prom[0]),
               "left_bases": [int(i) for i in prom[1]], "right_bases": [int(i) for i in prom[2]],
               "peaks": [int(i) for i in pk], "kept": exact(pr["prominences"])}
        for rel in (0.5, 1.0):
            w = peak_widths(x, pk, rel_height=rel)
            rec[f"widths {rel}"] = [exact(a) for a in w]
        out.append(rec)
    return out


def main():
    rng = random.Random(20261221)
    with app_copy() as app:
        import numpy as np
        from scipy.signal import find_peaks, peak_prominences, peak_widths
        from eq import autoset, engines, eq_apps, inputs, layouts, pipeline, settings
        from_copy(app, autoset, engines, eq_apps, inputs, layouts, pipeline, settings)
        timing_path = os.path.join(app.base, "timing", "timing.json")
        os.makedirs(os.path.dirname(timing_path))
        autoset.TIMING_PATH = timing_path  # (the copy's own cache, in a folder of its own)

        def workers_of(cfg):
            return pipeline.workers(cfg)

        def auto_of(cfg, an, plan):
            """auto_result, without what the plan and the analysis already hold (checked the same here)."""
            got = plain(autoset.auto_result(copy.deepcopy(cfg), an))
            values, notes = (plan["values"], plan["notes"]) if cfg["auto"]["enabled"] else ({}, [])
            if got.pop("values") != values or got.pop("notes") != notes or got.pop("analysis") != plain(an):
                raise SystemExit("auto_result's values, notes or analysis aren't the plan's: nothing recorded")
            return dict(got, workers=workers_of(cfg))

        def with_cores(cfg):
            return dict(cfg, performance={"cores": CORES})

        peaks = record_peaks(rng, find_peaks, peak_widths, peak_prominences)
        tops = [[t, num(autoset._file_top(t), None)] for t in TOP_TEXTS]

        grid, curves_by, targets_by, devs, cases = None, {}, {}, {}, []

        def kept(table, prefix, value):
            """value's id in table: the one it has, or a new one."""
            for k, v in table.items():
                if v == value:
                    return k
            k = f"{prefix} {len(table) + 1}"
            table[k] = value
            return k

        def spread_of(c):
            f = np.asarray(c["f"])
            ch = [np.asarray(x) for x in c["channels"]]
            if len(ch) < 2:
                return None
            mid = (f >= 300) & (f <= 3000)
            m = np.array([x - (x[mid].mean() - ch[0][mid].mean()) for x in ch])
            return ten(autoset._smooth(m.std(axis=0), 1 / 3))

        def record(what, user, c, meas_texts, target_text, files=None, target=None, texts=False):
            nonlocal grid
            f = exact(c["f"])
            if grid is None:
                grid = f
            if f != grid:
                raise SystemExit(f"{what}: another grid: nothing recorded")
            cfg = settings.with_auto(copy.deepcopy(user))
            try:
                an = autoset.analyse(cfg, c, meas_texts)
                error = None
            except Exception as e:  # (recorded: the Rust analysis says the same words)
                an, error = None, str(e)
            cid = kept(curves_by, "curves", {"meas": ten(c["meas"]), "channels": [ten(ch) for ch in c["channels"]],
                                             "spread": spread_of(c)})
            tid = kept(targets_by, "target", ten(c["target"]))
            devs.setdefault(f"{cid} | {tid}", ten(autoset._smooth(np.asarray(c["target"]) - np.asarray(c["meas"]),
                                                                  1 / 12)))
            rec = {"what": what, "settings": user, "files": files, "target": target,
                   "texts": meas_texts if texts else None,
                   "target_text": target_text if (texts or target is None or c.get("_converted")) else None,
                   "curves": cid, "target_curve": tid, "tops": [num(autoset._file_top(t), None) for t in meas_texts],
                   "key": autoset.analysis_key(cfg, meas_texts, target_text), "analysis": plain(an), "error": error}
            if an is not None:
                rec["plan"] = plain(autoset.plan(cfg, an))
                rec["auto"] = auto_of(with_cores(cfg), an, rec["plan"])
            cases.append(rec)
            return an, cfg

        meas_root, target_root = os.path.join(app.samples, "measurements"), os.path.join(app.samples, "targets")
        sample_an = {}
        for device in sorted(os.listdir(meas_root)):
            names = sorted(n for n in os.listdir(os.path.join(meas_root, device))
                           if n.lower().endswith((".txt", ".csv")))
            paths = [os.path.join(meas_root, device, n) for n in names]
            for target in sorted(os.listdir(target_root)):
                variants = [("the defaults", {"mode": "best_fit"})]
                if (device, target) == SAMPLE:
                    variants += settings_variants()
                for label, user in variants:
                    cfg = settings.with_auto(copy.deepcopy(user))
                    c, mt, tt = pipeline.load(cfg, os.path.join(target_root, target), paths)
                    c["_converted"] = tt != inputs.read_text(os.path.join(target_root, target))
                    an, _ = record(f"{device} | {target} | {label}", user, c, mt, tt, files=[device, names],
                                   target=target)
                    if label == "the defaults":
                        sample_an[(device, target)] = an

        for what, texts, target in odd_cases():
            user = {"mode": "best_fit"}
            cfg = settings.with_auto(copy.deepcopy(user))
            if target.endswith(".csv"):
                tt = inputs.read_text(os.path.join(target_root, target))
                name = target
            else:
                tt, name = target, None
            c = engines.load_curves(cfg, texts, tt)
            record(what, user, c, texts, tt, target=name, texts=True)

        # every EQ app and every layout, on two sample analyses
        apps = []
        for pair in (SAMPLE, OTHER):
            an = sample_an[pair]
            users = [{"mode": "best_fit", "eq_app": key} for key in settings.CHOICES["eq_app"]]
            users += [{"mode": "best_fit", "best_fit": {"layout": lay}} for lay in settings.CHOICES["best_fit.layout"]]
            for user in users:
                cfg = settings.with_auto(copy.deepcopy(user))
                plan = plain(autoset.plan(cfg, an))
                apps.append({"pair": " | ".join(pair), "settings": user, "plan": plan,
                             "auto": auto_of(with_cores(cfg), an, plan)})

        # every kind of note: each made-up analysis with the plain settings and two EQ apps, each settings with four
        made_up = [dict(AN, **change) for change in AN_CHANGES]
        pairs = sorted({(a, s) for a in range(len(made_up)) for s in range(3)}
                       | {(a, s) for a in (0, 6, 8, 12) for s in range(len(NOTE_SETTINGS))})
        notes = []
        for a, s in pairs:
            cfg = settings.with_auto(copy.deepcopy(NOTE_SETTINGS[s]))
            plan = plain(autoset.plan(cfg, dict(made_up[a])))
            notes.append({"analysis": a, "settings": s, "plan": plan,
                          "auto": auto_of(with_cores(cfg), dict(made_up[a]), plan)})

        described = []
        for what, user, then in describe_settings():
            cfg = settings.with_auto(copy.deepcopy(user))
            cfg["best_fit"].update(copy.deepcopy(then["then"]))
            cfg["performance"]["cores"] = CORES
            said = {}
            for name, fn in (("short", autoset.describe_short), ("search", autoset.describe),
                             ("estimate", lambda c: num(autoset.estimate(c, "best_fit"), None))):
                try:
                    said[name] = fn(cfg)
                except Exception as e:  # (recorded as Python's words)
                    said[name] = f"error: {e}"
            described.append({"what": what, "settings": user, "then": then["then"], **said,
                              "workers": workers_of(cfg)})

        timing = record_timing(autoset, settings, sample_an[SAMPLE], timing_path, workers_of)
        times = [[num(s, None), autoset.fmt_time(s)] for s in TIMES]
        data = {"made_by": "rust/tools/record_autoset_fixtures.py", "cores": CORES, "peaks": peaks,
                "file_tops": tops, "grid": grid, "curves": curves_by, "targets": targets_by, "devs": devs,
                "cases": cases, "apps": apps, "made_up": made_up, "note_settings": NOTE_SETTINGS, "notes": notes,
                "describe": described, "timing": timing, "fmt_time": times}
        wrong = not_as_named(data)
        if wrong:
            raise SystemExit(f"cases that don't do what their names say: {'; '.join(wrong)}: nothing recorded")
        write_fixture(OUT, data)


def record_timing(autoset, settings, an, path, workers_of):
    """learn and estimate on a timing.json from none, then the factors of hand-edited and damaged files."""
    def cfg_of(user, plan=True):
        cfg = settings.with_auto(copy.deepcopy(user))
        if plan:
            autoset.apply(cfg, autoset.plan(cfg, an)["values"])
        cfg["performance"]["cores"] = CORES
        return cfg
    runs = {"the sample's automatic settings": cfg_of({"mode": "best_fit"}),
            "the lowest error": cfg_of({"mode": "best_fit", "scoring": {"pick": "lowest"},
                                        "auto": {"manual": ["scoring.pick"]}}),
            "FxSound": cfg_of({"mode": "best_fit", "eq_app": "fxsound"}),
            "a small run": cfg_of({"mode": "best_fit", "auto": {"enabled": False},
                                   "best_fit": {"filter_counts": [1, 2], "gain_max": [6], "q_max": [2]}}, plan=False)}

    def estimates():
        return {k: num(autoset.estimate(c, "best_fit"), None) for k, c in runs.items()}

    def file_text():
        if not os.path.exists(path):
            return None
        with open(path, "rb") as fh:
            return fh.read().decode("utf-8")
    steps = [{"learned": None, "seconds": None, "file": file_text(), "estimates": estimates()}]
    for name, seconds in (("the sample's automatic settings", 30.0), ("the lowest error", 200.0), ("FxSound", 0.3),
                          ("a small run", 50.0), ("the sample's automatic settings", 1e6),
                          ("the sample's automatic settings", 0.0), ("the lowest error", 31.7)):
        autoset.learn(runs[name], "best_fit", seconds)
        steps.append({"learned": name, "seconds": seconds, "file": file_text(), "estimates": estimates()})
    read = []
    for text in TIMING_FILES:
        with open(path, "w", encoding="utf-8") as fh:
            fh.write(text)
        k = autoset._timing_factors()
        read.append({"text": text, "factors": {x: num(v, None) for x, v in k.items()}, "estimates": estimates()})
    os.remove(path)
    return {"runs": {k: {"settings": plain(c), "workers": workers_of(c)} for k, c in runs.items()}, "steps": steps,
            "read": read}


def not_as_named(data):
    """Why the odd cases don't do what their names say, or []."""
    by = {c["what"]: c for c in data["cases"]}
    an = {k: (c["analysis"] or {}) for k, c in by.items()}
    wrong = []
    want = {"one file": lambda a: a.get("n_files") == 1 and a.get("unstable_from") is None,
            "data to 8 kHz": lambda a: a.get("band_why") == "data" and a.get("band_top") == 8000,
            "data to 5 kHz": lambda a: a.get("band_why") == "data" and a.get("band_top") == 5000,
            "channels that disagree": lambda a: a.get("band_why") == "unstable",
            "four files that agree": lambda a: a.get("band_why") == "agree",
            "a measurement on its target": lambda a: a.get("features") == 0 and a.get("q_at") is None,
            "a very narrow peak": lambda a: a.get("q_need", 0) > 8,
            "the bass far below the target": lambda a: abs(a.get("bass_step", 0)) >= 3}
    for what, ok in want.items():
        if not ok(an.get(what, {})):
            wrong.append(f"{what}: {an.get(what)}")
    return wrong


def self_test():
    """The recorder's own checks, in about a second, with no copy (exit code 1 when one fails)."""
    t = Checks()
    last = float(synthetic(2, top=8100).strip().splitlines()[-1].split("\t")[0])
    t.check("the made-up texts are as named: rows to their top, a narrow peak one row wide",
            8000 < last < 8100 and sum(a != b for a, b in zip(synthetic(1).splitlines(),
                                                              synthetic(1, narrow=(3000, 15.0)).splitlines())) == 1,
            last)
    t.check("the peak arrays repeat with the same seed",
            peak_arrays(random.Random(1)) == peak_arrays(random.Random(1)))
    if os.path.exists(OUT):
        with open(OUT, encoding="utf-8") as fh:
            fx = json.load(fh)
        wrong = not_as_named(fx)
        t.check("autoset.json's odd cases do what their names say", not wrong, wrong)
        plans = [c.get("plan") or {} for c in fx["cases"] + fx["notes"] + fx["apps"]]
        texts = {n["text"] for p in plans for n in p.get("notes", [])}
        t.check("autoset.json holds every kind of note", all(any(w in x for x in texts) for w in (
            "(default)", "stay consistent", "no measurement data", "diverge", "peaks/dips", "overall shape only",
            "(app limit)", "(also tries", "~Q", "no sharp peaks", "Low shelf on", "below target", "above target",
            "limits:", "Fewest filters", "Fewest bands", "Auto-adjusted", "your minimum")), sorted(texts)[:5])
    t.end("All the autoset recorder's checks passed.")


if __name__ == "__main__":
    if sys.argv[1:] == ["--self-test"]:
        self_test()
    elif sys.argv[1:]:
        raise SystemExit(f"not understood: {sys.argv[1:]} (the start of record_autoset_fixtures.py says how it is "
                         "run): nothing run")
    else:
        main()
