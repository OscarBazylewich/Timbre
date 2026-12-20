"""Records what the app does today with Make an EQ's settings, the EQ apps and the layouts, and the rules of the
settings boxes, as the fixtures the Rust eqset crate is checked against (rust/eqset/tests/fixtures/eqset.json). Run
it again after a change to eq\\settings.py, eq\\layouts.py, eq\\eq_apps.py or ui\\forms.py:

    ".venv\\Scripts\\python.exe" rust\\tools\\record_eqset_fixtures.py
    ".venv\\Scripts\\python.exe" rust\\tools\\record_eqset_fixtures.py --export-apps   writes rust\\eqset\\data\\eq_apps.json

--export-apps wrote the EQ apps' table once from eq_apps.py (2026-12-19): the JSON file is the table from then on,
edited by hand (an app added, a limit changed), and this recorder's fixtures check it against the Python app's.

It works on a temporary copy of the app as the tag python-final has it (fixtures_common.py: never your files,
settings, Equalizer APO or registry) and calls the app's own functions:
- eq.settings: the defaults and every table (limits, choices, pairs, names, the automatic and fixed settings);
  with_auto and clamp of test_settings.py's and edge_probe.py's bad settings, older settings files and seeded random
  ones; pair_wrong; load of files in each encoding, broken, of another kind, nested too deep and held by another
  program (the file kept aside, the words said); save's bytes.
- eq.eq_apps and eq.layouts: the listings, every app's summary, layout and band sets, every layout's name, line,
  band counts, bands and sliders, and device_settings of Best fit's settings on each EQ app with limits (the 216
  cases of fits_snapshot.py, and others that move each range past the app's).
- ui.forms and ui.eq_settings (J5: the rules of the settings boxes are Rust's): numbers and lists as the boxes show
  them, lists read ("4-10", "4, 6, 8"), the limits' words, a value's problem and its clamping; what a box does when
  you type in it, leave it or step it (Field._typed, _edit_finished, step_by); the steps of ↑ ↓, the drop-downs'
  words, and the words EqSettings.refresh sets around the boxes ("Adjusted: …", a fixed-band app's note, the fit
  range). The app's own methods run on stand-in boxes and widgets without Qt, so no window is made.
- Python's own rules that these words and values rely on: format(x, "g"), float() of a text, round(x, 6), str()
  and ==; and str() and repr() of texts holding characters that don't print (escaped as \\x85, \\u200b,
  \\U000e0001), quotes of both kinds and lone surrogates, alone and inside lists and objects.
The CPU cores' ceiling is os.cpu_count() when eq.settings loads: it is recorded as CPUS (12), not this PC's count.
The copy goes to the Recycle Bin at the end.
"""
import ast
import copy
import ctypes
import io
import json
import math
import os
import random
import sys
import tokenize
import types

from fixtures_common import ROOT, app_copy, faults, from_copy, write_fixture

OUT = os.path.join(ROOT, "rust", "eqset", "tests", "fixtures", "eqset.json")
APPS_OUT = os.path.join(ROOT, "rust", "eqset", "data", "eq_apps.json")
CPUS = 12
NAN, INF = float("nan"), float("inf")


def main():
    export = sys.argv[1:] == ["--export-apps"]
    if sys.argv[1:] and not export:
        raise SystemExit(__doc__)
    with app_copy() as app:
        real = os.cpu_count
        os.cpu_count = lambda: CPUS  # (eq.settings reads it as it loads: CPU cores' ceiling)
        try:
            from eq import eq_apps, layouts, settings
        finally:
            os.cpu_count = real
        from ui import eq_settings, forms
        import textfile
        from_copy(app, settings, layouts, eq_apps, forms, eq_settings, textfile)
        if settings.LIMITS["performance.cores"]["max"] != CPUS:
            raise SystemExit("eq.settings was loaded before the CPU count was stood in: nothing recorded")
        if export:
            export_apps(app, eq_apps)
            return
        write_fixture(OUT, {
            "cpu_count": CPUS,
            "python": record_python(),
            "settings": record_settings(app, settings, textfile),
            "eq_apps": record_apps(settings, layouts, eq_apps),
            "layouts": record_layouts(settings, layouts),
            "forms": record_forms(settings, layouts, forms, eq_settings),
            "repr": record_repr(),
        })


def text(v):
    """A value as json.dumps writes it (NaN words included): the fixture keeps values as their text."""
    return json.dumps(v)


def outcome(fn, *args):
    """fn(*args), or {"error": the name of what it raised}."""
    try:
        return fn(*args)
    except Exception as e:  # (recorded: the Rust checks say what Rust does instead)
        return {"error": type(e).__name__}


def changes(got, base, at=()):
    """What got holds that base doesn't, as [[keys], value]: a value that differs from base's (as JSON text: 6 and
    6.0 differ), and keys base hasn't, in got's order (they come after base's in a dict, as merge puts them). A
    fixture keeps a result as its changes from the defaults: the Rust check applies them and compares the text."""
    out = []
    for k, v in got.items():
        if isinstance(v, dict) and isinstance(base.get(k), dict) and k in base:
            out += changes(v, base[k], at + (k,))
        elif k not in base or text(v) != text(base[k]):
            out.append([[*at, k], v])
    return out


def as_changes(got, base):
    """A result as its changes from base (a dict whose keys are base's, in base's order, then its own), or the
    error it raised; else its text as it is."""
    if isinstance(got, dict) and "error" in got and len(got) == 1:
        return got
    if isinstance(got, dict) and list(got)[:len(base)] == list(base) and all(
            list(got[k])[:len(base[k])] == list(base[k]) for k in base if isinstance(base[k], dict)
            and isinstance(got.get(k), dict)):
        return {"changes": text(changes(got, base))}
    return {"text": text(got)}


# ---------------------------------------------------------------- Python's own rules the app's words rely on
FLOATS = [0.0, -0.0, 1.0, 0.1, 0.5, 5e-05, 1e-05, 9.99999e-05, 0.0001, 0.00009999995, 0.000099999949, 0.0078125,
          0.125, 1.25e-05, 1.5e-07, 999999.4, 999999.5, 999999.6, 999995.0, 9999995.0, 123456.5, 123457.5, 1e6, 1e16,
          1e20, 1.5e300, 5e-324, 123456789.0, 115.734, 1360.79, 22.04, 3.7, -3.7, 1.41, 0.707, 31.25, 2.148, 9.9999995,
          NAN, INF, -INF, 0.1 + 0.2, 1 / 3, 2.675, 12345678.9, 0.000123456789, 999999.0, 100000.0, 1e5, 1e-4, 9e-5]
FLOAT_TEXTS = ["1", " 1 ", "1_000", "1__0", "_1", "1_", "1_.5", "1._5", "1e5", "1E5", "1e", "e5", ".5", "5.", ".",
               "+.5", "-.5e-3", "inf", "-inf", "+inf", "Infinity", "INFINITY", "nan", "-nan", "NaN", "nan(1)",
               "infinit", "0x10", "1/2", "\u0663", "\u0661\u066b\u0665", "\uff11\uff12", "\u00a01\u00a0", "1\u20002",
               "1e999", "-1e999", "1e-999", "", " ", "\t1\n", "1\x1c", "\x1c1", "\u0661\u0662\u0663", "\u00b2",
               "1,5", "--1", "+-1", "0e0", "00012", "1.2.3", "1_0.5", "1\x7f", "\u20071", "12\u0e53"]
STRS = [[1, 2.5, "a", None, True, NAN], {"a": 1, "b": [2.0]}, "it's", 'say "x"', "it's \"x\"", "a\nb\\c\t", 1e16,
        1e-5, -0.0, 10 ** 20, INF, False, [], {}, "\x01", 0.1]
PAIRS = [[1, 1.0], [True, 1], [False, 0.0], [[1, 2], [1.0, 2.0]], [{"a": 1}, {"a": 1.0}], [NAN, NAN], ["1", 1],
         [None, None], [10 ** 20, 1e20], [10 ** 20 + 1, 1e20], [9007199254740993, 9007199254740992.0], [[], []],
         [{"a": 1, "b": 2}, {"b": 2, "a": 1}], [[1], [1, 2]], [0.1 + 0.2, 0.3], [-0.0, 0.0]]


def record_python():
    """format(x, "g"), float() of a text, round(x, 6), str() and == as the Python the app ran on gives them."""
    rnd = random.Random(9)
    floats = FLOATS + [rnd.choice([1, -1]) * rnd.random() * 10 ** rnd.randint(-9, 12) for _ in range(150)]
    return {"format_g": [[text(x), format(x, "g"), format(x, "+g")] for x in floats],
            "float_of": [[t, text(outcome(float, t))] for t in FLOAT_TEXTS],
            "round6": [[text(x), text(round(x, 6))] for x in floats if math.isfinite(x)],
            "str": [[text(v), str(v)] for v in STRS],
            "eq": [[text(a), text(b), a == b] for a, b in PAIRS]}


# ---------------------------------------------------------------- str() and repr() of texts that don't print
# (a character of each kind str.isprintable leaves out, which repr() escapes; characters printed as they are beside
# them; both quotes; and lone surrogates, which a Rust text can't hold: base's JSON reader makes each one U+FFFD)
NOT_PRINTED = ["\x00", "\x1f", "\x7f", "\x85", "\x9f", "\xa0", "\xad", "\u0378", "\u061c", "\u1680", "\u180e", "\u2000",
               "\u200b", "\u2028", "\u2029", "\u202a", "\u202f", "\u205f", "\u3000", "\ud7ff", "\ue000", "\uf8ff",
               "\ufeff", "\ufff9", "\ufffe", "\uffff", "\U0001d173", "\U0001fffe", "\U000e0001", "\U000e007f",
               "\U000f0000", "\U0010fffd", "\U0010ffff"]
PRINTED = [" ", "~", "\xa1", "\xe9", "\xff", "\u0100", "\u0300", "e\u0301", "\u2030", "\ufffd", "\U00010000",
           "\U0001f600", "\U000e0100"]
QUOTED = ["it's", 'say "x"', "it's \"x\"", "'", '"', "\\", "\\'", "\t\n\r", "a'b\"c\\d\x85"]
LONE = ["\ud800", "\udfff", "a\udc80b", "\ud83d", "\ude00x"]
REPR_CASES = [*NOT_PRINTED, *PRINTED, *QUOTED, *LONE, NOT_PRINTED, PRINTED + QUOTED, {t: t for t in NOT_PRINTED[:12]},
              {"\u2028": ["\ufeff", 1, None, 1.5, True, -0.0]}, [["\U000e0001", {"it's": 'say "x"'}]],
              {"it's": "x", 'say "x"': "it's \"x\""}, [f"name{t}" for t in NOT_PRINTED], LONE, {"\ud800": "\udfff"},
              ["\U0001f600\udc80"]]


def lone_surrogates(v):
    """Whether a value holds a lone surrogate somewhere (in a text, a list or a key)."""
    if isinstance(v, str):
        return any(0xD800 <= ord(c) <= 0xDFFF for c in v)
    if isinstance(v, list):
        return any(lone_surrogates(x) for x in v)
    if isinstance(v, dict):
        return any(lone_surrogates(k) or lone_surrogates(x) for k, x in v.items())
    return False


def as_rust_reads(v):
    """The value with each lone surrogate made U+FFFD, as base's JSON reader reads it."""
    if isinstance(v, str):
        return "".join("\ufffd" if 0xD800 <= ord(c) <= 0xDFFF else c for c in v)
    if isinstance(v, list):
        return [as_rust_reads(x) for x in v]
    if isinstance(v, dict):
        return {as_rust_reads(k): as_rust_reads(x) for k, x in v.items()}
    return v


def record_repr():
    """[the value as JSON text, str(), repr(), and for a value with lone surrogates str() and repr() of it as the Rust
    reader reads it]: str() of a text with a lone surrogate isn't kept (no UTF-8 file holds one)."""
    out = []
    for v in REPR_CASES:
        v = json.loads(text(v))  # (as the Rust test reads it: the JSON text's pairs of surrogates make one character)
        lone = lone_surrogates(v)
        shown = str(v)
        out.append([text(v), None if lone and lone_surrogates(shown) else shown, repr(v),
                    [str(as_rust_reads(v)), repr(as_rust_reads(v))] if lone else None])
    return out


# ---------------------------------------------------------------- the EQ apps' table, exported once
def app_comments(path):
    """{app key: its comments in eq_apps.py, joined}: where each limit was read, and when."""
    with open(path, encoding="utf-8") as fh:
        src = fh.read()
    tree = ast.parse(src)
    apps = next(n.value for n in tree.body if isinstance(n, ast.Assign)
                and any(isinstance(t, ast.Name) and t.id == "APPS" for t in n.targets))
    spans = {k.value: (k.lineno, v.end_lineno) for k, v in zip(apps.keys, apps.values)}
    found = [(t.start[0], t.string.lstrip("#").strip()) for t in tokenize.generate_tokens(io.StringIO(src).readline)
             if t.type == tokenize.COMMENT]
    out = {}
    for key, (a, b) in spans.items():
        lines = [c for line, c in found if a <= line <= b]
        if lines:
            out[key] = " ".join(lines)
    return out


def pretty(v, level=0):
    """JSON with an indent of one space a level, and a list of plain values on one line."""
    if isinstance(v, dict) and v:
        inner = " " * (level + 1)
        items = [f"{inner}{json.dumps(k, ensure_ascii=False)}: {pretty(x, level + 1)}" for k, x in v.items()]
        return "{\n" + ",\n".join(items) + "\n" + " " * level + "}"
    return json.dumps(v, ensure_ascii=False, allow_nan=False)


def apps_table(eq_apps, comments):
    apps = {}
    for key, a in eq_apps.APPS.items():
        # (the comments first, as they stood above the values they speak of)
        out = {"comment": comments[key]} if key in comments else {}
        for field, v in a.items():
            if field == "band_sets":
                v = {str(n): {"freqs": list(f), "q": q} for n, (f, q) in v.items()}
            elif isinstance(v, tuple):
                v = list(v)
            out[field] = v
        apps[key] = out
    return {"platforms": list(eq_apps.PLATFORMS),
            "band_layouts": {k: {"name": n, "freqs": list(f), "q": q} for k, (n, f, q) in eq_apps.BAND_LAYOUTS.items()},
            "generic": eq_apps.GENERIC, "apps": apps}


def export_apps(app, eq_apps):
    """rust\\eqset\\data\\eq_apps.json from eq_apps.py: every entry with its note, sources and limits, in the app's
    order; each app's comments (its sources) as "comment"; read back and compared before it replaces the file."""
    if os.path.exists(APPS_OUT):
        raise SystemExit(f"{APPS_OUT} is the EQ apps' table now (edited by hand): nothing exported over it")
    found = faults(app)
    if found:
        raise SystemExit(f"{APPS_OUT}: {'; '.join(found)}: nothing exported")
    table = apps_table(eq_apps, app_comments(eq_apps.__file__))
    body = pretty(table) + "\n"
    back = json.loads(body)
    if back != json.loads(json.dumps(table)):
        raise SystemExit("the exported table doesn't read back as the app's: nothing exported")
    os.makedirs(os.path.dirname(APPS_OUT), exist_ok=True)
    with open(APPS_OUT + ".tmp", "w", encoding="utf-8", newline="\n") as fh:
        fh.write(body)
    os.replace(APPS_OUT + ".tmp", APPS_OUT)
    print(APPS_OUT, len(body.encode()) // 1024, "KB:", len(table["apps"]), "apps,", len(table["generic"]), "entries")


# ---------------------------------------------------------------- settings
# test_settings.py's and test_eq_app_entries.py's settings, edge_probe.py's bad ones, and older files
NAMED = [
    {}, {"mode": "best_fit"}, {"mode": 3, "site": "x", "scoring": {"band_hz": [15000, 100]},
                               "best_fit": {"filter_counts": list(range(-5, 500)), "gain_max": []},
                               "auto": {"level": "90", "manual": "x"}, "files": {"excluded": "abc"},
                               "performance": {"cores": 1e9}},
    {"auto": {"enabled": False, "manual": ["best_fit.q_max"]}}, {"auto": {"enabled": True}},
    {"auto": {"enabled": False, "fixed": True}}, {"scoring": {"ear_db": 0.5}},
    {"mode": "autoeq", "autoeq": {"preset": "QUDELIX_5K"}},
    {"export": {"apo_folder": "C:\\x", "apo_on_save": True, "apo_enable": True, "poweramp": True}},
    {"app": {"browser": "auto", "window": "tab"}, "best_fit": {"build": "scratch", "random_starts": 5,
                                                              "seed_with_site": True},
     "scoring": {"pick": "simplest", "tolerance_db": 0.2}},
    {"best_fit": {"gain_penalty": 0.001, "high_shelf": True}, "scoring": {"priority": ["max_q", "n_filters", "max_boost"]}},
    {"mode": "site_sweep", "site_sweep": {"filter_rows": [4]}, "site_single": {"rows": 5}, "panel": {"gain": [-12, 12]},
     "site": {"profile": "custom", "normalization": "dB", "norm_hz": 1000, "norm_db": 70, "smooth_level": 5,
              "scale_smoothing": 0.1, "phon_table": "ISO 226:2003", "treble_start_from": 7000, "sample_rate": 44100},
     "auto": {"enabled": True, "manual": ["site.smooth_level", "site_sweep.q_max", "scoring.band_hz.1"]}},
    {"site": {"sample_rate": 12345}},
    {"databases": {"extra": ["https://a.example.org/"], "disabled": []}},
    {"databases": {"extra_off": ["https://a.example.org/", 5, None]}},
    {"best_fit": {"low_shelf_freq": [100, 300], "fight_penalty": [0.0], "q_max": [2]},
     "export": {"convolution_rate": 96000, "preamp_rounding": "site", "extra_headroom": 6.0, "q_decimals": 1},
     "auto": {"enabled": True, "manual": ["best_fit.fight_penalty", "best_fit.q_max"]}},
    {"best_fit": {"low_shelf_freq": [100, 300], "fight_penalty": [0.0]},
     "export": {"convolution_rate": 96000, "preamp_rounding": "site", "extra_headroom": 6.0, "q_decimals": 1},
     "auto": {"enabled": True, "manual": ["best_fit.fight_penalty", "best_fit.q_max"]}},
    {"best_fit": {"q_max": "abc"}}, {"best_fit": {"freq_range": [[1]]}}, {"best_fit": {"filter_counts": [-5, 0, 100]}},
    {"best_fit": {"filter_counts": []}}, {"scoring": {"band_hz": [20000, 20]}}, {"scoring": {"band_hz": "x"}},
    {"scoring": None}, {"files": {"excluded": "x"}}, {"files": {"active_target": 5}}, {"auto": {"manual": "x"}},
    {"export": {"apo_folder": 7}}, {"mode": "nope"}, {"mode": "site_sweep"}, {"best_fit": {"q_max": [NAN]}},
    {"performance": {"cores": -3}}, {"best_fit": {"gain_max": [1e308]}},
    {"databases": {"extra": "x", "disabled": 5}}, {"library": {"folders": "C:\\"}}, [], "text", 5, None,
    {"eq_app": "", "best_fit": {"layout": "moondrop_free_dsp"}}, {"eq_app": "poweramp"}, {"eq_app": "nope"},
    {"best_fit": {"layout": "app:fxsound", "bands": {"gain_min": -16, "gain_max": 16, "step": 0.1}}},
    *[{"mode": "best_fit", "eq_app": app, "best_fit": {"layout": lay, "bands": {"freqs": [100, 1000, 5000], "q": 1,
                                                                                "step": 0.5, "gain_min": -6,
                                                                                "gain_max": 6}}}
      for app in ("other", "", "other_bands") for lay in ("graphic_10", "graphic_15", "graphic_31", "bands",
                                                         "spotify", "any")],
    *[{"eq_app": app, "best_fit": {"layout": lay}} for app, lay in (("peace", "graphic_31"), ("fxsound", "any"),
                                                                     ("apo", "bands"), ("other_graphic_15", "graphic_10"),
                                                                     ("", "any"), ("other", "any"))],
    {"best_fit": {"layout": "qudelix_5k"}}, {"eq_app": "other", "best_fit": {"layout": "poweramp"}},
    {"best_fit": {"layout": "nope"}}, {"best_fit": {"layout": ["graphic_10"]}},
    {"scoring": {"priority": ["max_q", "max_q", "max_boost"]}}, {"scoring": {"priority": [1, 2, 3]}},
    {"scoring": {"priority": ["n_filters", "max_q"]}}, {"scoring": {"priority": "n_filters"}},
    {"performance": {"cores": 2.0}}, {"performance": {"cores": 2.5}}, {"performance": {"cores": 3.5}},
    {"performance": {"cores": True}}, {"performance": {"cores": 10 ** 20}}, {"best_fit": {"gain_max": [6.0, 6, 9]}},
    {"best_fit": {"gain_max": [9, 6.0, 6]}}, {"best_fit": {"q_min": 5, "q_max": [1, 2]}},
    {"best_fit": {"gain_min": 0, "gain_max": [0]}}, {"best_fit": {"freq_range": [16000, 16000]}},
    {"best_fit": {"freq_range": [20.0, 16000]}}, {"best_fit": {"freq_range": [10, 30000]}},
    {"best_fit": {"bands": {"gain_min": 3, "gain_max": 3}}}, {"best_fit": {"bands": "x"}},
    {"best_fit": {"bands": {"freqs": [500, 100, 100.0, 30000, 5]}}}, {"best_fit": {"high_shelf_freq": [5000, 1000]}},
    {"site": {"sample_rate": 48000.0}}, {"site": {"sample_rate": True}}, {"site": {"sample_rate": None}},
    {"target_adjust": {"bass_q": 0.707, "ear_q": 1, "treble_q": 0.43, "tilt": 9, "bass_gain": "x"}},
    {"best_fit": {"bands": {"step": 1.0}}}, {"best_fit": {"bands": {"step": True}}}, {"history": {"keep": "all"}},
    {"auto": {"fixed": "yes", "enabled": False}}, {"auto": {"fixed": 0, "enabled": False}},
    {"auto": {"manual": ["scoring.pick", "scoring.pick", 5, "best_fit.fight_penalty", "nope"]}},
    {"x": {"y": [1, NAN]}, "best_fit": {"x": 1}, "site": {"x": 1}}, {"best_fit": [], "scoring": 7, "export": "x"},
    {"files": {"excluded": ["a.txt", 3, None, "b.txt"], "active_target": "a.txt"}},
    {"scoring": {"band_hz": [20, 10000, 3]}}, {"scoring": {"band_hz": [None, 10000]}},
    {"scoring": {"band_hz": [30, True]}}, {"best_fit": {"filter_counts": [3.5, 2.5, "4"]}},
    {"best_fit": {"filter_counts": [1, 1.0, 2.0, 2]}}, {"best_fit": {"q_max": [27.5, 0.01, 1]}},
]
# settings whose numbers Python can't take as numbers (an integer past a float's range: math.isfinite raises
# OverflowError, which with_auto doesn't catch, so loading such a file fails)
OVERFLOW = [{"performance": {"cores": 10 ** 400}}, {"best_fit": {"gain_max": [6, 10 ** 400]}}]

# for the random settings: every path of the defaults, the removed settings, and unknown ones
REMOVED = ["autoeq", "app", "site_single", "site_sweep", "panel", "auto.level", "best_fit.build",
           "best_fit.random_starts", "best_fit.seed_with_site", "best_fit.start_filters", "best_fit.start_keep",
           "best_fit.start_add", "scoring.tolerance_db", "export.apo_folder", "export.apo_on_save", "export.apo_enable"]
UNKNOWN = ["x", "best_fit.x", "site.profile", "auto.fixed", "scoring.x.y", "export.x"]
WORDS = ["", "x", "best_fit", "any", "audible", "lowest", "saved", "all", "app:peace", "graphic_10", "bands",
         "poweramp", "fxsound", "other", "other_bands", "n_filters", "max_q", "max_boost", "qudelix_5k", "\u00e9\u20ac"]
NUMBERS = [0, 1, -1, 2, 3, 5, 10, 32, 33, 100, 20000, 20001, 19, -16, -17, -12, 35, 36, 0.5, 0.03, 0.02, 27, 27.5,
           1e9, -1e9, 1e20, 10 ** 20, 2.5, 3.5, 0.05, 2.0, 1.0, 0.0, -0.0, NAN, INF, -INF, 1e308, 5e-324, 48000,
           44100, 48000.0, 0.707, 0.1, 0.4, 1.414, 16000, 9.99, 12, 6, 9, 0.25, 3.7, -3.7, 3.71, 11.5]


def paths_of(d, prefix=""):
    out = []
    for k, v in d.items():
        p = prefix + k
        out.append(p)
        if isinstance(v, dict):
            out += paths_of(v, p + ".")
        elif isinstance(v, list) and len(v) == 2:
            out += [p + ".0", p + ".1"]
    return out


def random_value(rnd, settings, path):
    pick = rnd.random()
    default = settings.get_path(settings.DEFAULTS, path)
    if pick < 0.2 and path in settings.CHOICES:
        return rnd.choice(settings.CHOICES[path] + [rnd.choice(WORDS)])
    if pick < 0.35 and isinstance(default, list):
        items = list(default) + [rnd.choice(NUMBERS) for _ in range(rnd.randint(0, 3))]
        rnd.shuffle(items)
        return items[:rnd.randint(0, len(items))]
    if pick < 0.45 and isinstance(default, (int, float)) and not isinstance(default, bool):
        return default + rnd.choice([0, 1, -1, 0.5, 100, -100, 1e6])
    if pick < 0.75:
        return rnd.choice(NUMBERS)
    if pick < 0.82:
        return rnd.choice(WORDS)
    if pick < 0.87:
        return rnd.choice([True, False, None])
    if pick < 0.95:
        return [rnd.choice(NUMBERS + WORDS + [True, None]) for _ in range(rnd.randint(0, 5))]
    return rnd.choice([{}, {"a": 1}, [[1, 2]], [[]], copy.deepcopy(settings.DEFAULTS["best_fit"]["bands"])])


def put(d, path, value):
    """value at a dotted path of d, making the sections on the way (a list's item: the list's own place)."""
    keys = path.split(".")
    for k in keys[:-1]:
        if isinstance(d, list):
            return
        if not isinstance(d.get(k), (dict, list)):
            d[k] = {}
        d = d[k]
    last = keys[-1]
    if isinstance(d, list):
        if last.isdigit() and int(last) < len(d):
            d[int(last)] = value
    else:
        d[last] = value


def random_settings(settings, count, seed=7):
    rnd = random.Random(seed)
    paths = paths_of(settings.DEFAULTS) + REMOVED + UNKNOWN
    out = []
    for _ in range(count):
        cfg = copy.deepcopy(settings.DEFAULTS) if rnd.random() < 0.3 else {}
        for _ in range(rnd.randint(1, 9)):
            path = rnd.choice(paths)
            put(cfg, path, random_value(rnd, settings, path))
        out.append(cfg)
    return out


def held_exclusively(path):
    """A handle that holds the file with no sharing at all (as a program that locks it), or None."""
    k32 = ctypes.WinDLL("kernel32", use_last_error=True)
    k32.CreateFileW.restype = ctypes.c_void_p
    k32.CreateFileW.argtypes = [ctypes.c_wchar_p, ctypes.c_uint32, ctypes.c_uint32, ctypes.c_void_p, ctypes.c_uint32,
                                ctypes.c_uint32, ctypes.c_void_p]
    h = k32.CreateFileW(path, 0x80000000, 0, None, 3, 0x80, None)  # (GENERIC_READ, no sharing, OPEN_EXISTING)
    return None if h in (None, ctypes.c_void_p(-1).value) else (k32, h)


def record_load(settings, textfile, folder):
    """settings.load of files as Notepad, other programs and damage leave them: the settings, the files left, and
    what was said."""
    os.makedirs(folder)
    body = json.dumps({"scoring": {"ear_db": 0.5}, "x": "\u00e9t\u00e9"})
    cases = [("utf-8", body.encode("utf-8")), ("utf-8-sig", body.encode("utf-8-sig")),
             ("utf-16", body.encode("utf-16")), ("utf-16-be with its mark", b"\xfe\xff" + body.encode("utf-16-be")),
             ("utf-16 without a mark", body.encode("utf-16-le")),
             ("cp1252", json.dumps({"scoring": {"ear_db": 0.5}, "x": "\u00e9t\u00e9"}, ensure_ascii=False)
              .encode("cp1252")),
             ("empty", b""), ("cut off", b'{"mode": "autoeq",'), ("binary", b"\x00\xff" * 50),
             ("nested too deep", b"[" * 100_000), ("a list", b"[1, 2]"), ("a text", b'"text"'), ("a number", b"5"),
             ("null", b"null"), ("NaN words", b'{"x": NaN, "scoring": {"ear_db": Infinity}}'),
             ("a key twice", b'{"mode": "x", "scoring": {"ear_db": 0.3}, "scoring": {"ear_db": 0.4}}'),
             ("an older file", json.dumps({"mode": "site_sweep", "best_fit": {"layout": "graphic_10"},
                                           "site": {"sample_rate": 44100}}).encode()),
             ("automatic off", json.dumps({"auto": {"enabled": False, "manual": ["best_fit.q_max"]}}).encode()),
             ("automatic fixed", json.dumps({"auto": {"enabled": False, "fixed": True}}).encode())]
    out = []
    for name, raw in cases:
        sub = os.path.join(folder, name)
        os.makedirs(sub)
        path = os.path.join(sub, "settings.json")
        with open(path, "wb") as fh:
            fh.write(raw)
        textfile.take_set_aside()
        got = outcome(settings.load, path)
        out.append({"name": name, "hex": raw.hex() if len(raw) < 2000 else None, "repeat": None if len(raw) < 2000
                    else [raw[:1].decode(), len(raw)], "result": got if isinstance(got, dict) and "error" in got
                    else text(got), "files": sorted(os.listdir(sub)), "said": textfile.take_set_aside()})
    # a file another program holds: tried 40 times, 50 ms apart, then said (never taken for a broken one)
    sub = os.path.join(folder, "held")
    os.makedirs(sub)
    path = os.path.join(sub, "settings.json")
    settings.save(settings.with_auto({"scoring": {"ear_db": 0.3}}), path)
    held = held_exclusively(path)
    if held is None:
        raise SystemExit("couldn't hold a file for the locked case: nothing recorded")
    try:
        try:
            settings.load(path)
            said = None
        except OSError as e:
            said = str(e).replace(path, "{path}")
    finally:
        held[0].CloseHandle(ctypes.c_void_p(held[1]))
    out.append({"name": "held by another program", "said_error": said, "files": sorted(os.listdir(sub)),
                "after": settings.load(path)["scoring"]["ear_db"]})
    out.append({"name": "missing", "result": text(settings.load(os.path.join(folder, "none.json"))),
                "files": [], "said": textfile.take_set_aside()})
    # a second broken file beside a .bad: kept as .2.bad
    sub = os.path.join(folder, "twice")
    os.makedirs(sub)
    path = os.path.join(sub, "settings.json")
    for _ in range(2):
        with open(path, "wb") as fh:
            fh.write(b"{broken")
        settings.load(path)
    out.append({"name": "broken twice", "files": sorted(os.listdir(sub)), "said": textfile.take_set_aside()})
    return out


def record_save(settings, folder):
    """The bytes settings.save writes (json.dumps with an indent of 2, \\u escapes, CRLF)."""
    os.makedirs(folder)
    out = []
    for i, user in enumerate([{}, {"eq_app": "apo", "x": {"name": "\u00e9t\u00e9 \U0001f3a7", "n": NAN},
                                   "best_fit": {"gain_max": [6.0, 9], "bands": {"freqs": [100.5, 1000]}}},
                              {"best_fit": {"filter_counts": []}, "files": {"excluded": ["a \u00e9.txt"]}}]):
        path = os.path.join(folder, f"{i}", "settings.json")  # (its folder made by save)
        cfg = settings.with_auto(user)
        settings.save(cfg, path)
        with open(path, "rb") as fh:
            out.append({"settings": text(cfg), "bytes": fh.read().decode("ascii")})
    return out


def record_settings(app, settings, textfile):
    s = settings
    with_auto = [[text(user), as_changes(outcome(s.with_auto, copy.deepcopy(user)), s.DEFAULTS)]
                 for user in NAMED + random_settings(s, 170)]
    overflow = [[repr(u), outcome(s.with_auto, copy.deepcopy(u))] for u in OVERFLOW]
    clamp = [[text(user), as_changes(outcome(s.clamp, copy.deepcopy(user)), s.DEFAULTS)]
             for user in [u for u in NAMED if isinstance(u, dict)][:30] + random_settings(s, 30, seed=11)]
    # (pair_wrong reads only its two paths: each case is the values set on the defaults)
    pairs = []
    rnd = random.Random(5)
    for _ in range(80):
        cfg, given = s.with_auto({}), {}
        for lo, hi, _strict in s.LIMIT_PAIRS:
            if rnd.random() < 0.5:
                given[lo] = rnd.choice(NUMBERS[:30])
            if rnd.random() < 0.5:
                v = rnd.choice(NUMBERS[:30])
                given[hi] = [v, rnd.choice(NUMBERS[:30])] if isinstance(s.get_path(cfg, hi), list) else v
        for p, v in given.items():
            s.set_path(cfg, p, v)
        pairs.append([text(given), [outcome(s.pair_wrong, cfg, lo, hi, strict) for lo, hi, strict in s.LIMIT_PAIRS]])
    work = os.path.join(app.base, "work")
    return {
        "defaults": json.dumps(s.DEFAULTS, indent=2),
        "tables": {"limits": s.LIMITS, "ui_limits": s.UI_LIMITS, "limit_pairs": s.LIMIT_PAIRS,
                   "pair_names": s.PAIR_NAMES, "auto_names": s.AUTO_NAMES, "choices": s.CHOICES,
                   "text_lists": s.TEXT_LISTS, "priorities": s.PRIORITIES, "auto_paths": s.AUTO_PATHS,
                   "all_auto_paths": s.ALL_AUTO_PATHS, "fixed": s.FIXED, "modes": s.MODES},
        "with_auto": with_auto, "overflow": overflow, "clamp": clamp, "pair_wrong": pairs,
        "load": record_load(s, textfile, os.path.join(work, "load")),
        "save": record_save(s, os.path.join(work, "save")),
    }


# ---------------------------------------------------------------- the EQ apps and the layouts
def record_apps(settings, layouts, eq_apps):
    keys = [*eq_apps.GENERIC, *eq_apps.APPS, "nope", ""]
    return {"listing": eq_apps.listing(), "choices": settings.CHOICES["eq_app"],
            "summary": {k: eq_apps.summary(k) for k in keys}, "layout_key": {k: eq_apps.layout_key(k) for k in keys},
            "for_layout": {k: eq_apps.for_layout(k) for k in [*layouts.KEYS, "nope", "app:nope"]},
            "band_sets": {k: {str(n): [f, q] for n, (f, q) in eq_apps.band_sets(k).items()} for k in keys}}


# Best fit's settings that move each of a device's ranges past its own (fits_snapshot's 216 cases vary only the
# shelves and the filter counts)
RANGES = [{"gain_min": -16, "gain_max": [0.2, 6, 40]}, {"gain_min": 0, "gain_max": [0, 0.5]},
          {"q_min": 0.03, "q_max": [0.05, 1, 27]}, {"q_min": 8, "q_max": [10, 12]}, {"q_min": 25, "q_max": [26, 27]},
          {"q_min": 0.5, "q_max": [0.5, 2]}, {"q_min": 1.0, "q_max": [1, 1.0]}, {"freq_range": [12000, 20000]},
          {"freq_range": [20, 30]}, {"freq_range": [5, 50000]}, {"freq_range": [100.5, 9000]},
          {"filter_counts": [40, 2, 2], "low_shelf": 1, "high_shelf": "x"}]


def record_layouts(settings, layouts):
    s = settings
    base = s.with_auto({})["best_fit"]
    device = []
    for lay in sorted(layouts.DEVICES):
        for a in (False, True):
            for b in (False, True):
                for fc in ([1], [3, 6, 20], list(range(1, 33))):
                    device.append(dict(base, layout=lay, low_shelf=a, high_shelf=b, filter_counts=fc))
        device += [dict(copy.deepcopy(base), layout=lay, **r) for r in RANGES]
    device += [dict(base, layout=lay) for lay in ("any", "graphic_10", "bands", "app:fxsound", "nope")]
    device.append({k: v for k, v in base.items() if k != "layout"})
    bands_cases = []
    for lay in layouts.KEYS:
        if layouts.is_fixed(lay):
            for n in [None, *layouts.counts(lay)]:
                bands_cases.append([lay, base["bands"], n])
    for freqs, q in (([500, 100, 100.0, 1000.5], 2), ([31.25, 62.5], 1.41), ([1000], 0.5)):
        bands_cases.append(["bands", dict(base["bands"], freqs=freqs, q=q), None])
    sliders_cases = []
    for lay in layouts.KEYS:
        if layouts.is_fixed(lay):
            for b in ({}, {"gain_min": -16, "gain_max": 16, "step": 0.1}, {"gain_min": -3, "gain_max": 4.5, "step": 1},
                      {"gain_min": -40, "gain_max": 40, "step": 0.5}):
                sliders_cases.append([lay, dict(base["bands"], **b)])
    return {
        "keys": layouts.KEYS, "app_keys": layouts.APP_KEYS, "old_keys": layouts.OLD_KEYS,
        "fixed": layouts.FIXED, "devices": layouts.DEVICES, "sliders_table": layouts.SLIDERS,
        "counts_table": {k: {str(n): [f, q] for n, (f, q) in v.items()} for k, v in layouts.COUNTS.items()},
        "listing": layouts.listing(),
        "per_key": {k: {"name": layouts.name(k), "summary": outcome(layouts.summary, k), "counts": layouts.counts(k),
                        "is_fixed": layouts.is_fixed(k)} for k in [*layouts.KEYS, "nope"]},
        "listed": [[v, w, layouts.listed(v, w)] for v in ([5], [10, 31], [5, 10, 15, 20, 31], [1.5, 2, 3e6])
                   for w in ("and", "or")],
        "bands": [[lay, b, n, list(layouts.bands(dict(base, layout=lay, bands=b), n))] for lay, b, n in bands_cases],
        "sliders": [[lay, b, list(layouts.sliders(dict(base, layout=lay, bands=b)))] for lay, b in sliders_cases],
        "device_base": text(base),
        "device_settings": [[text(changes(bf, base)), [k for k in base if k not in bf],
                             as_changes(outcome(layouts.device_settings, copy.deepcopy(bf)), bf)] for bf in device],
    }


# ---------------------------------------------------------------- the settings boxes (ui\forms.py)
NUMBER_TEXTS = [0, 5, -3, 10 ** 20, 0.0, -0.0, 0.5, 5e-05, 0.00005, 1e-11, 1e20, 1e16, 1e15, 123456789.0, 0.1,
                115.734, 1360.79, 9.9999995, 999999.5, 1e-5, 0.0001, 1.5e300, 2.5e-300, NAN, INF, -INF, 31.25, 16000.0,
                True, None, "x", [1, 2.5], 1e-07, 0.000123456789, 12345678.9]
LISTS = [[], [4, 5, 6, 7], [4, 5], [4, 5, 7], [2, 3.5], [1, 2, 3], [3, 2, 1], [1.0, 2.0, 3.0], [True, False, True],
         [-3, -2, -1], [0.5], [6.0, 9.0], [5e-05, 1e20], "x", None,
         [[1, 2], [3]], ["a", "b"], [NAN]]
INT_TEXTS = ["4-10", "4, 6, 8", "4,6,8", "4;6 8", "4\u00a06\u30008", "6, 4 4", "1-99", "1-61", "1-62", "0-5", "5-1",
             "-3--1", "5--3", "-5", "33", "4.5", "4.0", "1e1", "1E1", "\u0663-\u0665", "\u0663", "\uff11\uff12", "1_0",
             "1__0", "_1", "", " ", ",", "abc", "4-", "-", "4-x", "x-4", "nan", "inf", "-inf", "1e999", "+5", "+5-7",
             "1-1", " 3 , 7 ", "100000000000000000000-100000000000000000060",
             "100000000000000000000-100000000000000000061", "3.000", "0x10", "1/2", "\u00b2", "4-10, 20", "07"]
NUM_TEXTS = ["6, 9", "6,9", "40", "-1", "0", "0.5, 0.5", "1e3", "2.5, x", "", "nan", "inf", "-inf", "1,5", "0.03",
             "0.02", "27", "27.1", "\u0661\u066b\u0665", "5 5.0", "3-4", ".5", "5.", "1_000", "1e-9", "35, 0.4"]
FIELDS = [  # (path, kind, the Limits' pairs: "settings" (Make an EQ's), "tone" (Listen's), "none")
    ("scoring.band_hz.0", "num", "settings"), ("scoring.band_hz.1", "num", "settings"),
    ("scoring.ear_db", "num", "settings"), ("best_fit.filter_counts", "intlist", "settings"),
    ("best_fit.bands.freqs", "numlist", "settings"), ("best_fit.bands.q", "num", "settings"),
    ("best_fit.bands.gain_min", "num", "settings"), ("best_fit.bands.gain_max", "num", "settings"),
    ("best_fit.freq_range.0", "num", "settings"), ("best_fit.freq_range.1", "num", "settings"),
    ("best_fit.gain_min", "num", "settings"), ("best_fit.gain_max", "numlist", "settings"),
    ("best_fit.q_min", "num", "settings"), ("best_fit.q_max", "numlist", "settings"),
    ("performance.cores", "num", "settings"), ("target_adjust.tilt", "num", "settings"),
    ("target_adjust.bass_gain", "num", "settings"), ("target_adjust.air_freq", "num", "settings"),
    ("tone.from", "num", "tone"), ("tone.to", "num", "tone"), ("edit.gain", "num", "none"),
    ("edit.q", "num", "none"), ("trace.hz", "num", "none"), ("trace.db", "num", "none"), ("site.norm_hz", "num", "none"),
]
BOX_TEXTS = ["", " ", "5", "5.5", "abc", "1,5", "1e3", "-0", "nan", "inf", "-inf", "1e999", "\u0663", "1_000",
             " 20 ", "20000", "20001", "19.5", "0.03", "27.1", "1e-9", "0x10", "0.04", "2.5", "3.5", "-16", "-17",
             "36", "35", "12", "-12.5", "16000", "100000000000000000000", "1e308", "-3.75", "0.05", "2"]
STEPS = {"scoring.band_hz.0": 10, "scoring.band_hz.1": 500, "scoring.ear_db": 0.05, "best_fit.bands.q": 0.1,
         "best_fit.bands.gain_min": 1, "best_fit.bands.gain_max": 1, "best_fit.freq_range.0": 10,
         "best_fit.freq_range.1": 500, "best_fit.gain_min": 1, "best_fit.q_min": 0.1, "performance.cores": 1,
         "target_adjust.tilt": 0.1, "target_adjust.bass_gain": 0.5, "tone.from": 1, "edit.gain": 0.5}
STEP_TEXTS = ["", "abc", "5", "0.03", "20", "20000", "-16", "0", "3.7", "-11", "0.95"]
# (the texts tried against the other pages' values: numbers, as only they meet a pair)
PAIR_TEXTS = ["5", "5.5", "0.03", "20", "20000", "-16", "12", "1e3", "0.95", "2.5", "100", "1010", "150", "200"]
STATES = [  # (the page's values the boxes check their pairs against: name, Make an EQ's settings, Listen's tone)
    ("defaults", {}, {"from": 100, "to": 1000}),
    ("tight", {"best_fit": {"q_min": 0.9, "q_max": [1, 2], "freq_range": [100, 200], "gain_min": -1, "gain_max": [0.5]},
               "scoring": {"band_hz": [1000, 1010], "ear_db": 2}}, {"from": 500, "to": 500}),
    ("at limits", {"best_fit": {"q_min": 0.03, "freq_range": [20, 20000], "gain_min": -16},
                   "scoring": {"band_hz": [20, 20000], "ear_db": 0.05}, "performance": {"cores": 0},
                   "target_adjust": {"tilt": 3.7, "bass_gain": -11}}, {"from": 20, "to": 20000}),
]


class _Box:
    def __init__(self, t, log):
        self.t, self.log = t, log

    def text(self):
        return self.t

    def setText(self, t):
        self.t = t
        self.log.append(["text", t])


class _Form:
    def __init__(self, limits, values, settings):
        self.limits, self.values, self.settings, self.said = limits, values, settings, []

    def get(self, path):
        return self.settings.get_path(self.values, path)

    def say(self, words):
        self.said.append(words)


def field_run(forms, form, path, kind, box_text, action, step=None):
    """What a box (forms.Field's own methods, on a stand-in box) does: its events, in order."""
    log = []
    f = types.SimpleNamespace(form=form, path=path, kind=kind, box=_Box(box_text, log), step=step,
                              _focus_from_tag=False)
    f.read = types.MethodType(forms.Field.read, f)
    f._checked = types.MethodType(forms.Field._checked, f)
    f._mark = lambda msg: log.append(["mark", msg])
    f._commit = lambda v: log.append(["commit", v])
    f.show_value = lambda v, force=False: log.append(["show", v, force])
    form.said = []
    try:
        action(f)
    except Exception as e:  # (recorded: the Rust checks say what Rust does instead)
        log.append(["error", type(e).__name__])
    return text(log + [["say", w] for w in form.said])


VALUES = [0, 5, 19, 20, 20001, 0.03, 0.02, 27, 28, 1.5, -17, 36, 33, 2.5, NAN, INF, None, [], [0, 40, 5], [1.5],
          [[1, 2], [40]], [NAN], [100, 50], -3.75, 96001, 1e20]
PAIR_VALUES = [0.5, 1, 5, 150, 500, 1010, -1, [0.5], [1, 2], [0.9, 3], None]


def record_forms(settings, layouts, forms, eq_settings):
    s = settings
    limits_map = {**s.LIMITS, **s.UI_LIMITS}
    pair_sets = {"settings": s.LIMIT_PAIRS, "tone": [("tone.from", "tone.to", False)], "none": []}
    limits = {name: forms.Limits(limits_map, p) for name, p in pair_sets.items()}
    pair_of = {k: name for name, p in pair_sets.items() for lo, hi, _strict in p for k in (lo, hi)}
    states = {name: s.with_auto(v) for name, v, _tone in STATES}
    for name, _v, tone in STATES:
        states[name]["tone"] = tone
    checks, clamps = [], []

    def check(key, v, pairs, state):
        st = states[state]
        got = outcome(limits[pairs].check, key, v, lambda p: s.get_path(st, p))
        checks.append([key, text(v), pairs, state, got if isinstance(got, dict) else text(got)])
    for key in [*limits_map, "nope"]:
        for v in VALUES:
            check(key, v, "settings", "defaults")
            got = outcome(limits["settings"].clamp, key, v)
            clamps.append([key, text(v), got if isinstance(got, dict) and "error" in got else text(got)])
        if key in pair_of:
            for v in PAIR_VALUES:
                for state in states:
                    check(key, v, pair_of[key], state)
                check(key, v, "none", "tight")
    reads = [[kind, t, field_run(forms, _Form(limits["none"], states["defaults"], s), "scoring.ear_db", kind, t,
                                 _read)]
             for kind, texts in (("num", BOX_TEXTS), ("intlist", INT_TEXTS), ("numlist", NUM_TEXTS + BOX_TEXTS))
             for t in texts]
    fields, steps = [], []
    for path, kind, pairs in FIELDS:
        texts = INT_TEXTS if kind == "intlist" else NUM_TEXTS if kind == "numlist" else BOX_TEXTS
        for state in (states if path in pair_of else ["defaults"]):
            form = _Form(limits[pairs], states[state], s)
            for t in (texts if state == "defaults" or kind != "num" else PAIR_TEXTS):
                fields.append([path, kind, pairs, state, t, field_run(forms, form, path, kind, t, forms.Field._typed),
                               field_run(forms, form, path, kind, t, forms.Field._edit_finished)])
            if path in STEPS:
                for t in STEP_TEXTS:
                    for n in (1, -1):
                        steps.append([path, pairs, state, t, n, STEPS[path],
                                      field_run(forms, form, path, kind, t, lambda f, n=n: forms.Field.step_by(f, n),
                                                STEPS[path])])
    return {
        "number_text": [[text(v), outcome(forms.number_text, v)] for v in NUMBER_TEXTS],
        "fmt_list": [[text(v), outcome(forms.fmt_list, v)] for v in LISTS],
        "parse_list": [[t, integers, text(outcome(forms.parse_list, t, integers))]
                       for t in INT_TEXTS + NUM_TEXTS for integers in (True, False)],
        "limits_text": {k: limits["settings"].text(k) for k in [*limits_map, "nope"]},
        "states": {name: text(st) for name, st in states.items()},
        "check": checks, "clamp": clamps, "reads": reads, "fields": fields, "steps": steps,
        # (the steps of ↑ ↓ in Settings' number boxes, Adjust's rows, and the drop-downs' words for their values)
        "key_steps": eq_settings.KEY_STEPS, "adjust_gains": eq_settings.ADJUST_GAINS,
        "choice_labels": {p: eq_settings._opts(v) for p, v in s.CHOICES.items()
                          if all(isinstance(x, (int, float)) for x in v)},
        "lines": record_lines(s, layouts, eq_settings),
    }


# the settings whose words the Settings row and the Target row show (Adjusted: …, a fixed-band app's note, the fit
# range while Settings is closed)
LINE_SETTINGS = [
    {}, {"target_adjust": {"tilt": -1, "bass_gain": 4}}, {"target_adjust": {"tilt": 3.7}},
    {"target_adjust": {"halftilt_gain": -2.5, "ear_gain": 0.5, "treble_gain": -20, "air_gain": 24}},
    {"target_adjust": {"bass_gain": 0.05, "air_gain": -0.0}}, {"target_adjust": {"tilt": 0.0, "ear_gain": 13.999}},
    {"eq_app": "fxsound"}, {"eq_app": "other_graphic_10"}, {"eq_app": "other_bands"}, {"eq_app": "peace"},
    {"eq_app": "apo"}, {"eq_app": "spotify"}, {"eq_app": "foobar2000"},
    {"scoring": {"band_hz": [100, 999]}}, {"scoring": {"band_hz": [1000, 20000]}},
    {"scoring": {"band_hz": [20.5, 16000.5]}}, {"scoring": {"band_hz": [999.5, 1234.5]}},
]


def record_lines(settings, layouts, eq_settings):
    """The words EqSettings.refresh sets (the app's own method, on stand-in widgets: no window): the line under the
    Target row, the note of a fixed-band app and the Settings row's fit range."""
    out = []
    for user in LINE_SETTINGS:
        said = {}

        def widget(name, said=said):
            return types.SimpleNamespace(setText=lambda t: said.__setitem__(name, t), setVisible=lambda on: None,
                                         setEnabled=lambda on: None)
        page = types.SimpleNamespace(S=settings.with_auto(user), auto={}, meta={"layouts": layouts.listing()},
                                     way="auto")
        f = types.SimpleNamespace(page=page, auto_paths=list(settings.ALL_AUTO_PATHS), _adjust=None,
                                  revert_btn=widget("revert"), adjust_summary=widget("adjusted"),
                                  fixed_note=widget("fixed_note"), fold=types.SimpleNamespace(summary=widget("fit_range")))
        for name in ("your_values", "is_auto_path", "method", "plain_froms", "changed_froms", "adjusted",
                     "_adjust_summary_text"):
            setattr(f, name, types.MethodType(getattr(eq_settings.EqSettings, name), f))
        f.forms = lambda: []
        f.changed_plain = lambda: []
        eq_settings.EqSettings.refresh(f)
        out.append([text(user), {k: said[k] for k in ("adjusted", "fixed_note", "fit_range")}])
    return out


def _read(f):
    """read()'s answer, as an event (a "bad" answer is a tuple)."""
    v = f.read()
    f.box.log.append(["read", list(v) if isinstance(v, tuple) else v])


if __name__ == "__main__":
    main()
