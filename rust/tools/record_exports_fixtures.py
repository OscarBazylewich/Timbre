"""Records what the app does today when it saves an EQ (Save filters), as the fixtures the Rust exports crate is
checked against (rust/exports/tests/fixtures/exports.json). Run it again after a change to eq\\exports.py:

    ".venv\\Scripts\\python.exe" rust\\tools\\record_exports_fixtures.py

It works on a temporary copy of the app as the tag python-final has it (fixtures_common.py: never your files,
settings, Equalizer APO or registry) and calls the app's own functions:
- each format's text and notes (apo_text, soundsource_text, poweramp_json, uapp_xml, voicemeeter_xml, rockbox_cfg)
  as write() makes them, for chosen EQs (shelves, switched-off filters, many filters, every refusal, extreme
  pre-amps, odd names) and EQs made at random (seeded), and for_app of each EQ app for some of them;
- exports.write after clean_filters and clean_preamp, as Save filters does, each case in a folder of the copy's own:
  its answer, its notes and every file it leaves, byte for byte (the encodings, line ends and names; each sample
  rate's GraphicEQ text); of a convolution WAV its head exactly and some of its samples (the start, every n-th one
  and the end, where a ringing one fades) for the Rust check within 1e-6;
- preamp_value, clean_preamp, file_base, file_names (and their refusals), files_to_replace and writable;
- impulse_response at other sample rates, its refusals and a filter that can't be played;
- engines.biquad and engines.eq_gain on the notes' grid (np.geomspace(20, 20000, 1000)): the maths of the notes.
Every input reaches Python as the Rust test reads it (through JSON text: 20 and 20.0, large integers kept). A file's
bytes are kept as text, one character per byte (latin-1), and each format's text as its length and CRC-32;
samples as base64 of their little-endian floats (a WAV file's 32-bit ones, impulse_response's 64-bit ones). An error
is kept as its type and the words the app says. The copy goes to the Recycle Bin at the end.
"""
import base64
import json
import os
import random
import struct
import sys
import zlib

from fixtures_common import ROOT, app_copy, from_copy, write_fixture

OUT = os.path.join(ROOT, "rust", "exports", "tests", "fixtures", "exports.json")
BIG = 10 ** 400  # (an integer no float holds: only a hand-made request has one)
WAV_HEAD = 58  # (RIFF and WAVE, the fmt chunk of 18 bytes, the fact chunk, the data chunk's head)


def same(v):
    """v as the Rust test reads it: through JSON text."""
    return json.loads(json.dumps(v))


def outcome(fn, *args):
    """{"ok": fn(*args)}, or {"error": the type of what it raised, "words": its words}."""
    try:
        return {"ok": fn(*args)}
    except Exception as e:  # (recorded: the Rust checks compare the words)
        return {"error": type(e).__name__, "words": str(e)}


# ---------------------------------------------------------------- the EQs

def shelf_and_peak():
    return [{"type": "LSQ", "freq": 105, "gain": 3.5, "q": 0.7}, {"type": "PK", "freq": 1000, "gain": -2.3, "q": 1.41}]


def methods_grid():
    """test_exports.py's EQ of the methods' values (whole Hz, 0.1 dB, Q to 0.01) with a low shelf first."""
    grid = [{"type": "PK", "freq": 20 + 37 * i, "gain": round(-6 + 0.7 * i, 1), "q": round(0.5 + 0.37 * i, 2)}
            for i in range(16)]
    return [{"type": "LSQ", "freq": 105, "gain": 4.5, "q": 0.71}] + grid


def peaks(n, gain=0.1, q=1):
    return [{"type": "PK", "freq": 100 + 50 * i, "gain": gain, "q": q} for i in range(n)]


LONG_NAME = "D" * 60 + " to " + "T" * 60 + " - best fit 10f"
ODD_NAME = "Caf\u00e9 & \u201cB\u00e4ss\u201d <b> 'quote' \u2615 \U0001F3A7 \u4e2d"
# (label, filters, raw pre-amp, name)
CHOSEN = [
    ("shelf and peak", shelf_and_peak(), -3.5, "Selftest - best fit 2f"),
    ("the methods' values", methods_grid(), -6, "Grid"),
    ("one peak", [{"type": "PK", "freq": 1000, "gain": 2, "q": 1}], -2.0, "Atomic"),
    ("switched off ones", [{"type": "PK", "freq": 60, "gain": 4, "q": 0.9, "enabled": False},
                           {"type": "HSQ", "freq": 8000, "gain": -3.5, "q": 0.71},
                           {"type": "LSQ", "freq": 90, "gain": 2.5, "q": 0.6, "enabled": False},
                           {"type": "PK", "freq": 3000, "gain": 1.5, "q": 2}], -1.5, "Off"),
    ("all off", [{"type": "PK", "freq": 1000, "gain": 3, "q": 1, "enabled": False}], -3, "All off"),
    ("no filters", [], 0, "Empty"),
    ("decimals", [{"type": "PK", "freq": 100.25, "gain": 0.05, "q": 0.0349},
                  {"type": "HSQ", "freq": 1234.567, "gain": -0.05, "q": 0.0351},
                  {"type": "PK", "freq": 20.004, "gain": 0.04, "q": 26.9996},
                  {"type": "LSQ", "freq": 19999.995, "gain": 34.96, "q": 0.1449}], -35, "Decimals"),
    ("tiny and huge Q", [{"type": "PK", "freq": 1000, "gain": 2, "q": 0.03}, {"type": "PK", "freq": 50, "gain": -4,
                                                                             "q": 27}], -2, "Q"),
    ("Rockbox's Q limit", [{"type": "PK", "freq": 6000, "gain": 6, "q": 8.44}], -6, "x"),
    ("Poweramp's gain limit", [{"type": "PK", "freq": 1000, "gain": 16, "q": 1}], -16, "x"),
    ("USB Audio Player PRO's limits", [{"type": "PK", "freq": 1000, "gain": 25, "q": 12}], -25, "x"),
    ("Voicemeeter's gain limit", [{"type": "PK", "freq": 1000, "gain": 20, "q": 1}], -20, "x"),
    ("USB Audio Player PRO's pre-amp", [{"type": "PK", "freq": 100, "gain": 15, "q": 1},
                                        {"type": "PK", "freq": 120, "gain": 12, "q": 1}], -24.0, "x"),
    ("a cut of 0.1 dB", [{"type": "PK", "freq": 1000, "gain": -0.1, "q": 1}], 0, "Cut"),
    ("a pre-amp too small by hand", [{"type": "PK", "freq": 1000, "gain": 6, "q": 1}], -3, "Hand"),
    ("wider Q adds up", [{"type": "PK", "freq": f, "gain": 10, "q": 0.149} for f in (900, 1000, 1100)], -12.3,
     "Clip"),
    ("20 filters", peaks(20), -0.1, "Many 20"),
    ("21 filters", peaks(21), -0.1, "Many 21"),
    ("32 filters", peaks(32), -0.1, "Many 32"),
    ("33 filters", peaks(33), -0.1, "Many 33"),
    ("7 peaks", peaks(7, 2, 2), -5, "Seven"),
    ("11 peaks", peaks(11, 1, 3), -3, "Eleven"),
    ("two low shelves", [{"type": "LSQ", "freq": 80, "gain": 3, "q": 0.7}, {"type": "LSQ", "freq": 200, "gain": 2,
                                                                            "q": 0.7}], -5, "Two"),
    ("9 peaks and two shelves", peaks(9, 1, 1) + [{"type": "LSQ", "freq": 40, "gain": 3, "q": 0.7},
                                                  {"type": "HSQ", "freq": 12000, "gain": -2, "q": 0.7}], -4, "Nine"),
    ("precut past 24 dB", [{"type": "PK", "freq": 2000, "gain": 30, "q": 2}], -30.2, "Loud"),
    ("pre-amp -24.04", [{"type": "PK", "freq": 2000, "gain": 24, "q": 2}], -24.04, "Edge"),
    ("pre-amp -24.06", [{"type": "PK", "freq": 2000, "gain": 24, "q": 2}], -24.06, "Edge"),
    ("pre-amp -20.01", [{"type": "PK", "freq": 2000, "gain": 20, "q": 2}], -20.01, "Edge"),
    ("a positive pre-amp", [{"type": "PK", "freq": 300, "gain": -6, "q": 0.5}], 3, "Up"),
    ("a pre-amp of -1e300", [{"type": "PK", "freq": 300, "gain": -6, "q": 0.5}], -1e300, "Huge"),
    ("a pre-amp of 7000", [{"type": "PK", "freq": 300, "gain": -6, "q": 0.5}], 7000, "Huge"),
    ("half Hz and halves", [{"type": "PK", "freq": 104.5, "gain": 2.25, "q": 0.705},
                            {"type": "LSQ", "freq": 105.5, "gain": -2.35, "q": 0.75},
                            {"type": "HSQ", "freq": 2500.5, "gain": 0.25, "q": 0.65}], -2.3, "Halves"),
    ("a long name", shelf_and_peak(), -3.5, LONG_NAME),
    ("odd characters", shelf_and_peak(), -3.5, ODD_NAME),
    ("a reserved name", shelf_and_peak(), -3.5, "CON"),
    ("an empty name", shelf_and_peak(), -3.5, ""),
    ("text numbers", [{"type": "PK", "freq": "250", "gain": " -3.5 ", "q": "1_0"}, {"freq": "1e3", "gain": True,
                                                                                    "q": 1}], "-4", "Typed"),
]
# (the EQs whose for_app is kept for every EQ app)
FOR_APP = ("shelf and peak", "the methods' values", "decimals", "tiny and huge Q", "USB Audio Player PRO's limits",
           "half Hz and halves", "switched off ones", "wider Q adds up")


def random_eqs(n, seed):
    """EQs made at random: the methods' values mostly (whole Hz, 0.1 dB, Q to 0.01), some typed with more decimals,
    some filters switched off, each type, at every limit of the filter editor."""
    rnd = random.Random(seed)
    out = []
    for i in range(n):
        count = rnd.choice([0, 1, 2, 3, 4, 5, 6, 6, 7, 8, 8, 9, 10, 10, 11, 12, 16, 24, 33])
        fl = []
        for _ in range(count):
            t = rnd.choices(["PK", "LSQ", "HSQ"], [7, 1.5, 1.5])[0]
            f = 20 * 1000 ** rnd.random()
            f = min(max(round(f) if rnd.random() < 0.7 else round(f, rnd.choice([1, 2, 3])), 20), 20000)
            g = 0 if rnd.random() < 0.04 else round(rnd.uniform(-36, 35), rnd.choice([1, 1, 1, 1, 2, 3]))
            q = min(max(round(0.03 * 900 ** rnd.random(), rnd.choice([2, 2, 2, 1, 3])), 0.03), 27)
            filt = {"type": t, "freq": f, "gain": g, "q": q}
            if rnd.random() < 0.08:
                filt["enabled"] = False
            fl.append(filt)
        top = max([x["gain"] for x in fl if x.get("enabled", True)] + [0])
        pre = (round(-top - rnd.choice([0, 0, 0.04, 0.3, 1.0, 7.0]), rnd.choice([1, 2])) if rnd.random() > 0.08
               else round(rnd.uniform(-3, 6), 2))
        out.append((f"random {i}", fl, pre, f"Random {i} - best fit {count}f"))
    return out


# ---------------------------------------------------------------- recording

def record_tables(exports):
    return {"formats": list(exports.FORMATS), "endings": exports.ENDINGS, "name_max": exports.NAME_MAX,
            "apps": {k: {"name": v["name"], **{x: list(v[x]) for x in ("freq", "gain", "q") if x in v},
                         "digits": list(v["digits"])} for k, v in exports.APPS.items()},
            "limits": [exports.SQUIGLINK_FILTERS, exports.EASYEFFECTS_FILTERS, exports.UAPP_BANDS,
                       exports.SOUNDSOURCE_FILTERS, exports.VOICEMEETER_CELLS, exports.ROCKBOX_PEAKS]}


def cfg_of(settings, qd=None, rate=None, sample_rate=None, **ticks):
    """Settings as Save filters gets them (with_auto), reduced to what exports reads: "export", and "site" for the
    GraphicEQ text. q_decimals and convolution_rate have no box (eq.settings.FIXED); a test sets them after
    with_auto."""
    cfg = settings.with_auto({"export": ticks, "site": {"sample_rate": sample_rate or 48000}})
    if qd is not None:
        cfg["export"]["q_decimals"] = qd
    if rate is not None:
        cfg["export"]["convolution_rate"] = rate
    return {"export": cfg["export"], "site": cfg["site"]}


def kept_text(text):
    """A format's text as the fixture keeps it: its length and the CRC-32 of its UTF-8 (zlib's), or None for an EQ
    the format can't hold. (The write cases keep whole files.)"""
    if text is None:
        return None
    raw = text.encode("utf-8")
    return {"len": len(raw), "crc32": zlib.crc32(raw)}


def format_text(exports, fmt, cfg, filters, pre, safe, notes):
    """One format's text as write() makes it (None for an EQ the format can't hold)."""
    return {"apo": lambda: exports.apo_text(cfg, filters, pre, notes),
            "soundsource": lambda: exports.soundsource_text(cfg, filters, pre, notes),
            "poweramp": lambda: exports.poweramp_json(filters, pre, safe, notes),
            "uapp": lambda: exports.uapp_xml(filters, pre, safe, notes),
            "voicemeeter": lambda: exports.voicemeeter_xml(filters, pre, notes),
            "rockbox": lambda: exports.rockbox_cfg(filters, pre, notes)}[fmt]()


def record_texts(exports, cfgs, eqs):
    """Each format's text and notes as write() makes them (the pre-amp rounded, the name made safe); with Q
    decimals 1 too for the two formats that read it."""
    out = []
    for label, filters, preamp, name in eqs:
        f = exports.clean_filters(same(filters))
        pre = exports.preamp_value(exports.clean_preamp(same(preamp)))
        safe = exports.file_base(same(name))
        texts = {}
        for qd, cfg in cfgs:
            for fmt in ("apo", "soundsource", "poweramp", "uapp", "voicemeeter", "rockbox"):
                if qd == 3 or fmt in ("apo", "soundsource"):
                    notes = []
                    text = format_text(exports, fmt, cfg, f, pre, safe, notes)
                    texts[f"{fmt} {qd}"] = {"text": kept_text(text), "notes": notes}
        out.append({"label": label, "texts": texts})
    return out


def record_for_app(exports, eqs):
    out = []
    for label, filters, _pre, _name in eqs:
        if label not in FOR_APP:
            continue
        f = exports.clean_filters(same(filters))
        for app in exports.APPS:
            for qd in ((3, 1) if app in ("apo", "soundsource") else (3,)):
                applied, past = exports.for_app(app, f, qd)
                out.append({"label": label, "app": app, "q_decimals": qd, "applied": applied, "past": past})
    return out


def floats_b64(values, fmt):
    return base64.b64encode(struct.pack(f"<{len(values)}{fmt}", *values)).decode("ascii")


def kept_samples(values, fmt, start, middle, end):
    """Some of a WAV's or a response's samples as base64: the first `start`, every n-th of about `middle`, and the
    last `end`."""
    n = len(values)
    stride = max(1, n // middle)
    return {"frames": n, "start": floats_b64(list(values[:start]), fmt), "stride": stride,
            "every": floats_b64(list(values[::stride]), fmt), "end": floats_b64(list(values[max(0, n - end):]), fmt)}


def wav_record(raw):
    """A WAV file as the fixture keeps it: its head, byte for byte, and some samples of its left channel (the right
    one is the same: checked here)."""
    data = raw[WAV_HEAD:]
    if len(data) % 8:
        raise SystemExit("a convolution WAV with half a frame: nothing recorded")
    values = struct.unpack(f"<{len(data) // 4}f", data)
    if values[0::2] != values[1::2]:
        raise SystemExit("a convolution WAV whose channels differ: nothing recorded")
    return {"head": raw[:WAV_HEAD].decode("latin-1"), **kept_samples(values[0::2], "f", 256, 512, 256)}


def file_record(path):
    with open(path, "rb") as fh:
        raw = fh.read()
    return {"wav": wav_record(raw)} if path.lower().endswith(".wav") else {"bytes": raw.decode("latin-1")}


def folder_record(folder):
    if not os.path.isdir(folder):
        return None
    return {n: file_record(os.path.join(folder, n)) for n in sorted(os.listdir(folder))}


def save(exports, cfg, filters, preamp, name, formats, folder, notes):
    """write() as Save filters calls it: {"written": [[format, file name]], "preamp": the pre-amp written}."""
    f, p = exports.clean_filters(same(filters)), exports.clean_preamp(same(preamp))
    written, pre = exports.write(same(cfg), f, p, same(name), same(formats), out_dir=folder, notes=notes)
    return {"written": [[k, os.path.basename(v)] for k, v in written.items()], "preamp": pre}


def record_writes(exports, settings, work):
    """write() as Save filters calls it (clean_filters and clean_preamp first), each case into a folder of its own:
    what it answers, its notes and every file it leaves."""
    chosen = {label: (filters, preamp, name) for label, filters, preamp, name in CHOSEN}
    every = {k: True for k in exports.FORMATS}
    texts_only = {k: k != "convolution" for k in exports.FORMATS}
    cases = [(f"every format: {label}", cfg_of(settings, **every), *chosen[label], None) for label in (
        "shelf and peak", "one peak", "all off", "a positive pre-amp", "a pre-amp of 7000", "wider Q adds up")]
    cases += [(f"the text formats: {label}", cfg_of(settings, **texts_only), *chosen[label], None) for label in (
        "switched off ones", "33 filters", "odd characters", "a long name", "a reserved name", "an empty name",
        "decimals", "the methods' values")]
    cases += [
        ("21 filters", cfg_of(settings), *chosen["21 filters"], None),
        ("USB Audio Player PRO and Poweramp with odd characters", cfg_of(settings, uapp=True, poweramp=True, apo=False),
         *chosen["one peak"][:2], ODD_NAME, None),
        ("a deep bass peak that rings", cfg_of(settings, convolution=True, apo=False),
         [{"type": "PK", "freq": 20, "gain": 12, "q": 6}], -12, "Ring", None),
        ("a high shelf, a cut and a low peak", cfg_of(settings, convolution=True, apo=False),
         [{"type": "HSQ", "freq": 9000, "gain": 6, "q": 0.7}, {"type": "PK", "freq": 3000, "gain": -9, "q": 4},
          {"type": "PK", "freq": 45, "gain": 5, "q": 2.5}], -6.4, "Mixed", None),
        ("a narrow peak that rings on past the end", cfg_of(settings, convolution=True, apo=False),
         [{"type": "PK", "freq": 20, "gain": 35, "q": 27}], 0, "Rings on", None),
        ("a response of middle length", cfg_of(settings, convolution=True, apo=False),
         [{"type": "PK", "freq": 40, "gain": 10, "q": 4}], -10, "Middle", None),
        ("a pre-amp lower than any sound", cfg_of(settings, convolution=True, apo=False),
         [{"type": "PK", "freq": 1000, "gain": 2, "q": 1}], -1e300, "Silent", None),
        ("GraphicEQ at 44.1 kHz", cfg_of(settings, graphic=True, apo=False, sample_rate=44100),
         methods_grid(), -6, "Rate", None),
        ("GraphicEQ at 96 kHz", cfg_of(settings, graphic=True, sample_rate=96000), shelf_and_peak(), -3.5, "Rate",
         None),
        ("no format ticked", cfg_of(settings, apo=False), shelf_and_peak(), -3.5, "None", None),
        ("formats asked by name", cfg_of(settings), shelf_and_peak(), -3.5, "Asked", ["rockbox", "apo", "rockbox"]),
        ("a format asked that doesn't exist", cfg_of(settings), shelf_and_peak(), -3.5, "Asked", ["apo", "APO"]),
        ("formats asked as a text", cfg_of(settings), shelf_and_peak(), -3.5, "Asked", "apo"),
        ("Q decimals 1", cfg_of(settings, qd=1, soundsource=True), [{"type": "PK", "freq": 1000, "gain": 2,
                                                                     "q": 0.04}], -2.0, "Q1", None),
        ("a pre-amp of 1e308", cfg_of(settings), shelf_and_peak(), 1e308, "Too much", None),
        ("a pre-amp that isn't a number", cfg_of(settings), shelf_and_peak(), "x", "Wrong", None),
        ("a filter that isn't a number", cfg_of(settings), [{"freq": 100, "gain": "x", "q": 1}], -1, "Wrong", None),
        ("a pre-amp too large for a float", cfg_of(settings), shelf_and_peak(), BIG, "Wrong", None),
    ]
    out = []
    for i, (label, cfg, filters, preamp, name, formats) in enumerate(cases):
        folder = os.path.join(work, "w", f"{i:03}")
        notes = []
        got = outcome(save, exports, cfg, filters, preamp, name, formats, folder, notes)
        out.append({"label": label, "cfg": cfg, "filters": filters, "preamp": preamp, "name": name, "formats": formats,
                    "outcome": got, "notes": notes, "files": folder_record(folder)})
    return out


def record_impulses(exports):
    """impulse_response as it is: at each sample rate, with filters it refuses or can't play."""
    cases = [
        ("shelf and peak", shelf_and_peak(), -3.5, 48000),
        ("shelf and peak at 96 kHz", shelf_and_peak(), -3.5, 96000),
        ("shelf and peak at 44.1 kHz", shelf_and_peak(), -3.5, 44100),
        ("too high for 44.1 kHz", [{"type": "PK", "freq": 23000, "gain": 2, "q": 1}], -2, 44100),
        ("too high, switched off", [{"type": "PK", "freq": 23000, "gain": 2, "q": 1, "enabled": False}], -2, 44100),
        ("too high, no gain", [{"type": "PK", "freq": 23000, "gain": 0, "q": 1}], -2, 44100),
        ("a filter that grows", [{"type": "PK", "freq": 1000, "gain": 3, "q": -1}], -3, 48000),
        ("rings past the end at 96 kHz", [{"type": "PK", "freq": 20, "gain": 12, "q": 8}], -12, 96000),
        ("a narrow peak that rings on", [{"type": "PK", "freq": 20, "gain": 35, "q": 27}], 0, 48000),
        ("a narrow peak that rings on at 96 kHz", [{"type": "PK", "freq": 20, "gain": 35, "q": 27}], 0, 96000),
        ("a pre-amp that clips", [{"type": "PK", "freq": 1000, "gain": -6, "q": 1}], 6, 48000),
        ("no filters", [], -1, 48000),
    ]
    out = []
    for label, filters, preamp, fs in cases:
        notes = []
        h = exports.impulse_response(same(filters), preamp, fs, notes)
        out.append({"label": label, "filters": filters, "preamp": preamp, "fs": fs, "notes": notes,
                    "response": None if h is None else kept_samples([float(x) for x in h], "d", 128, 256, 128)})
    return out


def names_of(exports, cfg, name, asked):
    return [[k, v] for k, v in exports.file_names(cfg, name, asked).items()]


def record_names(exports, settings):
    names = ["", " ", "." * 5, "CON", "con.txt", "NUL.txt", "LPT1", "COM\u00b9", "a:b:$DATA", "..\\..\\evil",
             "C:\\Windows\\x", "x/../../y", "\\\\host\\share\\z", "name\x00with\x1fcontrol", "a" * 400,
             "graph\u202egnp.exe", "My: EQ?", LONG_NAME, ODD_NAME, "D" * 200, "D " * 80 + "- 10 filters",
             "Truthear GATe - B&K 5128, 10 seatings to Diffuse field 5128 -1dB per octave (AutoEq) - best fit 10f",
             "x" * 120 + " - " + "y" * 54, "x" * 120 + " - " + "y" * 56, "w" * 60 + " (" + "v" * 70 + " - 8 filters",
             "\U0001F3A7" * 130 + " - 8 filters", "Caf\u00e9 " * 30 + "- best fit, edited", "a - b - c - d",
             " - " * 50, "Name. - 3 filters...", "x" * 108 + "\u2026", "-" * 120, "abcdefgh - yz", "ab cdefgh - yz"]
    bases = [[n, m, exports.file_base(same(n), m) if m else exports.file_base(same(n))]
             for n in names for m in (None, 30, 5)]
    cfg = cfg_of(settings, poweramp=True, convolution=True)
    cfg441 = cfg_of(settings, rate=44100)
    asked = [None, [], ["apo"], ["convolution", "graphic"], list(exports.FORMATS), ["apo", "APO"], ["Apo"], "apo",
             [5], [None], {"a": 1}, 7, True, 0, "", ["apo", "apo"], [1.5]]
    file_names = [[c, n, a, outcome(names_of, exports, same(c), same(n), same(a))]
                  for c in (cfg, cfg441) for n in ("My: EQ?", LONG_NAME) for a in asked]
    return {"file_base": bases, "file_names": file_names}


def record_numbers(exports):
    values = [-3.55, -6.6, -6.6000000001, -6.65, -0.04, -0.05, -0.0, 0, 0.0, 1e-10, -1e-10, -9e-11, 5.55, 2.5, -2.45,
              -24.04, -24.06, 1e300, -1e300, 1.7e307, -1.7e307, 1e308, -1e308, -26.700000000000003, 0.1 + 0.2,
              -12.999999999, -3, -7.25, 123456.78]
    rnd = random.Random(7)
    values += [round(rnd.uniform(-40, 10), rnd.choice([1, 2, 3, 6])) for _ in range(60)]
    pre = [[v, outcome(exports.preamp_value, same(v))] for v in values]
    raw = [-3, -3.5, "-3.5", " -3.5 ", "x", None, [], {}, True, False, "1e309", "nan", "-inf", "\u0661\u0662", "1_000",
           "", BIG, -BIG, 10 ** 20, 1e308]
    clean = [[v, outcome(exports.clean_preamp, same(v))] for v in raw]
    return {"preamp_value": pre, "clean_preamp": clean}


def record_replace(exports, settings, work):
    """files_to_replace: the files of those names already there, with and without the filters; and writable."""
    every = cfg_of(settings, **{k: True for k in exports.FORMATS})
    shelf = [{"type": "LSQ", "freq": 100, "gain": 3, "q": 0.7}]
    all_names = list(exports.file_names(every, "Atomic").values())
    cases = [
        ("the test's: an app's file it won't write", every, "Atomic", ["apo", "uapp"], all_names, shelf),
        ("every file there, no filters", every, "Atomic", None, all_names, None),
        ("every file there, a shelf", every, "Atomic", None, all_names, shelf),
        ("every file there, 33 peaks", every, "Atomic", None, all_names, peaks(33)),
        ("some there", every, "Atomic", None, ["Atomic - filters.txt", "Atomic - convolution 48 kHz.wav",
                                               "Other - filters.txt"], shelf_and_peak()),
        ("none there", every, "Atomic", ["apo"], [], None),
        ("the name made safe", every, "My: EQ?", ["apo", "poweramp"], ["My_ EQ_ - Poweramp.json",
                                                                        "My_ EQ_ - filters.txt"], None),
        ("an unknown format", every, "Atomic", ["uapp", "nope"], all_names, None),
        ("asked in another order", every, "Atomic", ["rockbox", "graphic", "apo"], all_names, None),
    ]
    out = []
    for i, (label, cfg, name, formats, there, filters) in enumerate(cases):
        folder = os.path.join(work, "r", f"{i:03}")
        os.makedirs(folder)
        for n in there:
            open(os.path.join(folder, n), "a").close()
        f = None if filters is None else exports.clean_filters(same(filters))
        got = outcome(exports.files_to_replace, same(cfg), same(name), same(formats), folder, f)
        out.append({"label": label, "cfg": cfg, "name": name, "formats": formats, "there": there, "filters": filters,
                    "outcome": got})
    cfgs = [every, cfg_of(settings, rate=44100)]
    writable = [[i, label, fmt, exports.writable(same(c), fmt, exports.clean_filters(same(filters)))]
                for i, c in enumerate(cfgs) for label, filters, _p, _n in CHOSEN for fmt in exports.FORMATS]
    return {"files_to_replace": out, "writable_cfgs": cfgs, "writable": writable}


def record_maths(engines, np):
    """The maths of the notes: their grid, engines.biquad and engines.eq_gain on it, as they are (no rounding)."""
    grid = np.geomspace(20, 20000, 1000)
    coefficients = [[t, f, g, q, fs, [float(x) for x in engines.biquad(t, f, g, q, fs)]]
                    for t in ("PK", "LSQ", "HSQ") for f in (20, 1000, 19999.5) for g in (-36, 3.5, 35)
                    for q in (0.03, 0.71, 27) for fs in (48000, 44100)]
    sets = [methods_grid(), [{"type": "PK", "freq": 6000, "gain": 6, "q": 6.4, "enabled": True},
                             {"type": "LSQ", "freq": 0, "gain": 3, "q": 1}, {"type": "PK", "freq": 500, "gain": 3,
                                                                              "q": 1, "enabled": False}]]
    gains = [[s, [float(x) for x in engines.eq_gain(grid, s, 48000)]] for s in sets]
    return {"grid": [float(x) for x in grid], "biquad": coefficients, "eq_gain": gains}


def main():
    if sys.argv[1:]:
        raise SystemExit(__doc__)
    with app_copy() as app:
        import numpy as np
        from eq import engines, exports, settings
        import textfile
        from_copy(app, engines, exports, settings, textfile)
        work = os.path.join(app.base, "work")
        eqs = CHOSEN + random_eqs(80, 2026)
        cfgs = [(3, cfg_of(settings)), (1, cfg_of(settings, qd=1))]
        write_fixture(OUT, {
            "tables": record_tables(exports),
            "eqs": [{"label": label, "filters": f, "preamp": p, "name": n} for label, f, p, n in eqs],
            "text_cfgs": {str(qd): cfg for qd, cfg in cfgs},
            "texts": record_texts(exports, cfgs, eqs),
            "for_app": record_for_app(exports, eqs),
            "numbers": record_numbers(exports),
            "names": record_names(exports, settings),
            "writes": record_writes(exports, settings, work),
            "replace": record_replace(exports, settings, work),
            "impulses": record_impulses(exports),
            "maths": record_maths(engines, np),
        })


if __name__ == "__main__":
    main()
