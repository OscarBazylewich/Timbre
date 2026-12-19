"""Records what the app does today with curve files, as the fixtures the Rust curves library is checked against
(rust/curves/tests/fixtures/curves.json). Run it again after a change to how the app reads curves:

    ".venv\\Scripts\\python.exe" rust\\tools\\record_curve_fixtures.py [--times]

It works on a temporary copy of the app (app_copy.py: never your files, settings or Equalizer APO) and calls the
app's own functions: eq.engines (load_curves, preview_curve, count_points, graphic_eq_text, the engine they run in)
and textfile (how a file's bytes become text). The copy goes to the Recycle Bin at the end.

--times also times the app's functions on the sample files and writes reports\\curves-speed-python.json.
"""
import base64
import copy
import json
import os
import random
import subprocess
import sys
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
OUT = os.path.join(ROOT, "rust", "curves", "tests", "fixtures", "curves.json")
SAMPLES = os.path.join(ROOT, "samples")
# files written the way other PCs and programs write them (decimal commas, UTF-16, not a curve):
# test inputs only, so they are not shipped with the samples
INPUTS = os.path.join(ROOT, "rust", "curves", "tests", "inputs")
DB_PLACES = 7  # curve values are kept to 1e-7 dB (the check allows 0.001 dB)

sys.path.insert(0, os.path.join(ROOT, "app", "tools"))


def fnv1a64(text):
    h = 0xCBF29CE484222325
    for b in text.encode("utf-8"):
        h = ((h ^ b) * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return f"{h:016x}"


def num(x, places=None):
    """A number for the fixtures: non-finite ones as text, finite ones (optionally rounded) as they are."""
    if x is None:
        return None
    x = float(x)
    if x != x:
        return "NaN"
    if x in (float("inf"), float("-inf")):
        return "Infinity" if x > 0 else "-Infinity"
    return round(x, places) if places is not None else x


def nums(xs, places=DB_PLACES):
    return [num(x, places) for x in xs]


def js_literal(value):
    """A JavaScript literal of `value` (NaN and the infinities written as such)."""
    if isinstance(value, float):
        if value != value:
            return "NaN"
        if value in (float("inf"), float("-inf")):
            return "Infinity" if value > 0 else "-Infinity"
        return repr(value)
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, (int,)):
        return str(value)
    if isinstance(value, str):
        return json.dumps(value)
    if isinstance(value, list):
        return "[" + ",".join(js_literal(v) for v in value) + "]"
    if isinstance(value, dict):
        return "{" + ",".join(json.dumps(k) + ":" + js_literal(v) for k, v in value.items()) + "}"
    raise TypeError(value)


def enc_filters(fl):
    return [dict(f, freq=num(f["freq"]), gain=num(f["gain"]), q=num(f["q"])) for f in fl]


def sample_files():
    out = []
    for folder, _, names in [w for top in (SAMPLES, INPUTS) for w in os.walk(top)]:
        for n in sorted(names):
            if n.lower().endswith((".txt", ".csv")) and n != "README.txt":
                out.append(os.path.relpath(os.path.join(folder, n), ROOT).replace("\\", "/"))
    return sorted(out)


def crafted_texts(gate_text):
    """Odd but valid files (and a few odd invalid ones), made from a real measurement's rows."""
    import textfile
    rows = [ln.split() for ln in textfile.normalize_fr(gate_text).splitlines() if ln[:1].isdigit()]
    rows = [(r[0], r[1]) for r in rows if len(r) >= 2][::8]
    rnd = random.Random(7)
    shuffled = rows[:]
    rnd.shuffle(shuffled)
    lines = lambda rs, sep="\t": "\n".join(f"{f}{sep}{v}" for f, v in rs)
    dec = lambda s: s.replace(".", ",")
    t = {
        "tabs": lines(rows),
        "commas with a header": "Frequency (Hz),SPL (dB)\n" + lines(rows, ","),
        "comma and space": lines(rows, ", "),
        "extra columns": "\n".join(f"{f} {v} 0.0 -12.5" for f, v in rows),
        "semicolons": lines(rows, ";"),
        "decimal commas and semicolons": "\n".join(f"{dec(f)};{dec(v)}" for f, v in rows),
        "decimal commas and tabs": "\n".join(f"{dec(f)}\t{dec(v)}" for f, v in rows),
        "CR line ends": "\r".join(f"{f} {v}" for f, v in rows),
        "CRLF line ends": "\r\n".join(f"{f} {v}" for f, v in rows),
        "comments and stars": "* REW export\n* Smoothing: none\nFreq SPL Phase\n" + lines(rows, " ") + "\n* end",
        "unsorted": lines(shuffled),
        "descending": lines(rows[::-1]),
        "repeated rows": "\n".join(f"{f} {v}\n{f} {v}" for f, v in rows),
        "repeated frequency, other value": "\n".join(f"{f} {v}\n{f} {float(v) + 3}" for f, v in rows),
        "one row": "1000 80.5",
        "two rows": "100 70\n10000 90",
        "three rows": "20 60\n1000 75\n20000 50",
        "only below 20 Hz": "5 70\n10 72\n15 74",
        "only above 20 kHz": "21000 70\n25000 60",
        "exponents and signs": "\n".join(f"{float(f):e} +{v}" for f, v in rows),
        "leading points": ".5 60\n" + lines(rows, " "),
        "units after numbers": "\n".join(f"{f}Hz {v}dB" for f, v in rows),
        "hex-looking": "0x14 80\n" + lines(rows[:20], " "),
        "unicode spaces": "\n".join(f"{f} {v}" if i % 3 == 0 else f"{f} {v}" if i % 3 == 1 else f"　{f}　{v}　" for i, (f, v) in enumerate(rows)),
        "byte-order mark in the text": "\ufeff" + lines(rows, " "),
        "Infinity value": lines(rows[:30], " ") + "\n12000 Infinity\n" + lines(rows[60:], " "),
        "minus Infinity value": lines(rows[:30], " ") + "\n12000 -Infinity\n" + lines(rows[60:], " "),
        "Infinity frequency": lines(rows, " ") + "\nInfinity 50",
        "zero and negative frequencies": "-10 50\n0 55\n" + lines(rows, " "),
        "huge and tiny values": "20 1e300\n100 1e-300\n1000 -1e300\n" + lines(rows[40:], " "),
        "no rows": "Frequency SPL\nnot numbers here\n* nothing",
        "empty": "",
        "only white space": " \t\r\n 　",
        "first field empty": "\n".join(f",{f},{v}" for f, v in rows),
        "single numbers": "\n".join(f for f, _ in rows),
        "going back mid-file": "100 70\n1000 80\n500 75\n2000 85\n300 72\n5000 90\n4000 88\n15000 60",
        "going back twice, from low": "20 50\n40 52\n30 51\n1000 70\n600 65\n800 66\n20000 40\n10000 45",
        "Python-only spaces": "\n".join(f"{f}\x85{v}" if i % 2 else f"{f}\x1c{v}" for i, (f, v) in enumerate(rows)) + "\n100 70\n",
        "next-line and file separators at the start": "\x8520 70\n\x1c100 75\n\x1f1000 80\n5000 82\n",
    }
    # (as the app reads every file: its decimal commas and semicolons made points and tabs first)
    return {k: textfile.normalize_fr(v) for k, v in t.items()}


def byte_cases(gate_text):
    small = "Frequency\tdB\n20\t80.5\n100\t75.25\n1000\t70\n10000\t65.5\n"
    euro = "Hz;dB\n20,5;80,5\n100;75,25\n1000,0;70\n"
    arabic = "٢٠,٥;٨٠,٥\n١٠٠;٧٥\n"
    return {
        "UTF-8": small.encode("utf-8"),
        "UTF-8 with its mark": b"\xef\xbb\xbf" + small.encode("utf-8"),
        "UTF-16 LE with its mark": b"\xff\xfe" + small.encode("utf-16-le"),
        "UTF-16 BE with its mark": b"\xfe\xff" + small.encode("utf-16-be"),
        "UTF-16 LE without a mark": small.encode("utf-16-le"),
        "UTF-16 BE without a mark": small.encode("utf-16-be"),
        "UTF-16 LE odd length": b"\xff\xfe" + small.encode("utf-16-le") + b"7",
        "UTF-16 lone surrogates": b"\xff\xfe" + "20 1\n".encode("utf-16-le") + b"\x00\xd8" + "30 2\n".encode("utf-16-le") + b"\x00\xdc\x00\xd8",
        "UTF-16 high surrogate then a byte": b"\xff\xfe" + "20 1\n".encode("utf-16-le") + b"\x00\xd8\x41",
        "UTF-16 high surrogate at the end": b"\xff\xfe" + "20 1\n".encode("utf-16-le") + b"\x00\xd8",
        "UTF-16 two high surrogates then a byte": b"\xff\xfe" + "20 1\n".encode("utf-16-le") + b"\x00\xd8\x00\xd8\x41",
        "UTF-16 low surrogate at the end": b"\xff\xfe" + "20 1\n".encode("utf-16-le") + b"\x00\xdc",
        "UTF-16 pair and a high surrogate before a letter": b"\xff\xfe" + "20 1\n".encode("utf-16-le") + b"\x00\xd8\x00\xdc\x00\xd8A\x00",
        "UTF-16 BE high surrogate then a byte": b"\xfe\xff" + "20 1\n".encode("utf-16-be") + b"\xd8\x00\x41",
        "Windows-1252": "Freq (Hz)\tSPL ° µPa café\n20\t80\n".encode("cp1252") + b"\x81\x8d 1000 70\n",
        "broken UTF-8": b"20 80\n\xc3\x28 100 75\n\xed\xa0\x80 1000 70\n",
        "UTF-8 mark then broken": b"\xef\xbb\xbf20 80\n\xff 100 75\n",
        "decimal commas": euro.encode("utf-8"),
        "semicolons only": "20;80\n100;75\n".encode("utf-8"),
        "zero bytes": b"20 80\x00\n1\x0000 75\n",
        "Arabic-Indic digits": arabic.encode("utf-8"),
        "mixed line ends": b"20 80\r100 75\r\n1000 70\n",
        "comma line minority": "20,5;80\n100 75\n1000 70\n2000 71\n".encode("utf-8"),
        "comma half": "20,5;80\n100 75\n".encode("utf-8"),
        "em space after a decimal comma": "20,5 80\n30,5  81\n".encode("utf-8"),
        "comma, space then semicolon": "20,5 ;80\n30,5\t; 81\n".encode("utf-8"),
        "seven bytes of zeros": b"\x00" * 7,
        "one zero byte": b"\x00",
        "a digit and a zero byte": b"1\x00",
        "eight bytes, half zeros": b"2\x000\x00 \x008\x00",
        "a real measurement": gate_text.encode("utf-8")[:4000],
        "Python-only space before a decimal comma": "\x1c20,5;80\n\x85100,5;75\n1000,5;70\n".encode("utf-8"),
    }


FILTER_SETS = {
    "none": [],
    "peak": [{"type": "PK", "freq": 1000, "gain": 6.0, "q": 1.0}],
    "low peak cut": [{"type": "PK", "freq": 50, "gain": -12.0, "q": 0.5}],
    "high narrow peak": [{"type": "PK", "freq": 15000, "gain": 9.0, "q": 3.0}],
    "low shelf": [{"type": "LSQ", "freq": 105, "gain": 6.0, "q": 0.707}],
    "high shelf": [{"type": "HSQ", "freq": 2500, "gain": -4.0, "q": 0.42}],
    "above Nyquist": [{"type": "PK", "freq": 30000, "gain": 5.0, "q": 1.0}, {"type": "HSQ", "freq": 60000, "gain": 3.0, "q": 0.7}],
    "zero frequency": [{"type": "PK", "freq": 0, "gain": 5.0, "q": 1.0}],
    "zero gain": [{"type": "PK", "freq": 1000, "gain": 0, "q": 1.0}],
    "zero Q": [{"type": "LSQ", "freq": 100, "gain": 4, "q": 0}],
    "tiny Q": [{"type": "PK", "freq": 1000, "gain": 3.0, "q": 1e-6}],
    "huge Q": [{"type": "PK", "freq": 1000, "gain": 3.0, "q": 5000.0}],
    "gain beyond 40": [{"type": "PK", "freq": 1000, "gain": 60.0, "q": 1.0}, {"type": "LSQ", "freq": 200, "gain": -70.0, "q": 0.7}],
    "negative frequency": [{"type": "PK", "freq": -100, "gain": 4.0, "q": 1.0}],
    "negative Q": [{"type": "HSQ", "freq": 3000, "gain": 4.0, "q": -1.0}],
    "another type": [{"type": "XX", "freq": 1000, "gain": 6.0, "q": 1.0}, {"type": "pk", "freq": 1000, "gain": 6.0, "q": 1.0}],
    "five together": [{"type": "LSQ", "freq": 80, "gain": 5.0, "q": 0.6}, {"type": "PK", "freq": 250, "gain": -3.0, "q": 1.2},
                      {"type": "PK", "freq": 3000, "gain": 4.5, "q": 2.0}, {"type": "PK", "freq": 7500, "gain": -6.0, "q": 4.0},
                      {"type": "HSQ", "freq": 10000, "gain": -2.0, "q": 0.7}],
    "a typical fit": [{"type": "PK", "freq": f, "gain": g, "q": q} for f, g, q in
                      ((32, 2.1, 0.8), (180, -1.4, 1.1), (900, 0.8, 2.3), (2600, 3.9, 1.7), (5400, -5.2, 3.1),
                       (8100, 2.2, 4.4), (11500, -3.3, 2.0), (15800, 4.0, 1.0))],
}
# (sets with non-numbers can't go through the app's JSON: they are given to the engine as literals)
FILTER_SETS_LITERAL = {
    "Infinity frequency": [{"type": "PK", "freq": float("inf"), "gain": 4.0, "q": 1.0}],
    "Infinity gain": [{"type": "PK", "freq": 1000, "gain": float("inf"), "q": 1.0}],
    "Infinity Q": [{"type": "LSQ", "freq": 200, "gain": 4.0, "q": float("inf")}],
    "NaN gain": [{"type": "PK", "freq": 1000, "gain": float("nan"), "q": 1.0}],
}
RATES = [44100, 48000, 88200, 96000]


def main():
    import app_copy
    base, top = app_copy.make_copy()
    try:
        app_copy.use_copy(top)
        t0 = time.perf_counter()
        record(top, "--times" in sys.argv)
        print(f"all the fixtures' cases made by the app (with writing the file): {time.perf_counter() - t0:.2f} s")
    finally:
        os.chdir(ROOT)
        recycle(base)


def recycle(path):
    quoted = path.replace("'", "''")  # (PowerShell's single quotes)
    ps = ("Add-Type -AssemblyName Microsoft.VisualBasic; [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteDirectory("
          f"'{quoted}', 'OnlyErrorDialogs', 'SendToRecycleBin')")
    subprocess.run(["powershell", "-NoProfile", "-Command", ps], capture_output=True)
    print("the copy went to the Recycle Bin:" if not os.path.exists(path) else "the copy is still at", path)


def record(top, times):
    from eq import engines, settings
    import textfile
    for m in (engines, settings, textfile):  # (the copy's modules, never the project's own)
        if not os.path.realpath(m.__file__).startswith(os.path.realpath(top) + os.sep):
            raise SystemExit(f"{m.__name__} was imported from {m.__file__}, not from the copy {top}: nothing recorded")

    def cfg_with(site=None, adjust=None):
        cfg = copy.deepcopy(settings.DEFAULTS)
        cfg["site"].update(site or {})
        cfg["target_adjust"].update(adjust or {})
        return cfg

    base_cfg = cfg_with()
    ctx = engines.js_context(base_cfg)[0]
    ctx.eval("""
        function enc(x) {
            if (Array.isArray(x)) return x.map(enc);
            if (typeof x === 'number') return Number.isFinite(x) ? x : String(x);
            return x;
        }
        function rowsOf(t) { return JSON.stringify(enc(tsvParse(t))); }
    """)

    def js(expr):
        return json.loads(ctx.eval(f"JSON.stringify(enc({expr}))"))

    def site_ctx(cfg):
        c = engines.js_context(cfg)[0]
        c.eval("function enc(x){if(Array.isArray(x))return x.map(enc);if(typeof x==='number')"
               "return Number.isFinite(x)?x:String(x);return x;}")
        return c

    fx = {"made_by": "rust/tools/record_curve_fixtures.py", "db_places": DB_PLACES}
    fx["grid"] = js("f_values")
    # the loudness levelling's tables, as the engine holds them (offsets taken off): the Rust copy must equal them
    fx["loudness_tables"] = {f"iso_{y}": [js(f"ISO{y}_params.{k}") for k in ("f", "a_f", "L_U", "T_f")] for y in ("2023", "2003")}
    fx["loudness_tables"].update({f"free_field_{y}": js(f"ISO{y}_free_field") for y in ("2023", "2003")})
    fx["graphic_bands"] = js("Equalizer.config.GraphicEQFrequences")

    # -- texts: the sample files (read the app's way) and crafted ones
    paths = sample_files()
    file_text = {p: textfile.read_fr(os.path.join(ROOT, p)) for p in paths}
    gate = next(p for p in paths if p.endswith("L1.txt"))
    crafted = crafted_texts(file_text[gate])
    fx["files"] = [{"path": p, "text_fnv": fnv1a64(t), "text_chars": len(t)} for p, t in file_text.items()]

    bcases = byte_cases(file_text[gate])
    fx["bytes"] = []
    for name, raw in bcases.items():
        text = textfile.normalize_fr(textfile.decode(raw))
        fx["bytes"].append({"name": name, "b64": base64.b64encode(raw).decode(), "text": text})

    all_texts = [("file " + p, t) for p, t in file_text.items()] + [("crafted " + k, v) for k, v in crafted.items()] + \
                [("bytes " + c["name"], c["text"]) for c in fx["bytes"]]
    text_of = dict(all_texts)

    def text_ref(name):
        return {"crafted": name[len("crafted "):]} if name.startswith("crafted ") else \
               {"file": name[len("file "):]} if name.startswith("file ") else {"bytes": name[len("bytes "):]}

    fx["crafted"] = crafted
    fx["rows"] = [dict(text_ref(n), rows=json.loads(ctx.call("rowsOf", t))) for n, t in all_texts if not n.startswith("file ")]
    fx["count_points"] = [dict(text_ref(n), points=engines.count_points(t)) for n, t in all_texts]

    # -- previews: each file alone, each sample device, the crafted files; smoothing on and off
    folders = sorted({os.path.dirname(p) for p in paths if "/measurements/" in p})
    previews = []

    def has_rows(text):
        return bool(json.loads(ctx.call("rowsOf", text)))

    def refused_file(refs, target=None):
        """Which file the engine stops at: the first measurement without rows, else the target, else no files."""
        at = next((i for i, r in enumerate(refs) if not has_rows(text_of[r])), None)
        if at is not None:
            return at
        return "target" if target is not None and not has_rows(text_of[target]) else "no files"

    def preview(name, refs, site=None):
        cfg = cfg_with(site)
        try:
            vals, err = engines.preview_curve(cfg, [text_of[r] for r in refs]), None
        except Exception as e:  # the engine refused it
            vals, err = None, type(e).__name__
        item = {"name": name, "texts": [text_ref(r) for r in refs], "site": cfg["site"],
                "vals": nums(vals) if vals is not None else None, "refused": err is not None}
        if err is not None:
            item["refused_file"] = refused_file(refs)
        previews.append(item)

    for p in paths:
        preview("file " + p, ["file " + p])
    for d in folders:
        refs = ["file " + p for p in paths if os.path.dirname(p) == d]
        preview("device " + d, refs)
        preview("device unsmoothed " + d, refs, {"smooth_level": 0})
    for k in crafted:
        preview("crafted " + k, ["crafted " + k])
    preview("no files", [])
    fx["previews"] = previews

    # -- curves for a fit: sample devices and targets, through every setting the app has (and some it doesn't)
    target_df = next(p for p in paths if "Diffuse field" in p)
    target_hms = next(p for p in paths if "HMS" in p)
    dev = lambda key: ["file " + p for p in paths if key in p and "/measurements/" in p]
    sets = {"GATe 10 seatings": (dev("10 seatings"), target_df), "EarPods": (dev("EarPods - B&K"), target_hms),
            "oratory1990 csv": (dev("711 coupler"), target_df), "Astro": (dev("Astro"), target_hms)}
    variants = {
        "default": ({}, {}),
        "44.1 kHz": ({"sample_rate": 44100}, {}), "88.2 kHz": ({"sample_rate": 88200}, {}), "96 kHz": ({"sample_rate": 96000}, {}),
        "smoothing 0": ({"smooth_level": 0}, {}), "smoothing 1": ({"smooth_level": 1}, {}), "smoothing 2": ({"smooth_level": 2}, {}),
        "smoothing 4": ({"smooth_level": 4}, {}), "smoothing 5": ({"smooth_level": 5}, {}),
        "scale 0.05": ({"scale_smoothing": 0.05}, {}), "scale 1": ({"scale_smoothing": 1.0}, {}),
        "level at 500 Hz": ({"normalization": "Hz"}, {}), "level at 2 kHz": ({"normalization": "Hz", "norm_hz": 2000}, {}),
        # (the app offers one loudness table and forces it, settings.clamp; under its levelling no table is used)
        "loudness table ISO 226:2023": ({"phon_table": "ISO 226:2023"}, {}),
        "loudness table ISO 226:2003": ({"phon_table": "ISO 226:2003"}, {}),
        "level around 1 kHz": ({"norm_hz": 1000}, {}), "level around 125 Hz": ({"norm_hz": 125}, {}),
        "bass +6 at 80 Hz, Q 0.5": ({}, {"bass_gain": 6, "bass_freq": 80, "bass_q": 0.5}),
        "bass -11 Q 0.8": ({}, {"bass_gain": -11, "bass_q": 0.8}),
        "ear +14 Q 2": ({}, {"ear_gain": 14, "ear_q": 2}), "ear -5 at 2 kHz, Q 0.4": ({}, {"ear_gain": -5, "ear_freq": 2000, "ear_q": 0.4}),
        "treble +20": ({}, {"treble_gain": 20}), "treble -3 at 4 kHz, Q 0.8": ({}, {"treble_gain": -3, "treble_freq": 4000, "treble_q": 0.8}),
        "half-tilt +4": ({}, {"halftilt_gain": 4}), "half-tilt -20 at 1 kHz": ({}, {"halftilt_gain": -20, "halftilt_freq": 1000}),
        "air +24 Q 1.414": ({}, {"air_gain": 24, "air_q": 1.414}), "air -6 at 12 kHz, Q 0.4": ({}, {"air_gain": -6, "air_freq": 12000, "air_q": 0.4}),
        "tilt +3.7": ({}, {"tilt": 3.7}), "tilt -3.7": ({}, {"tilt": -3.7}), "tilt 1.2": ({}, {"tilt": 1.2}),
        "all adjustments": ({"sample_rate": 44100}, {"tilt": -0.8, "bass_gain": 5, "bass_freq": 90, "bass_q": 0.6, "halftilt_gain": -2,
                                                     "halftilt_freq": 800, "ear_gain": 3, "ear_freq": 2800, "ear_q": 1.414,
                                                     "treble_gain": -2.5, "treble_freq": 3000, "treble_q": 0.5, "air_gain": 4,
                                                     "air_freq": 11000, "air_q": 1}),
        "odd frequencies, no gain": ({}, {"bass_freq": 20, "ear_freq": 19000, "treble_freq": 16000, "air_freq": 20}),
    }
    loads = []

    def load(name, refs, target, site=None, adjust=None, keep_channels=True):
        cfg = cfg_with(site, adjust)
        try:
            c = engines.load_curves(cfg, [text_of[r] for r in refs], text_of[target])
            res, refused = c, None
        except ValueError as e:
            res, refused = None, "invalid measurement" if "measurement" in str(e) else "invalid target"
        except Exception:  # the engine refused it
            res, refused = None, "no curve"
        item = {"name": name, "measurements": [text_ref(r) for r in refs], "target": text_ref(target),
                "site": cfg["site"], "adjust": cfg["target_adjust"], "refused": refused}
        if refused == "no curve":
            item["refused_file"] = refused_file(refs, target)
        if res is not None:
            item.update(meas=nums(res["meas"]), target_db=nums(res["target"]), p_norm=num(res["p_norm"]),
                        t_norm=num(res["t_norm"]), n_files=res["n_files"])
            if keep_channels:
                item["channels"] = [nums(ch.tolist()) for ch in res["channels"]]
        loads.append(item)

    for vname, (site, adjust) in variants.items():  # (the channels are each file plus the offset: kept once)
        load("EarPods, " + vname, sets["EarPods"][0], "file " + sets["EarPods"][1], site, adjust,
             keep_channels=vname == "default")
    for sname in ("GATe 10 seatings", "oratory1990 csv", "Astro"):
        refs, tgt = sets[sname]
        load(sname + ", default", refs, "file " + tgt)
    for vname in ("44.1 kHz", "smoothing 5", "level around 125 Hz", "all adjustments"):
        refs, tgt = sets["oratory1990 csv"]
        load("oratory1990 csv, " + vname, refs, "file " + tgt, *variants[vname], keep_channels=False)
    load("GATe 10 seatings, all adjustments", sets["GATe 10 seatings"][0], "file " + target_df, *variants["all adjustments"],
         keep_channels=False)
    for k in ("unsorted", "repeated frequency, other value", "one row", "three rows", "decimal commas and semicolons",
              "Infinity frequency", "huge and tiny values", "first field empty"):
        load("crafted " + k + " against the 5128 target", ["crafted " + k], "file " + target_df)
    load("crafted target: descending", sets["EarPods"][0], "crafted descending")
    # the loudness (phon) levelling, which the app itself can't choose (settings.clamp forces "Hz~")
    for table in ("ISO 226:2023", "ISO 226:2003"):
        for phon in (40, 60, 75, 90):
            load(f"EarPods, loudness levelling at {phon} phon, {table}", sets["EarPods"][0], "file " + sets["EarPods"][1],
                 {"normalization": "dB", "norm_db": phon, "phon_table": table}, keep_channels=False)
        for sname in ("GATe 10 seatings", "oratory1990 csv", "Astro"):
            load(f"{sname}, loudness levelling, {table}", sets[sname][0], "file " + sets[sname][1],
                 {"normalization": "dB", "phon_table": table}, keep_channels=False)
        load(f"EarPods, loudness levelling unsmoothed, {table}", sets["EarPods"][0], "file " + sets["EarPods"][1],
             {"normalization": "dB", "phon_table": table, "smooth_level": 0}, keep_channels=False)
        for d in folders:
            preview(f"device {d}, loudness levelling, {table}", ["file " + p for p in paths if os.path.dirname(p) == d],
                    {"normalization": "dB", "phon_table": table})
    # refused ones
    load("no measurement files", [], "file " + target_df)
    load("a measurement without rows", ["crafted tabs", "crafted no rows"], "file " + target_df)
    load("a target without rows", sets["EarPods"][0], "crafted empty")
    load("Infinity in a measurement", ["crafted Infinity value"], "file " + target_df)
    load("minus Infinity in one of two channels", ["crafted tabs", "crafted minus Infinity value"], "file " + target_df)
    load("Infinity in the target", sets["EarPods"][0], "crafted Infinity value")
    load("not a frequency response", [next("file " + p for p in paths if "Not a frequency" in p)], "file " + target_df)
    fx["loads"] = loads

    # -- filters: their dB on the grid at each sample rate, their coefficients, and the GraphicEQ text
    responses, coeffs, graphic = [], [], []
    for rate in RATES:
        cfg = cfg_with({"sample_rate": rate})
        c = site_ctx(cfg)
        all_sets = {**FILTER_SETS, **FILTER_SETS_LITERAL}
        for name, fl in all_sets.items():
            if rate != 48000 and name not in ("peak", "five together", "above Nyquist", "a typical fit", "high narrow peak"):
                continue
            db = json.loads(c.eval(f"JSON.stringify(enc(Equalizer.apply(f_values.map(f=>[f,0]), {js_literal(fl)}).map(d=>d[1])))"))
            responses.append({"name": name, "rate": rate, "filters": enc_filters(fl), "db": nums(db, 9)})
            if name in FILTER_SETS:
                text = engines.graphic_eq_text(cfg, [dict(f, enabled=True) for f in fl])
            else:
                text = c.eval(f"graphicEQText({js_literal(fl)})")
            graphic.append({"name": name, "rate": rate, "filters": enc_filters(fl), "text": text})
        for fl in FILTER_SETS.values():
            for f in fl:
                fn = {"PK": "peaking", "LSQ": "lowshelf", "HSQ": "highshelf"}.get(f["type"])
                if fn and f["freq"] and f["gain"] and f["q"]:
                    k = json.loads(c.eval(f"JSON.stringify(enc(Equalizer.{fn}({js_literal(float(f['freq']))}, "
                                          f"{js_literal(float(f['q']))}, {js_literal(float(f['gain']))})))"))
                    coeffs.append({"filter": f, "rate": rate, "coefficients": [num(v) for v in k[1:]]})
    fx["responses"], fx["coefficients"], fx["graphic"] = responses, coeffs, graphic

    # -- the GraphicEQ text's rounding (toFixed) on numbers chosen for its edge cases: exact ties, -0, large
    rnd = random.Random(11)
    picks = [0.25, -0.25, 0.75, 2.5, -2.5, 0.35, 0.05, -0.05, -0.04, -0.0, 0.0, 99.5, 9.95, 1.005, 0.125, 1e21, 2.5e21,
             950000000000000.25, 123456.75, -7.25, 1e-7, 5e-324, 4503599627370495.5, 1.45, 8.25, -0.75]
    picks += [round(rnd.uniform(-60, 0), rnd.choice([1, 2, 3, 6])) for _ in range(150)] + [rnd.uniform(-40, 40) for _ in range(50)]
    fx["to_fixed"] = [{"x": x, "places": p, "text": ctx.eval(f"({js_literal(float(x))}).toFixed({p})")}
                      for x in picks for p in (0, 1)]

    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    with open(OUT + ".tmp", "w", encoding="utf-8", newline="\n") as fh:
        json.dump(fx, fh, ensure_ascii=False, separators=(",", ":"), allow_nan=False)
    os.replace(OUT + ".tmp", OUT)
    print(OUT, os.path.getsize(OUT) // 1024, "KB:", {k: len(v) for k, v in fx.items() if isinstance(v, list)})

    if times:
        time_it(engines, cfg_with, text_of, sets, target_df)


def time_it(engines, cfg_with, text_of, sets, target_df):
    cfg = cfg_with()
    refs = [text_of[r] for r in sets["GATe 10 seatings"][0]]
    tgt = text_of["file " + target_df]
    out = {}
    for name, fn in (("load_curves, 10 files and a target", lambda: engines.load_curves(cfg, refs, tgt)),
                     ("preview_curve, 10 files", lambda: engines.preview_curve(cfg, refs)),
                     ("count_points, one file", lambda: engines.count_points(refs[0])),
                     ("graphic_eq_text, 8 filters", lambda: engines.graphic_eq_text(cfg, [dict(f, enabled=True) for f in FILTER_SETS["a typical fit"]]))):
        fn()
        n, t0 = 0, time.perf_counter()
        while time.perf_counter() - t0 < 3 and n < 200:
            fn()
            n += 1
        out[name] = (time.perf_counter() - t0) / n * 1000
        print(f"{name}: {out[name]:.2f} ms (mean of {n})")
    rep = os.path.join(ROOT, "reports", "curves-speed-python.json")
    os.makedirs(os.path.dirname(rep), exist_ok=True)
    with open(rep, "w", encoding="utf-8") as fh:
        json.dump(out, fh, indent=1)


if __name__ == "__main__":
    main()
