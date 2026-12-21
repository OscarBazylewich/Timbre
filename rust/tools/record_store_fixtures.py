"""Records what the app does today with the EQ part's own files, as the fixtures the Rust store crate is checked
against (rust/store/tests/fixtures/store.json). Run it again after a change to eq\\inputs.py, eq\\history.py,
eq\\listening.py, eq\\bring_over.py, rigs.py's record_source / forget_source, exports.clean_filters or the page's
History key (ui\\eq_page_history.py's filters_fingerprint):

    ".venv\\Scripts\\python.exe" rust\\tools\\record_store_fixtures.py

It works on a temporary copy of the app as the tag python-final has it (fixtures_common.py: never your files,
settings, Equalizer APO or registry) and calls the app's own functions, each file in a folder of the copy's own:
- eq.inputs: device_name of the tests' names, of odd ones and of seeded random sets; guess_kind; the k-th name of a
  set (_numbered); sequences of adds, removes, moves and the lists (state, selected) on a Targets and Measurements
  folder pair, with the files each step changed (TS-D11: names stored safely, a new set numbered as one device,
  files that aren't curves refused);
- exports.clean_filters of filters as the page and hand-edited files send them (the words of each refusal);
- eq.history: _clean of entries of every form, sequences of adds, removes, restores and reads with the clock set at
  each step and history.json after each (the same EQ again, the limit, Undo), files of another form and damaged ones
  (set aside, TS-D13), and the page's History key (EqHistory.filters_fingerprint);
- eq.listening: _clean of EQs of every form, sequences of puts and gets (the 12-EQ and 300-list limits, a list looked
  at once a day) with listen.json after each, and hand-edited or damaged files;
- eq.rigs: record_source and forget_source with sources.json's bytes after each step (indent 1, CRLF);
- eq.bring_over: AutoEQ Local's folder brought over into a copy's folders (what is copied, in which order, what is
  kept), its sources.json merged, and the second time (nothing);
- Python's own rules the name patterns rely on: the classes \\s and \\w of its regular expressions over every
  character, and the characters past ASCII each letter matches under re.IGNORECASE;
- texts with characters that don't print, inside lists and objects (str() escapes them as repr() does): the
  filters' words for such a type, History's and the EQs to compare's sequences with history.json and listen.json;
- a read-only file: Delete refused after its second of tries (the words), Move allowed.
Every input reaches Python as the Rust test reads it (through JSON text: 20 and 20.0, NaN and large integers kept);
results are kept as JSON text, errors as their type and the words the app says. A text or file over 4,000 characters
is kept as its sha1 and size. The copy goes to the Recycle Bin at the end.
"""
import hashlib
import json
import os
import random
import re
import stat
import string
import sys

from fixtures_common import FIXED_TIME, ROOT, app_copy, fixed_clock, from_copy, write_fixture

OUT = os.path.join(ROOT, "rust", "store", "tests", "fixtures", "store.json")
NAN, INF = float("nan"), float("inf")
LONG = 4000
# (the tests' curve: 80 points from 20 Hz)
CURVE = "".join(f"{20 * 1.1 ** i:.2f}\t{80 + i % 5}\n" for i in range(80))
OTHER = CURVE.replace("\t8", "\t7", 5)
CRLF = CURVE.replace("\n", "\r\n")
COMMAS = "Frequency;dB\n" + "".join(f"{20 * 1.1 ** i:.2f};{80 + i % 5},5\n".replace(".", ",", 1) for i in range(80))
BIG = 10 ** 400  # (an integer no float holds: only a hand-edited file has one)
DEEP = "[" * 2000  # (deeper than Python's json reads, and than Rust's reader takes)


def text(v):
    """A value as json.dumps writes it (NaN words included)."""
    return json.dumps(v)


def same(v):
    """v as the Rust test reads it: through JSON text."""
    return json.loads(text(v))


def kept(t):
    """A text as the fixture keeps it: whole up to LONG characters, else its sha1 (of its UTF-8) and size."""
    if len(t) <= LONG:
        return {"text": t}
    return {"sha1": hashlib.sha1(t.encode("utf-8")).hexdigest(), "size": len(t)}


def outcome(fn, *args):
    """{"ok": fn(*args) as JSON text (kept())}, or {"error": the type of what it raised, "words": its words}."""
    try:
        got = text(fn(*args))
    except Exception as e:  # (recorded: the Rust checks compare the words, or say what Rust does instead)
        return {"error": type(e).__name__, "words": str(e)}
    return {"ok": kept(got)}


def blob(raw):
    """A file's bytes: as text (kept()) when they are UTF-8, else as hex."""
    try:
        return kept(raw.decode("utf-8"))
    except UnicodeDecodeError:
        return {"hex": raw.hex()}


def file_blob(path):
    if not os.path.isfile(path):
        return None
    with open(path, "rb") as fh:
        return blob(fh.read())


def snapshot(top):
    """{path below top: bytes, or None for a folder}."""
    out = {}
    for d, subs, names in os.walk(top):
        for s in subs:
            out[os.path.relpath(os.path.join(d, s), top)] = None
        for n in names:
            with open(os.path.join(d, n), "rb") as fh:
                out[os.path.relpath(os.path.join(d, n), top)] = fh.read()
    return out


def changes(before, after):
    """[[path, what it is now: blob, {"folder": true}, or null when gone]] of each path that changed, by name."""
    out = []
    for p in sorted(set(before) | set(after)):
        if p in before and p in after and before[p] == after[p]:
            continue
        if p not in after:
            out.append([p, None])
        else:
            out.append([p, {"folder": True} if after[p] is None else blob(after[p])])
    return out


# ---------------------------------------------------------------- your targets and measurements (eq.inputs)
SAMPLE = [f"Truthear GATe (Wide Bore Tips) (L800 IEM) {c}{n}.txt" for c in "LR" for n in range(1, 6)]
NAME_LISTS = [
    ["GATe Wide L1.txt", "GATe Wide R5.txt"], [], ["GATe Wide L1.txt"], ["HD 600.txt"],
    ["Foo (Bar) 1 L.txt", "Foo (Bar) 1 R.txt", "Foo (Bar) 2 L.txt"], ["Foo (Bar) 1 L.txt", "Foo (Bar) 1 R.txt"],
    ["IE 900 L.txt", "IE 900 R.txt"], SAMPLE, SAMPLE[:1], SAMPLE[3:7],
    ["Dup L1.txt", "Dup R1.txt"], ["Dup (2) L1.txt", "Dup (2) R1.txt", "Dup (2) L2.txt"],
    ["X (Left).txt", "X (Right).txt"], ["X (Left).txt"], ["HD600_L.csv", "HD600_R.csv"], ["HD600_R.csv"],
    ["a [L].txt", "a [R].txt"], ["L.txt"], ["Left.txt"], ["L1.txt", "R1.txt"], [" spaced L1 .txt"],
    ["x.y.z L.txt", "x.y.z R.txt"], ["Foo (Bar) 1.txt"], ["Foo (Bar) 12.txt", "Foo (Bar) 12 R.txt"],
    ["Foo (Bar) 123.txt"], ["IEM L\u0661.txt", "IEM R\u0662.txt"], ["Iem left.TXT", "Iem right.TXT"],
    ["no ext L1", "no ext R1"], [".hidden L.txt"], [".txt"], ["A_L1.txt", "B_R1.txt", "A_R1.txt"],
    ["Foo - L.txt", "Foo - R.txt"], ["Foo-L-1.txt", "Foo-R-2.txt"], ["Foo_left_3.txt"], ["Foo (L)", "Foo (R)"],
    ["Foo L 12.txt", "Foo R 99.txt"], ["Foo L 123.txt"], ["Model 2 L.txt", "Model 3 L.txt"],
    ["One.txt", "Two.txt", "Two.txt", "One.txt"], ["B.txt", "A.txt", "A.txt", "B.txt", "C.txt"],
    ["\u00dcn\u00efc\u00f6d\u00e9 L.txt", "\u00dcn\u00efc\u00f6d\u00e9 R.txt"], ["\u00a0nbsp L1.txt"],
    ["Foo\u2003L.txt"], ["Foo\u3000R1.txt"], ["Foo (Bar) 2.txt", "Foo (Bar) 3.txt"], ["Foo (Bar)  7.txt"],
    ["(x) 5.txt"], ["Foo LR.txt"], ["Foo L1L.txt"], ["Foo _ - L.txt"], ["Foo\tL1.txt"], ["Foo [Left] 2.txt"],
    ["Foo (Right.txt"], ["Foo [Right).txt"], ["Foo LEFT.txt", "foo right.txt"], ["\u1e1eoo \u0140.txt"],
    ["Foo \u212a.txt"], ["Foo\x1cL.txt"], ["Foo\x85R.txt"], ["a.b", "a.c"], ["dir\\x L.txt", "dir/y R.txt"],
]
BASES = ["GATe", "HD 600", "Foo (Bar)", "IE 900", "Model 2", "A_B", "x.y", "\u00dcn\u00ef", "Zero (L800 IEM)",
         "Q - R", "LR"]
ENDS = ["", " L", " R", "_L", "_R", "-L", " (Left)", " (Right)", " [L]", " Left", " right", " L1", " R5", " L12",
        "_R03", " 1 L", " 2 R", " 1", " 12", " 3 Left", "L", " L 7"]
EXT = [".txt", ".csv", ".TXT", "", ".frd"]


def random_name_lists(n, seed):
    rnd = random.Random(seed)
    out = []
    for _ in range(n):
        base = rnd.choice(BASES)
        out.append([rnd.choice([base, rnd.choice(BASES)]) + rnd.choice(ENDS) + rnd.choice(EXT)
                    for _ in range(rnd.randint(1, 5))])
    return out


KIND_NAMES = [
    "Harman IE 2019.txt", "JM-1.txt", "HD600.txt", "target.txt", "My Target.csv", "tgt.csv", "xtgt.txt", "tgt_1.txt",
    "tgt-1.txt", "df.txt", "5128 DF.csv", "pdf.txt", "DF-HRTF.txt", "dfx.txt", "ISO 11904-2.csv", "iso11904.txt",
    "ISO  11904", "iso\u00a011904", "isox11904", "ise.txt", "promise.txt", "ise2.txt", "KSI.txt", "Preference.txt",
    "diffuse field.txt", "JM1.txt", "JM-1x.txt", "jm-1\u00b2.txt", "jm--1.txt", "tgt\u0301.txt", "\u0131se.txt",
    "\u0130SE.txt", "\u212asi.txt", "\u017fe.txt", "HARMAN", "Targets", "x_df_y.txt", "x df_y.txt", "x.df.y",
    "Ise_", "_ise", "ise\u2163", "\u2163ise", "\u00b2df", "df\u00b2", "\u0661df", "d\u0301f", "Truthear GATe L1.txt",
    "", "   ", "ear target", "harmanic", "mytgt", "TGT", "(tgt)", "[df]", "ksi.", ".ksi", "iso11904x", "x iso 11904",
    "iso\x1c11904", "iso\x8511904", "\u00e9df", "df\u00e9", "\u0915\u093fdf", "ise\u0903", "dfaa\u0301",
    "\u0345df", "df\u0345", "\u0345tgt", "\u03b9se", "\u1fbedf",
]
NUMBERED = [("GATe L1.txt", 2), ("Dup L1.txt", 3), ("T.txt", 2), ("X (Left).txt", 2), ("L1.txt", 2), ("A_R.csv", 5),
            ("A - L.txt", 2), ("A__L__1.txt", 2), ("A [R].txt", 10), ("noext", 2), ("a.b.c L.txt", 4),
            ("\u00dcn\u00ef R1.txt", 999), (" L1.txt", 2), ("A L1", 1), ("A L1.txt", 1), (".txt", 2),
            ("A Left 12.TXT", 7), ("A\u3000R.txt", 2), ("Foo (Bar) 1 L.txt", 2), ("..x L.txt", 3)]


def inputs_sequences():
    """[(name, [step])]: each sequence runs on a Targets and Measurements folder pair of its own."""
    add = lambda kind, *files: {"op": "add", "kind": kind, "files": [list(f) for f in files]}
    cfg = lambda target, excluded=(): {"files": {"active_target": target, "excluded": list(excluded)}}
    long = "LONG" * 60
    return [
        ("odd names", [add("measurement", (" .txt", CURVE)), add("measurement", ("CON", CURVE)),
                       add("measurement", ("x.exe", CURVE)), add("measurement", ("   ", CURVE)),
                       add("measurement", ("a/b\\c.txt", CURVE)), add("measurement", ("C:evil.TXT", CURVE)),
                       add("measurement", ("NUL.txt", CURVE)), add("measurement", (long + ".txt", CURVE)),
                       add("measurement", (long + ".frd", CURVE)), add("measurement", ("con .csv", CURVE)),
                       add("measurement", ("tab\tand\u202enew.txt", CURVE)), add("measurement", ("ends. . ", CURVE)),
                       add("measurement", ("..txt", CURVE)), add("measurement", ("x.TSV", CURVE)),
                       add("measurement", ("\u00fcn\u00ef<>:*?|.txt", CURVE)), add("target", ("x", CURVE))]),
        ("not curves", [add("measurement", ("x.txt", "hello")), add("measurement", ("x.txt", "1000 80\n" * 500)),
                        add("measurement", ("ok L.txt", CURVE), ("bad R.txt", "20 1\n")),
                        add("target", ("short.txt", "".join(f"{20 + i} 80\n" for i in range(31)))),
                        add("target", ("just.txt", "".join(f"{20 + i} 80\n" for i in range(32)))),
                        add("target", ("zero.txt", "".join(f"{i} 80\n" for i in range(40)))), add("target")]),
        ("same names", [add("measurement", ("Dup L1.txt", CURVE), ("Dup R1.txt", CURVE)),
                        add("measurement", ("Dup L1.txt", CURVE)),
                        add("measurement", ("Dup L1.txt", OTHER), ("Dup R1.txt", CURVE), ("Dup L2.txt", OTHER)),
                        add("measurement", ("Dup L1.txt", OTHER)), add("target", ("Dup L1.txt", OTHER)),
                        {"op": "move", "kind": "measurement", "name": "Dup L1.txt"},
                        {"op": "move", "kind": "target", "name": "Dup L1.txt"},
                        add("measurement", ("Dup L1.txt", OTHER + "\n\n")),
                        add("measurement", ("Dup L1.txt", "  " + CURVE))]),
        ("commas and characters", [add("target", ("S.txt", COMMAS)), add("target", ("S.txt", COMMAS)),
                                   add("target", ("N.txt", "\0".join(CURVE))),
                                   add("target", ("R.txt", CURVE.replace("\n", "\r"))),
                                   add("target", ("U.txt", "* \u00e9t\u00e9 \U0001f3a7\n" + CURVE))]),
        # (1.7.17 writes a file with CRLF line ends as CR CR LF and then takes the same file again for another one:
        # the Rust test says what the new app does instead)
        ("line ends", [add("target", ("C.txt", CRLF)), add("target", ("C.txt", CRLF)),
                       add("target", ("C.txt", CURVE))]),
        ("remove and move", [add("target", ("T.txt", CURVE)), add("measurement", ("M L.txt", CURVE)),
                             *({"op": op, "kind": "target", "name": n} for op in ("remove", "move")
                               for n in ("", ".", "..", " . ", "x/..", "a/")),
                             {"op": "remove", "kind": "target", "name": "nothing.txt"},
                             {"op": "move", "kind": "target", "name": "nothing.txt"},
                             {"op": "move", "kind": "target", "name": "..\\Measurements\\T.txt"},
                             {"op": "move", "kind": "target", "name": "T.txt"},
                             {"op": "move", "kind": "measurement", "name": "x\\T.txt"},
                             {"op": "remove", "kind": "measurement", "name": "M L.txt"},
                             {"op": "folder", "kind": "target", "name": "dir.txt"},
                             {"op": "remove", "kind": "target", "name": "dir.txt"},
                             {"op": "move", "kind": "target", "name": "dir.txt"},
                             {"op": "remove", "kind": "target", "name": "C:T.txt"}]),
        ("the lists", [{"op": "state", "cfg": cfg("")}, {"op": "selected", "cfg": cfg("")},
                       add("target", ("B.txt", CURVE)), add("target", ("a.csv", CURVE)),
                       {"op": "write", "kind": "target", "name": "notes.md", "hex": b"x".hex()},
                       {"op": "folder", "kind": "target", "name": "Folder.TXT"},
                       {"op": "write", "kind": "target", "name": "\u00e9.frd", "hex": b"20 1".hex()},
                       {"op": "write", "kind": "target", "name": "Z.tsv", "hex": b"20 1".hex()},
                       {"op": "write", "kind": "target", "name": "_x.txt", "hex": b"20 1".hex()},
                       {"op": "state", "cfg": cfg("")}, {"op": "state", "cfg": cfg("a.csv")},
                       {"op": "state", "cfg": cfg("gone.txt")}, {"op": "selected", "cfg": cfg("a.csv")},
                       add("measurement", ("GATe L1.txt", CURVE), ("GATe R1.txt", OTHER), ("Other L.txt", CURVE)),
                       {"op": "state", "cfg": cfg("B.txt", ["Other L.txt"])},
                       {"op": "state", "cfg": cfg("B.txt", ["GATe L1.txt", "GATe R1.txt"])},
                       {"op": "selected", "cfg": cfg("B.txt", ["GATe L1.txt", "GATe R1.txt", "Other L.txt"])},
                       {"op": "selected", "cfg": cfg("B.txt", ["nothing"])},
                       {"op": "selected", "cfg": cfg("nothing", ["GATe L1.txt"])}]),
    ]


def run_inputs_step(inputs, step, top):
    op = step["op"]
    if op == "add":
        return outcome(inputs.add_files, step["kind"], [tuple(f) for f in step["files"]])
    if op == "remove":
        return outcome(inputs.remove_file, step["kind"], step["name"])
    if op == "move":
        return outcome(inputs.move_file, step["kind"], step["name"])
    if op == "state":
        return outcome(inputs.state, step["cfg"])
    if op == "selected":
        def names(c):
            t, m = inputs.selected(c)
            return [os.path.relpath(t, top), [os.path.relpath(p, top) for p in m]]
        return outcome(names, step["cfg"])
    folder = inputs.folder(step["kind"])
    os.makedirs(folder, exist_ok=True)
    if op == "write":
        with open(os.path.join(folder, step["name"]), "wb") as fh:
            fh.write(bytes.fromhex(step["hex"]))
    else:  # "folder"
        os.makedirs(os.path.join(folder, step["name"]))
    return {"ok": {"text": "null"}}


def record_inputs(inputs, work):
    sequences = []
    for name, steps in inputs_sequences():
        top = os.path.join(work, "inputs", name)
        os.makedirs(top)
        inputs.TARGET_DIR, inputs.MEAS_DIR = os.path.join(top, "Targets"), os.path.join(top, "Measurements")
        done, before = [], snapshot(top)
        for step in steps:
            step = same(step)
            got = run_inputs_step(inputs, step, top)
            after = snapshot(top)
            done.append({**step, "result": got, "changes": changes(before, after)})
            before = after
        sequences.append({"name": name, "steps": done})
    # (the 999th number: every name taken by another file, as tests\eq\test_local_files_hostile.py stands it in)
    top = os.path.join(work, "inputs", "999")
    inputs.TARGET_DIR = os.path.join(top, "Targets")
    real = inputs._free_or_same
    inputs._free_or_same = lambda path, content: False
    try:
        full = outcome(inputs.add_files, "target", [("T.txt", CURVE)])
    finally:
        inputs._free_or_same = real
    lists = NAME_LISTS + random_name_lists(300, 7)
    return {
        "curve": CURVE,
        "device_name": [[names, inputs.device_name(names)] for names in lists],
        "guess_kind": [[n, inputs.guess_kind(n)] for n in KIND_NAMES],
        "numbered": [[n, k, inputs._numbered(n, k)] for n, k in NUMBERED],
        "sequences": sequences,
        "no_number_left": {"result": full, "files": changes({}, snapshot(top))},
        "exts": list(inputs.EXTS), "min_points": inputs.MIN_POINTS,
    }


# ---------------------------------------------------------------- the filters (exports.clean_filters)
GOOD = {"type": "PK", "freq": 1000, "gain": -2, "q": 1}
FILTER_CASES = [
    [GOOD], [dict(GOOD, type="LSQ", freq=105.0, gain=4.5, q=0.7)], [dict(GOOD, type="HSQ", enabled=False)], [],
    [{"freq": 100, "gain": 1, "q": 1}], [dict(GOOD, type=None)], [dict(GOOD, type="")], [dict(GOOD, type=0)],
    [dict(GOOD, type=False)], [dict(GOOD, type="pk")], [dict(GOOD, type=5)], [dict(GOOD, type=["PK"])],
    [dict(GOOD, type={"a": 1})], [dict(GOOD, type="LS")], [dict(GOOD, type="PK ")], [dict(GOOD, type=True)],
    [dict(GOOD, type=2.5)], [dict(GOOD, type="\u00e9t\u00e9")],
    *[[dict(GOOD, enabled=v)] for v in (False, 0, None, "no", True, 1, [], "false")],
    *[[dict(GOOD, freq=v)] for v in ("100", " 1e3 ", "1_000", "\u0663\u0660\u0660", "nan", "inf", "-inf", "1e400",
                                     True, False, None, [], {}, "x", "", 5, 25000, 20, 20000, 19.999, 20000.5, 1e25,
                                     10 ** 20, 10 ** 25, BIG, -0.0, NAN, INF, "1,5", 2e4, 20.0, "\u2003250\u2003")],
    *[[dict(GOOD, gain=v)] for v in (-36, 35, -36.5, 35.000001, 40, "-40", 1e-05, 1e-10, 0.1 + 0.2, 1e21, 9.99e20,
                                     1234567890123456.8, -1e-9, 5e-324, 123456789012.5, -0.0, 0, 0.0, 36,
                                     12345678901234567890, -12345678901234567890, 1e300, 100.0, 1e16, 123.456,
                                     -1e-05, 1.5e-07, 999999999999999.9, 0.000123)],
    *[[dict(GOOD, q=v)] for v in (0, 0.02, 0.03, 30, 27, 27.000001, -1, 0.029999999999999999, "0.5", 1e-15)],
    [GOOD, "x"], [GOOD, None], [GOOD, [1]], [GOOD, dict(GOOD, q=0)], [dict(GOOD, freq=5, gain=50)], [{}],
    [{"type": "PK"}], [{"freq": 100}], None, "x", {}, 5, True,
    [dict(GOOD, extra="kept?", q=2.5)], [dict(GOOD, freq=100.5, gain=-3.25, q=1.4142)],
]


def random_filters(n, seed):
    rnd = random.Random(seed)
    values = [100, 1000.0, "250", -3, 2.5, 0, None, True, "x", 1e9, -40, 0.5, 30, NAN, [], "PK", 20, 20000, 0.03, 27]
    out = []
    for _ in range(n):
        f = {}
        for k in ("type", "freq", "gain", "q", "enabled"):
            if rnd.random() < 0.8:
                f[k] = rnd.choice(["PK", "LSQ", "HSQ", None, "", 3] if k == "type" else
                                  [True, False, None, 0] if k == "enabled" else values)
        out.append([f] if rnd.random() < 0.8 else [GOOD, f])
    return out


def record_filters(exports):
    cases = FILTER_CASES + random_filters(200, 3)
    return [[text(c), outcome(exports.clean_filters, same(c))] for c in cases]


# ---------------------------------------------------------------- History (eq.history)
FL = [{"type": "PK", "freq": 100, "gain": 2, "q": 1}]
ENTRY = {"key": "a-1", "device": "IEM", "target": "T", "mode": "best_fit", "filters": FL, "rms": 0.3, "preamp": -2.1,
         "n_filters": 1, "saved": True}
FULL = {"key": "s1-1-3-0a1b2c3d", "base": "s1-1-3", "saved": False, "device": "Truthear GATe",
        "target": "Diffuse field 5128", "target_file": "Diffuse field 5128 -1dB per octave (AutoEq).csv",
        "meas_files": SAMPLE, "adjust": {"tilt": -0.5, "bass_gain": 3, "bass_q": 0.707},
        "mode": "best_fit", "label": "8 filters, Q \u2264 3, gain \u2264 +6 dB (edited)",
        "result": {"id": 3, "n_filters": 8, "rms": 0.42, "layout": "any", "engine": None, "keep": False, "yours": 0,
                   "q_max": 3, "gain_max": 6.0, "label": "x" * 250, "nested": {"a": 1}, "list": [1, 2]},
        "filters": [{"type": "LSQ", "freq": 105, "gain": 4.0, "q": 0.7, "enabled": True},
                    {"type": "PK", "freq": 1000.5, "gain": -2.25, "q": 1.41, "enabled": False}],
        "rms": 0.4213, "preamp": -4.04, "n_filters": 2, "rig_convert": True, "band": [20, 10000],
        "site": {"smooth_level": 5, "sample_rate": 48000}}
SIX = {"best_fit": {"low_shelf_freq": [100, 300], "fight_penalty": [0.0]},
       "export": {"convolution_rate": 96000, "preamp_rounding": "site", "extra_headroom": 6.0, "q_decimals": 1},
       "auto": {"enabled": True, "manual": ["best_fit.fight_penalty", "best_fit.q_max"]}}
LONG_KEYS = {("k" * 45) + str(i): i for i in range(3)}
MANY = {f"v{i}": (i if i % 4 else [i]) for i in range(80)}
CLEAN_CASES = [
    ENTRY, FULL, {"key": "six", "filters": FL, "preamp": -4.04, "settings": SIX, "export": SIX["export"]},
    {}, {"key": ""}, {"key": "  "}, {"key": "\u3000"}, {"key": 5}, {"key": ["a"]}, {"key": None}, [], "x", None, 5,
    {"key": "k"}, {"key": "k", "filters": None}, {"key": "k", "filters": "x"}, {"key": "k", "filters": [{"q": 0}]},
    {"key": "k", "filters": [5]}, {"key": "k", "filters": []}, {"key": "k" * 400, "filters": FL},
    {"key": " padded ", "filters": FL},
    *[{"key": "k", "filters": FL, f: v} for f in ("device", "label", "mode")
      for v in (None, 0, 0.0, False, 5, 1.5, True, [1], {"a": 1}, "x" * 400, "\u00e9t\u00e9 \U0001f3a7", [], "", 1e16,
                NAN, -0.0, ["a", 1.0, None], {"a": [1, {"b": "c"}]}, 10 ** 30)],
    *[{"key": "k", "filters": FL, "meas_files": v} for v in (None, "a", [1, None, "x" * 400, 1.5, True, [2], {"a": 1}],
                                                            [f"f{i}" for i in range(250)], [], {"a": 1})],
    *[{"key": "k", "filters": FL, part: v} for part in ("adjust", "result", "site")
      for v in (None, [], "x", {"a": None, "b": True, "c": 3, "d": 1.5, "e": "x" * 300, "f": [1], "g": {"h": 1},
                                "i": NAN, "j": BIG}, LONG_KEYS, MANY, {})],
    *[{"key": "k", "filters": FL, "rms": v} for v in (3, 0.25, True, "1", None, NAN, INF, BIG, -0.0, 10 ** 20)],
    *[{"key": "k", "filters": FL, "preamp": v} for v in (-3, -3.5, False, "x", None, NAN, -INF, BIG)],
    *[{"key": "k", "filters": FL, "n_filters": v} for v in (3, 3.7, -2.5, "4", True, NAN, INF, 1e300, BIG, -0.5, None,
                                                            2 ** 63, 1e19, -1e19, 2 ** 64 + 0.0)],
    *[{"key": "k", "filters": FL, "band": v} for v in ([20, 12000], [20], [20, "x"], ["20", 30], [True, 5],
                                                       [BIG, 5], None, [20.5, 30], [NAN, INF], [1, 2, 3], {})],
    *[{"key": "k", "filters": FL, "rig_convert": v} for v in (False, 0, None, "no", True, [])],
    *[{"key": "k", "filters": FL, "saved": v} for v in (False, 0, None, "no", True, 1, [], [0], "", NAN, 0.0, BIG)],
    {"key": "k", "filters": FL, "when": 5, "extra": "dropped"},
]
FINGERPRINTS = [
    FL, list(reversed([dict(FL[0], freq=f) for f in (100, 200, 300)])), [dict(FL[0], freq=f) for f in (100, 200, 300)],
    [dict(FL[0], enabled=False)], [dict(FL[0], enabled=0)], [{"freq": 100, "gain": 2, "q": 1}],
    [dict(FL[0], type=None)], [dict(FL[0], freq="100")], [dict(FL[0], freq=100.0)], [dict(FL[0], type="\u00e9")],
    [], FULL["filters"], [dict(FL[0], gain=1e-7, q=1e22)], [dict(FL[0], freq=True)], [dict(FL[0], gain=-0.0)],
    [dict(FL[0], freq=10 ** 20)], [dict(FL[0], type=5)],
]


def history_sequences():
    e = ENTRY
    add = lambda entry, at: {"op": "add", "entry": text(entry), "at": at}
    rem = lambda keys, at: {"op": "remove", "keys": keys, "at": at}
    back = lambda entries, at: {"op": "restore", "back": text(entries), "at": at}
    remembered = {"op": "restore", "back": "remembered"}
    return [
        ("the tests' chain", [
            add(e, 1), add({**e, "saved": False, "rms": 0.25}, 2), add({**e, "key": ""}, 3),
            add({**e, "key": "b", "filters": [{"q": 0}]}, 4), {"op": "max", "n": 3},
            *[add({**e, "key": f"u{i}", "saved": False}, 5 + i) for i in range(5)], {"op": "entries", "at": 10},
            {"op": "max", "n": 1000}, rem(["u3"], 11), rem(None, 12),
            *[add({**e, "key": k}, 13 + i) for i, k in enumerate(("r1", "r2", "r3"))],
            {"op": "remember", "key": "r2"}, rem(["r2"], 16), {**remembered, "at": 17}, {**remembered, "at": 18},
            rem(None, 19), {"op": "max", "n": 3},
            *[add({**e, "key": k}, 20 + i) for i, k in enumerate(("m1", "m2", "m3"))],
            {"op": "remember", "key": "m3"}, rem(["m3"], 23), add({**e, "key": "m4"}, 24), {**remembered, "at": 25},
            {"op": "max", "n": 1000}, rem(None, 26)]),
        ("entries of every form", [
            add(FULL, 100.5), add({**FULL, "key": "older", "saved": True}, 101.25),
            add({**FULL, "filters": [dict(FL[0], gain=3)], "key": "s1-1-3-ffffffff"}, 102),
            add({**FULL, "saved": True}, 103), add({**ENTRY, "key": "unsaved one", "saved": False}, 104),
            {"op": "max", "n": 2}, add({**ENTRY, "key": "past the limit", "saved": False}, 105),
            add({**ENTRY, "key": "saved too", "saved": True}, 105.5), {"op": "max", "n": 1000},
            rem(["nothing"], 106), back(None, 107), back("x", 107.5),
            back([5, {"key": "no time"}, {"key": 5, "when": 3}, {**ENTRY, "key": "early", "when": 1.5}, None,
                  {**ENTRY, "key": "older", "when": 2}, {**ENTRY, "key": "bad", "when": 3, "filters": "x"}], 108),
            back([{**ENTRY, "key": "late", "when": 1e12}, {**ENTRY, "key": "zero", "when": 0},
                  {**ENTRY, "key": "neg", "when": -5}, {**ENTRY, "key": "int when", "when": 7},
                  {**ENTRY, "key": "true when", "when": True}, {**ENTRY, "key": "-0", "when": -0.0},
                  {**ENTRY, "key": "dup", "when": 8}, {**ENTRY, "key": "dup", "when": 9}], 109),
            {"op": "entries", "at": 110}, rem(["dup", "late", "zero"], 111)]),
        ("files of another form", [
            {"op": "write", "text": text([{"key": ["a"]}, {"key": "nofilters", "when": 1}, {"key": "bad", "filters": "x"},
                                           {"key": "inf", "filters": FL, "n_filters": INF, "when": INF},
                                           {"key": "ok", "filters": FL, "when": 5, "n_filters": 1}, 5, None])},
            {"op": "entries", "at": 200}, add({**ENTRY, "key": "new"}, 201),
            {"op": "write", "text": text([{**ENTRY, "key": "a", "when": "5"}, {**ENTRY, "key": "b", "when": True},
                                           {**ENTRY, "key": "c", "when": NAN}, {**ENTRY, "key": "d", "when": -INF},
                                           {**ENTRY, "key": " ", "when": 1}, {**ENTRY, "key": "e", "when": 2 ** 70},
                                           {**ENTRY, "key": "dup", "when": 3}, {**ENTRY, "key": "dup", "when": 4},
                                           {**ENTRY, "key": "f", "when": 1.5, "rms": BIG}])},
            {"op": "entries", "at": 210}, add({**ENTRY, "key": "dup", "saved": False}, 211),
            {"op": "write", "text": DEEP}, {"op": "entries", "at": 220},
            {"op": "write", "text": '{"key": "a"}'}, {"op": "entries", "at": 221},
            {"op": "write", "text": text([{**ENTRY, "when": 9}])[:-5]}, add({**ENTRY, "key": "after"}, 222),
            {"op": "write", "text": "\ufeff[]"}, {"op": "entries", "at": 223},
            {"op": "write", "text": "[]garbage"}, rem(None, 224), {"op": "write", "text": "[1, 2"}, rem(["x"], 225),
            {"op": "write", "text": '[{"key": "big", "filters": [], "when": 1' + "0" * 400 + "}]"},
            {"op": "entries", "at": 226}, {"op": "write", "text": "[NaN, Infinity]"}, {"op": "entries", "at": 227}]),
    ]


def run_history_step(history, step, memory):
    op = step["op"]
    if op == "max":
        history.MAX = step["n"]
        return {"ok": {"text": "null"}}
    if op == "write":
        with open(history.PATH, "w", encoding="utf-8") as fh:
            fh.write(step["text"])
        return {"ok": {"text": "null"}}
    if op == "remember":
        memory[:] = [x for x in history.entries() if x["key"] == step["key"]]
        return {"ok": kept(text(memory))}
    with fixed_clock(FIXED_TIME + step["at"]):
        if op == "add":
            return outcome(history.add, json.loads(step["entry"]))
        if op == "remove":
            return outcome(history.remove, step["keys"])
        if op == "restore":
            return outcome(history.restore, list(memory) if step["back"] == "remembered" else json.loads(step["back"]))
        return outcome(history.entries)


def record_history(history, textfile, work, EqHistory):
    with fixed_clock(FIXED_TIME):
        clean = [[text(c), outcome(history._clean, same(c))] for c in CLEAN_CASES]
    sequences = []
    for name, steps in history_sequences():
        folder = os.path.join(work, "history", name)
        os.makedirs(folder)
        history.PATH = os.path.join(folder, "history.json")
        memory, done = [], []
        textfile.take_set_aside()
        for step in steps:
            got = run_history_step(history, step, memory)
            done.append({**step, "result": got, "file": file_blob(history.PATH),
                         "files": sorted(os.listdir(folder)), "said": textfile.take_set_aside()})
        history.MAX = 1000
        sequences.append({"name": name, "steps": done})
    prints = [[text(f), outcome(EqHistory.filters_fingerprint, same(f))] for f in FINGERPRINTS]
    return {"max": history.MAX, "clean": clean, "sequences": sequences, "fingerprints": prints}


# ---------------------------------------------------------------- your EQs to compare (eq.listening)
ONE = [{"type": "PK", "freq": 1000, "gain": -2, "q": 1}]
EQ_CASES = [
    ({"key": "a", "name": "  My   EQ ", "filters": ONE, "shown": False, "color": 3}, 0),
    ({"name": "x" * 200, "filters": ONE + [{"type": "LSQ", "freq": 100, "gain": 3, "q": 0.7}]}, 1),
    ("not an EQ", 2), (None, 0), ([ONE], 0), ({"name": "No filters", "filters": "x"}, 3), ({"filters": []}, 0),
    ({"name": "  ", "filters": []}, 4), ({"name": "z" * 70, "filters": []}, 0), ({"filters": ONE}, 11),
    ({"name": "no filters key"}, 0),
    *[({"name": "c", "filters": ONE, "color": v}, 5) for v in (0, 63, 64, -1, 3.0, True, "2", None, BIG, 10)],
    *[({"name": "s", "filters": ONE, "shown": v}, 0) for v in (False, 0, None, "no", True)],
    *[({"name": "k", "filters": ONE, "key": v}, 7) for v in ("", None, 0, 5, "k" * 50, ["a"], True, 1.5)],
    *[({"name": v, "filters": ONE}, 0) for v in (5, True, 0, [1], "a\tb\n c", "\u00e9 " * 50, "\U0001f3a7" * 90,
                                                 1e16, {"a": 1})],
    *[({"name": "n", "filters": ONE, "note": v}, 0) for v in (None, 0, "x" * 300, [1], 2.5)],
    *[({"name": "g", "filters": ONE, "engine": v}, 0) for v in ("graphic", "peq", ["graphic"], None, "Graphic")],
    *[({"name": "t", "filters": ONE, "added": v}, 0) for v in (5, 1.5, True, "1", None, NAN, -INF, BIG)],
    ({"name": "q", "filters": [dict(ONE[0], q=0)]}, 0), ({"name": "f", "filters": [5]}, 0),
]


def listening_sequences():
    put = lambda device, eqs, at: {"op": "put", "device": device, "eqs": text(eqs), "at": at}
    get = lambda device, at: {"op": "get", "device": device, "at": at}
    fl = ONE
    return [
        ("the tests' chain", [
            put("IEM A", [{"key": "a", "name": "  My   EQ ", "filters": fl, "shown": False, "color": 3},
                          {"name": "x" * 200, "filters": fl + [{"type": "LSQ", "freq": 100, "gain": 3, "q": 0.7}]}], 1),
            get("IEM A", 2), get("IEM B", 3), put("IEM A", [{"filters": fl}] * 13, 4),
            put("IEM A", [{"name": "E", "filters": []}], 5), get("  ", 6), put("IEM A", [], 7),
            {"op": "write", "text": text({"Clean IEM": {"used": 1000.0, "eqs": [
                {"key": "a", "name": "Fine", "filters": fl, "color": 2}, {"key": "a", "name": "Same key", "filters": fl,
                                                                        "color": "red"},
                "not an EQ", {"name": "No filters", "filters": "x"}]}})},
            get("Clean IEM", 1000.0 + 86400), get("Clean IEM", 1000.0 + 86400 + 50),
            get("Clean IEM", 1000.0 + 86400 * 2 + 0.5), get("Clean IEM", 1000.0 + 86400 * 3 + 0.5 + 1e-6),
            put("Clean IEM", [], 400000), put("IEM G", [{"name": "g", "filters": fl, "engine": "graphic"},
                                                        {"name": "p", "filters": fl, "engine": "peq"},
                                                        {"name": "x", "filters": fl, "engine": ["graphic"]}], 400001),
            get("IEM G", 400002), put("IEM G", [], 400003),
            put("IEM N", [{"filters": []}], 400004), put("IEM N", [{"name": "  ", "filters": []}], 400005),
            put("IEM N", [{"name": "A", "filters": fl}, {"filters": []}], 400006), get("IEM N", 400007)]),
        ("names and limits", [
            put("  IEM \t A  ", [{"name": "a", "filters": fl}], 10), get("IEM A", 11), get("IEM\u3000A", 12),
            put("", [{"name": "a", "filters": fl}], 13), put("x" * 400, [{"name": "a", "filters": fl}], 14),
            get("x" * 300, 15), put("IEM A", "x", 16), put("IEM A", None, 17), put("IEM A", {"a": 1}, 18),
            put("IEM A", [{"name": "a", "filters": fl}] * 12, 19), put("IEM A", [5], 20),
            put("IEM A", [{"name": "ok", "filters": fl}, {"name": "bad", "filters": [{"q": 0}]}], 21),
            put("IEM A", [{"name": "a", "filters": fl, "key": "x"}, {"name": "b", "filters": fl, "key": "x"}], 22),
            get("IEM A", 22 + 86401), {"op": "max", "n": 3},
            *[put(f"L{i}", [{"name": "a", "filters": fl}], 30 + i) for i in range(5)],
            get("L2", 40), put("L9", [{"name": "a", "filters": fl}], 41), {"op": "max", "n": 300},
            put("\u00e9t\u00e9 \U0001f3a7", [{"name": "\u00e9", "filters": fl, "added": 5}], 50),
            get("\u00e9t\u00e9 \U0001f3a7", 50 + 86401)]),
        ("files of another form", [
            {"op": "write", "text": '{"IEM A": '}, put("IEM C", [{"name": "c", "filters": fl}], 60),
            {"op": "write", "text": "[]"}, get("IEM C", 61),
            {"op": "write", "text": text({"A": [1], "B": {"eqs": "x"}, "C": {"used": "x", "eqs": [{"filters": fl}]},
                                          "D": {"used": NAN, "eqs": [{"filters": fl}]},
                                          "E": {"used": True, "eqs": [{"filters": fl, "added": BIG}]},
                                          "F": {"eqs": [{"filters": fl, "added": 7, "color": 9}]}, "G": 5,
                                          "H": {"used": -INF, "eqs": [{"name": "h", "filters": fl}]},
                                          "I": {"used": 2 ** 80, "eqs": [{"name": "i", "filters": fl}]},
                                          "J": {"used": None, "eqs": [{"name": "j", "filters": fl}]}})},
            *[get(d, 100000 + i) for i, d in enumerate("ABCDEFGHIJ")],
            {"op": "max", "n": 3}, put("K", [{"name": "k", "filters": fl}], 200000), {"op": "max", "n": 300},
            {"op": "write", "text": DEEP}, get("A", 200001), {"op": "write", "text": "\ufeff{}"},
            put("K", [{"name": "k", "filters": fl}], 200002)]),
    ]


def run_listening_step(listening, step):
    op = step["op"]
    if op == "max":
        listening.MAX_LISTS = step["n"]
        return {"ok": {"text": "null"}}
    if op == "write":
        with open(listening.PATH, "w", encoding="utf-8") as fh:
            fh.write(step["text"])
        return {"ok": {"text": "null"}}
    with fixed_clock(FIXED_TIME + step["at"]):
        if op == "put":
            return outcome(listening.put, step["device"], json.loads(step["eqs"]))
        return outcome(listening.get, step["device"])


def record_listening(listening, textfile, work):
    with fixed_clock(FIXED_TIME):
        clean = [[text(e), i, outcome(listening._clean, same(e), i)] for e, i in EQ_CASES]
    sequences = []
    for name, steps in listening_sequences():
        folder = os.path.join(work, "listen", name)
        os.makedirs(folder)
        listening.PATH = os.path.join(folder, "listen.json")
        done = []
        textfile.take_set_aside()
        for step in steps:
            got = run_listening_step(listening, step)
            done.append({**step, "result": got, "file": file_blob(listening.PATH),
                         "files": sorted(os.listdir(folder)), "said": textfile.take_set_aside()})
        listening.MAX_LISTS = 300
        sequences.append({"name": name, "steps": done})
    return {"max_eqs": listening.MAX_EQS, "max_lists": listening.MAX_LISTS, "clean": clean, "sequences": sequences}


# ---------------------------------------------------------------- where the app's files came from (sources.json)
IT = {"site_url": "https://a/", "site": "A", "sub": "", "name": "N", "kind": "measurement"}


def sources_steps():
    rec = lambda names, it: {"op": "record", "names": names, "it": text(it)}
    forget = lambda names: {"op": "forget", "names": names}
    return [
        rec(["N.txt"], IT), rec(["M.txt", "N.txt"], dict(IT, site="B", rig="711", of=["x", "y"])),
        forget(["X.txt"]), forget(["N.txt", "Y.txt"]), forget([]),
        rec(["\u00e9t\u00e9 \U0001f3a7.txt"], {"site": "\u00e9", "rig": 5, "name": None, "of": {"a": 1}, "x": 1}),
        rec([], IT), rec(["avg.txt"], {"site": "average", "rig": "5128", "of": ["a.txt", "b.txt"]}),
        rec(["adj.csv"], {"site": "your adjusted Harman", "rig": "711"}), rec(["N.txt", "N.txt"], {"site": "C"}),
        {"op": "write", "text": "[1, 2]"}, rec(["K.txt"], IT), {"op": "write", "text": "{\"cut"},
        forget(["K.txt"]), rec(["K.txt"], IT), {"op": "write", "text": "\ufeff{\"Z.txt\": {\"site\": \"Z\"}}"},
        rec(["A.txt"], {"site_url": "https://z/", "sub": "s", "name": "n", "rig": None, "of": None, "site": ""}),
        {"op": "write", "text": DEEP}, forget(["A.txt"]), rec(["A.txt"], IT),
        {"op": "write", "text": "{\"A.txt\": 5, \"B.txt\": NaN}"}, forget(["B.txt"]), rec(["C.txt"], {"site": NAN}),
    ]


def record_sources(rigs, work):
    folder = os.path.join(work, "sources")
    os.makedirs(folder)
    rigs.SOURCES_PATH = os.path.join(folder, "sources.json")
    done = []
    for step in sources_steps():
        if step["op"] == "write":
            with open(rigs.SOURCES_PATH, "w", encoding="utf-8") as fh:
                fh.write(step["text"])
            got = {"ok": {"text": "null"}}
        elif step["op"] == "record":
            got = outcome(rigs.record_source, step["names"], json.loads(step["it"]))
        else:
            got = outcome(rigs.forget_source, step["names"])
        done.append({**step, "result": got, "file": file_blob(rigs.SOURCES_PATH), "read": kept(text(rigs.sources()))})
    return {"steps": done}


# ---------------------------------------------------------------- AutoEQ Local brought over (eq.bring_over)
SOURCE_TREE = {
    r"data\settings.json": '{"mode": "best_fit"}', r"data\history.json": "[]", r"data\listen.json": "{}",
    r"data\app.log": "log", r"data\cache\databases.json": '{"local": 1}', r"data\cache\timing.json": "{}",
    r"data\cache\squigsites.json": '{"items": []}', r"data\cache\library.json": "{}",
    r"data\cache\rig-build\x.json": "{}", r"data\cache\other.json": "{}", r"inputs\target\T.csv": "20 0",
    r"inputs\target\sub\U.txt": "20 1", r"inputs\target\Kept.txt": "theirs", r"inputs\measurement\M L.txt": "20 0",
    r"inputs\measurement\deep\er\M R.txt": "20 2", r"output\My EQ - filters.txt": "x",
    r"downloads\site\M L.txt": "20 0", r"inputs\sources.json": text({"T.csv": {"site": "A"}, "Kept.txt": {"site": "B"}}),
    r"inputs\other.txt": "not copied", "loose.txt": "not copied",
}
STUDIO_TREE = {r"data\eq\cache\databases.json": '{"studio": 1}', r"Targets\Kept.txt": "mine",
               r"data\eq\sources.json": text({"Kept.txt": {"site": "mine"}})}
MERGES = [({"x.txt": {"site": "A"}, "y.txt": {"site": "B"}}, {"y.txt": {"site": "mine"}}),
          ({"x.txt": {"site": "A"}}, {"x.txt": {"site": "mine"}}), ([1], {"a": 1}), ({"a": 1}, [1]),
          ({"a": {"site": "\u00e9"}}, None), ({"a": 1}, "{cut"), ({}, {"b": 2}), ({"z": 1, "a": 2}, {"m": 3}),
          ("{cut", {"m": 3}), (None, {"m": 3})]


def make_tree(top, tree):
    for rel, body in tree.items():
        path = os.path.join(top, rel)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as fh:
            fh.write(body)


def record_bring_over(bring_over, work):
    from eq import paths
    base = os.path.join(work, "bring over")
    source, studio = os.path.join(base, "AutoEQ Local"), os.path.join(base, "AutoEQ Studio")
    make_tree(source, SOURCE_TREE)
    make_tree(studio, STUDIO_TREE)
    data = os.path.join(studio, "data", "eq")
    paths.SETTINGS_PATH, paths.CACHE = os.path.join(data, "settings.json"), os.path.join(data, "cache")
    paths.DATA, paths.SOURCES_PATH = data, os.path.join(data, "sources.json")
    bring_over.FOLDERS = [(r"inputs\target", os.path.join(studio, "Targets")),
                          (r"inputs\measurement", os.path.join(studio, "Measurements")),
                          ("output", os.path.join(studio, "Saved EQs")), ("downloads", os.path.join(studio, "downloads"))]
    rel = lambda done: [os.path.relpath(p, studio) for p in done]
    before = snapshot(studio)
    first = rel(bring_over.bring_over(source))
    after = snapshot(studio)
    again = rel(bring_over.bring_over(source))
    merges = []
    for i, (theirs, ours) in enumerate(MERGES):
        folder = os.path.join(work, "merge", str(i))
        os.makedirs(folder)
        a, b = os.path.join(folder, "theirs.json"), os.path.join(folder, "ours.json")
        as_text = lambda v: None if v is None else v if isinstance(v, str) else text(v)
        for path, value in ((a, as_text(theirs)), (b, as_text(ours))):
            if value is not None:
                with open(path, "w", encoding="utf-8") as fh:
                    fh.write(value)
        done = []
        bring_over._merge_sources(a, b, done)
        merges.append({"theirs": as_text(theirs), "ours": as_text(ours), "done": [os.path.basename(p) for p in done],
                       "file": file_blob(b)})
    return {"source": SOURCE_TREE, "studio": STUDIO_TREE, "first": first, "changes": changes(before, after),
            "again": again, "merges": merges, "cache_files": bring_over.CACHE_FILES}


# ---------------------------------------------------------------- Python's own rules of the name patterns
def ranges(pattern):
    """[[first, last]] of the code points that the pattern matches alone."""
    out, start = [], None
    for c in range(0x110000):
        if pattern.fullmatch(chr(c)):
            if start is None:
                start = c
        elif start is not None:
            out.append([start, c - 1])
            start = None
    if start is not None:
        out.append([start, 0x10FFFF])
    return out


def record_python():
    return {"space": ranges(re.compile(r"\s")), "word": ranges(re.compile(r"\w")),
            "letters": {x: [c for c in range(128, 0x110000) if re.fullmatch(x, chr(c), re.I)]
                        for x in string.ascii_lowercase}}


# ---------------------------------------------------------------- texts with characters that don't print
# (str() of a list or an object escapes them as repr() does: a filter type's words, History's measurement files and
# words, an EQ's name, key and note, when a hand edit made them lists or objects)
ODD = ["\x85", "\xa0", "\xad", "\u200b", "\u2028", "\u3000", "\ufeff", "\ue000", "\u0378", "\U000e0001", "\U0010ffff",
       "it's", 'say "x"', "it's \"x\"", "\\", "\x7f\t"]


def odd_sequences():
    add = lambda entry, at: {"op": "add", "entry": text(entry), "at": at}
    put = lambda device, eqs, at: {"op": "put", "device": device, "eqs": text(eqs), "at": at}
    entry = {**ENTRY, "key": "odd", "meas_files": [[t] for t in ODD] + [{t: t} for t in ODD[:6]] + ODD,
             "device": ODD[:4], "label": {t: 1 for t in ODD[4:9]}, "target": ODD[9:]}
    eqs = [{"name": [t], "key": [t], "note": {t: t}, "filters": ONE} for t in ODD[:12]]
    history_steps = [add(entry, 1), add({**entry, "key": "odd 2", "mode": [ODD]}, 2), {"op": "entries", "at": 3}]
    listening_steps = [put("IEM \u3000odd\u00a0", eqs, 1), put("IEM", eqs[:3] + [{"name": ODD, "filters": ONE}], 2),
                       {"op": "get", "device": "IEM", "at": 2 + 86401}]
    return [("odd characters", history_steps)], [("odd characters", listening_steps)]


def record_odd_characters(exports, history, listening, textfile, work):
    """The filters' words for a type that is a list or an object of such texts, and History's and the EQs to
    compare's sequences with such texts, history.json and listen.json after each step (as record_history and
    record_listening keep theirs)."""
    filters = [[dict(GOOD, type=[t])] for t in ODD] + [[dict(GOOD, type={t: t})] for t in ODD[:4]] + [
        [dict(GOOD, type=ODD)]]
    history_seqs, listening_seqs = odd_sequences()
    out = {"filters": [[text(c), outcome(exports.clean_filters, same(c))] for c in filters]}
    for part, seqs, run, attr in (("history", history_seqs, run_history_step, history),
                                  ("listening", listening_seqs, run_listening_step, listening)):
        done_seqs = []
        for name, steps in seqs:
            folder = os.path.join(work, "odd " + part, name)
            os.makedirs(folder)
            attr.PATH = os.path.join(folder, part.replace("listening", "listen") + ".json")
            done = []
            textfile.take_set_aside()
            for step in steps:
                got = run(attr, step, []) if part == "history" else run(attr, step)
                done.append({**step, "result": got, "file": file_blob(attr.PATH), "files": sorted(os.listdir(folder)),
                             "said": textfile.take_set_aside()})
            done_seqs.append({"name": name, "steps": done})
        out[part] = done_seqs
    return out


# ---------------------------------------------------------------- read-only files (Delete, Move)
def record_read_only(inputs, work):
    """Delete of a read-only file (inputs.remove_file): Windows refuses it, _in_use_retry tries for a second, then the
    error's words; Move of a read-only file: allowed, its mark kept. After each step the files that changed and the
    read-only ones; the words with the folder pair's folder as {top}."""
    top = os.path.join(work, "read only")
    os.makedirs(top)
    inputs.TARGET_DIR, inputs.MEAS_DIR = os.path.join(top, "Targets"), os.path.join(top, "Measurements")
    shown = repr(top)[1:-1]  # (the folder as it shows inside a repr of one of its files)
    steps = [{"op": "add", "kind": "measurement", "files": [["RO L.txt", CURVE]]},
             {"op": "mark", "kind": "measurement", "name": "RO L.txt"},
             {"op": "remove", "kind": "measurement", "name": "RO L.txt"},
             {"op": "move", "kind": "measurement", "name": "RO L.txt"}]
    done, before = [], snapshot(top)
    for step in steps:
        if step["op"] == "mark":
            os.chmod(os.path.join(inputs.folder(step["kind"]), step["name"]), stat.S_IREAD)
            got = {"ok": {"text": "null"}}
        else:
            got = run_inputs_step(inputs, step, top)
        if "words" in got:
            got["words"] = got["words"].replace(shown, "{top}")
        after = snapshot(top)
        marked = sorted(p for p, raw in after.items() if raw is not None and not os.access(os.path.join(top, p), os.W_OK))
        done.append({**step, "result": got, "changes": changes(before, after), "read_only": marked})
        before = after
    for d, _, names in os.walk(top):  # (the marks taken off: the copy goes to the Recycle Bin whole)
        for n in names:
            os.chmod(os.path.join(d, n), stat.S_IWRITE | stat.S_IREAD)
    return {"steps": done}


def main():
    if sys.argv[1:]:
        raise SystemExit(__doc__)
    with app_copy() as app:
        from eq import bring_over, exports, history, inputs, listening, rigs
        import textfile
        from ui.eq_page_history import EqHistory
        from_copy(app, bring_over, exports, history, inputs, listening, rigs, textfile,
                  sys.modules["ui.eq_page_history"])
        work = os.path.join(app.base, "work")
        write_fixture(OUT, {
            "when": FIXED_TIME,
            "inputs": record_inputs(inputs, work),
            "filters": record_filters(exports),
            "history": record_history(history, textfile, work, EqHistory),
            "listening": record_listening(listening, textfile, work),
            "sources": record_sources(rigs, work),
            "bring_over": record_bring_over(bring_over, work),
            "python": record_python(),
            "odd_characters": record_odd_characters(exports, history, listening, textfile, work),
            "read_only": record_read_only(inputs, work),
        })


if __name__ == "__main__":
    main()
