"""Records what the app does today with its folders, file names, one-step writes, JSON, words and log, as the
fixtures the Rust base crate is checked against (rust/base/tests/fixtures/base.json). Run it again after a change to
paths.py, textfile.py, start.py's names or log, or the words helpers:

    ".venv\\Scripts\\python.exe" rust\\tools\\record_base_fixtures.py

It works on a temporary copy of the app as the tag python-final has it (fixtures_common.py: never your files,
settings, Equalizer APO or registry) and calls the app's own functions:
- paths, start, eq.paths and eq.bring_over: every folder, the one-copy channel and mutex, for copies run from their
  folder, installed and test builds, under each stand-in variable. Each case runs in a Python of its own, as the app
  works its folders out when it starts, with stand-ins for what Windows says (Documents, Equalizer APO's registry
  keys), so nothing of this PC's is read or recorded;
- textfile: safe_name, write_atomic, write_json, encoding_of, read_json, read_json_kept, set_aside and inside;
- json.dumps and json.loads as the app calls them (floats halfway between two shortest texts among them), and
  Python's own text rules the app relies on (white space, digits, format characters, case folding, str.lower's
  final sigma, and os.path.normcase, which asks Windows for its lower case);
- search_combo.natural_key, the switcher's device order, the joining of sentences and names;
- start's log (the time stamp of each line, the change to app.log.old);
- the tests' stand-in Equalizer APO files (tests\\helpers\\apo.py), for the Rust test kit's;
- the characters repr() escapes (str.isprintable), and what Windows lets Python do with a read-only file
  (os.remove, os.replace and textfile's savers onto one refused, with their words; the file itself renamed, also
  to its own name in other capitals, onto itself and onto its own hard link, and copied).
The copy goes to the Recycle Bin at the end.
"""
import functools
import io
import json
import math
import os
import random
import re
import shutil
import stat
import struct
import subprocess
import sys
import unicodedata
import zlib
from decimal import Decimal

from fixtures_common import ROOT, app_copy, from_copy, write_fixture

OUT = os.path.join(ROOT, "rust", "base", "tests", "fixtures", "base.json")

# what the stand-ins for Windows answer: places that can't be on any PC (no drive Q: is asked for)
DOCS = r"Q:\Stand-in Documents"
APO_INSTALL = r"Q:\Stand-in APO"
APO_CONFIG = r"Q:\Stand-in APO\config here"
PROGRAM_FILES = ("paths.py", "start.py", "textfile.py", os.path.join("eq", "__init__.py"),
                 os.path.join("eq", "paths.py"), os.path.join("eq", "bring_over.py"))


def main():
    with app_copy() as app:
        write_fixture(OUT, record(app), ensure_ascii=True)


def record(app):
    import textfile
    import paths
    from_copy(app, textfile, paths)
    base = app.base
    work = os.path.join(base, "work")
    os.makedirs(work)
    return {
        "places": record_places(base, os.path.join(app.top, "app")),
        # (the capitals os.path.normcase leaves as they are, where str.lower changes them: İ, ẞ, Georgian, Cherokee;
        # and a final sigma, which normcase never writes)
        "crc_names": [[t, f"{zlib.crc32(os.path.normcase(t).encode()):08x}"] for t in
                      ("test build", r"C:\Users\A\Data", "c:/users/a/data", r"D:\Ünïcode\Tëst Ordner", r"\\server\share\x",
                       "C:\\\u0130stanbul", "C:\\Users\\STRA\u1e9eE\\data", "C:\\\u1c90\u1c91", "C:/\u039f\u0394\u039f\u03a3/x",
                       "D:\\\u13a0\\\u01c5")],
        "safe_name": record_safe_names(textfile),
        "writes": record_writes(textfile, os.path.join(work, "writes")),
        "encoding_of": record_encodings(textfile, os.path.join(work, "encodings")),
        "aside": record_aside(textfile, os.path.join(work, "aside")),
        "inside": record_inside(textfile),
        "dumps": record_dumps(),
        "floats": record_floats(),
        "float_ties": record_float_ties(),
        "loads": record_loads(),
        "unicode": record_unicode(),
        "words": record_words(),
        "log": record_log(paths, os.path.join(work, "log")),
        "apo_stand_in": record_apo_stand_in(app),
        "printable": record_printable(),
        "read_only": record_read_only(textfile, os.path.join(work, "read-only")),
    }


def record_apo_stand_in(app):
    """The tests' stand-in Equalizer APO files (tests\\helpers\\apo.py), byte for byte, for the Rust test kit's."""
    sys.path.append(os.path.join(app.source, "tests"))  # (last: nothing of the app's is found there first)
    from helpers import apo
    return {"EarPods.txt": apo.EARPODS.hex(), "Samson.txt": apo.SAMSON.hex(), "config.txt": apo.CONFIG.hex()}


# ---------------------------------------------------------------- places: one Python per case
CHILD = r'''
import ctypes, json, os, sys
app, docs_mode, apo_mode, with_eq = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4] == "1"
DOCS, APO_INSTALL, APO_CONFIG = sys.argv[5], sys.argv[6], sys.argv[7]


class Shell32:  # (Windows' Documents: the stand-in's answer, or none)
    def SHGetKnownFolderPath(self, guid, flags, token, out):
        if docs_mode == "answer":
            out._obj.value = DOCS
            return 0
        return 0x80070002


class Ole32:
    def CoTaskMemFree(self, ptr):
        pass


ctypes.windll.shell32 = Shell32()
ctypes.windll.ole32 = Ole32()
sys.path.insert(0, app)
import paths, start

VALUES = {"both": {"InstallPath": APO_INSTALL, "ConfigPath": APO_CONFIG}, "install": {"InstallPath": APO_INSTALL},
          "none": None}[apo_mode]


class Key:
    def __enter__(self):
        return self

    def __exit__(self, *a):
        return False


class Winreg:  # (Equalizer APO's keys: the stand-in's values, or no key)
    HKEY_LOCAL_MACHINE = "HKLM"

    def OpenKey(self, root, sub):
        if VALUES is None or root != "HKLM" or sub != r"SOFTWARE\EqualizerAPO":
            raise OSError(2, "no such key (stand-in)")
        return Key()

    def QueryValueEx(self, key, name):
        if name in VALUES:
            return VALUES[name], 1
        raise OSError(2, "no such value (stand-in)")


paths.winreg = Winreg()
out = {n: getattr(paths, n) for n in ("NAME", "INSTALLED", "TEST_BUILD", "PROGRAM", "DATA", "LOCAL", "SETTINGS",
                                      "LOG", "DEFAULT_FILES", "ROOT", "TARGETS", "MEASUREMENTS", "SAVED_EQS",
                                      "SOURCES", "CACHE", "DOWNLOADS", "SEED", "AUTOEQ_OUTPUT", "EQ_SWITCHER_SETTINGS")}
out["old_app"] = {n: paths.old_app(n) for n in ("EQ Switcher", "AutoEQ Local")}
out["apo_folders"] = list(paths.apo_folders())
out["chosen_folder"] = paths.chosen_folder()
out["SERVER"], out["MUTEX"], out["_TEST"] = start.SERVER, start.MUTEX, start._TEST
out["mutex_held"] = bool(not start._TEST or paths.TEST_BUILD)
if with_eq:
    import eq.paths as e, eq.bring_over as b
    out["eq"] = {n: getattr(e, n) for n in ("DATA", "SETTINGS_PATH", "CACHE", "TARGET_DIR", "MEAS_DIR", "OUTPUT_DIR",
                                            "SOURCES_PATH", "DOWNLOAD_DIR", "ROOT", "STUDIO_DATA")}
    out["bring"] = {"default_source": b.default_source(), "needed": b.needed()}
print(json.dumps(out))
'''

VAR_DEFAULTS = {"USERNAME": "tester", "USERPROFILE": "{case}\\home", "APPDATA": "{case}\\home\\AppData\\Roaming",
                "LOCALAPPDATA": "{case}\\home\\AppData\\Local"}
SESSION_LIKE = {"AUTOEQSTUDIO_ROOT": "{case}\\studio", "AUTOEQSTUDIO_DATA": "{case}\\studio\\data",
                "AUTOEQSTUDIO_DOCUMENTS": "{case}\\home\\Documents", "AUTOEQSTUDIO_DOWNLOADS": "{case}\\home\\Downloads",
                "AUTOEQSTUDIO_APO_CONFIG": "{case}\\apo\\config",
                "AUTOEQSTUDIO_OLD_SETTINGS": "{case}\\old\\settings.json"}
KINDS = {"portable": (), "installed": ("installed.txt",), "test build": ("installed.txt", "test-build.txt"),
         "test build only": ("test-build.txt",)}


def place_cases():
    """(kind, name, env changes, docs, apo, beside, settings) of every case: env changes give a variable a value
    (with {case} for the case's folder) or take it away (None)."""
    common = [
        ("plain", {}, "answer", "none", (), None),
        ("your files' folder set", {"AUTOEQSTUDIO_ROOT": "{case}\\mine"}, "answer", "none", (), None),
        ("data folder set", {"AUTOEQSTUDIO_DATA": "{case}\\d"}, "answer", "none", (), None),
        ("both set", {"AUTOEQSTUDIO_ROOT": "{case}\\mine", "AUTOEQSTUDIO_DATA": "{case}\\d"}, "answer", "none", (), None),
        ("Documents set", {"AUTOEQSTUDIO_DOCUMENTS": "{case}\\docs"}, "answer", "none", (), None),
        ("APO config set", {"AUTOEQSTUDIO_APO_CONFIG": "{case}\\apo\\config"}, "answer", "none", (), None),
        ("APO config and install set", {"AUTOEQSTUDIO_APO_CONFIG": "{case}\\apo\\config",
                                        "AUTOEQSTUDIO_APO_INSTALL": "{case}\\apo-install"}, "answer", "none", (), None),
        ("EQ Switcher's settings set", {"AUTOEQSTUDIO_OLD_SETTINGS": "{case}\\old\\settings.json"}, "answer", "none",
         (), None),
        ("Windows gives no Documents", {}, "fail", "none", (), None),
        ("no AppData variables", {"APPDATA": None, "LOCALAPPDATA": None}, "answer", "none", (), None),
        ("older apps beside", {}, "answer", "none", ("EQ Switcher", "AutoEQ Local"), None),
        ("APO in the registry", {}, "answer", "both", (), None),
        ("APO's install path only", {}, "answer", "install", (), None),
        ("as the tests' session", SESSION_LIKE, "answer", "both", ("EQ Switcher", "AutoEQ Local"), None),
    ]
    out = [(kind, name, env, docs, apo, beside, settings)
           for kind in KINDS for name, env, docs, apo, beside, settings in common]
    chosen = {"profiles": {}, "files_folder": "{case}\\chosen"}
    for kind, settings_at in (("portable", "{program}\\data\\settings.json"),
                              ("installed", "{case}\\home\\AppData\\Roaming\\AutoEQ Studio\\settings.json")):
        for name, mode, payload in (("a folder chosen", "json", chosen),
                                    ("a blank folder", "json", {"files_folder": "   "}),
                                    ("a folder that is no text", "json", {"files_folder": 5}),
                                    ("settings that are a list", "raw", "[1, 2]"),
                                    ("damaged settings", "raw", "{ not json"),
                                    ("settings with a byte-order mark", "bom", chosen),
                                    ("settings saved as UTF-16", "utf16", chosen)):
            out.append((kind, name, {}, "answer", "none", (), (settings_at, mode, payload)))
    for name, env in (("a folder with a backslash at its end", {"AUTOEQSTUDIO_ROOT": "{case}\\mine\\"}),
                      ("a folder with forward slashes", {"AUTOEQSTUDIO_DATA": "{case}/d/inner"}),
                      ("APO's folder with a backslash at its end", {"AUTOEQSTUDIO_APO_CONFIG": "{case}\\apo\\config\\"}),
                      ("no USERPROFILE, HOMEDRIVE and HOMEPATH", {"USERPROFILE": None, "HOMEDRIVE": "{drive}",
                                                                   "HOMEPATH": "{nodrive}\\home2", "APPDATA": None}),
                      ("no USERPROFILE nor HOMEPATH", {"USERPROFILE": None, "APPDATA": None}),
                      ("no USERNAME", {"USERNAME": None, "AUTOEQSTUDIO_DATA": "{case}\\d"}),
                      ("an empty USERNAME", {"USERNAME": "", "AUTOEQSTUDIO_DATA": "{case}\\d"}),
                      ("empty variables", {"AUTOEQSTUDIO_ROOT": "", "AUTOEQSTUDIO_DATA": "", "APPDATA": ""}),
                      ("Downloads set", {"AUTOEQSTUDIO_DOWNLOADS": "{case}\\dl"})):
        for kind in ("portable", "installed"):
            out.append((kind, name, env, "answer", "none", (), None))
    return out


def filled(t, marks):
    """A template (text, or a dict of them) with its {marks} filled in."""
    if isinstance(t, dict):
        return {k: filled(v, marks) for k, v in t.items()}
    if not isinstance(t, str):
        return t
    for mark, real in marks:
        t = t.replace(mark, real)
    return t


def templated(v, reals, never, case):
    """What a case gave, with its real places made {marks} again; stops when a real place would still be recorded."""
    if isinstance(v, str):
        for real, mark in reals:
            v = v.replace(real, mark)
        if any(n in v for n in never) or (os.path.isabs(v) and not v.startswith(("{", "Q:"))):
            raise SystemExit(f"{case}: a real place would be recorded: {v}")
        return v
    if isinstance(v, list):
        return [templated(x, reals, never, case) for x in v]
    if isinstance(v, dict):
        return {k: templated(x, reals, never, case) for k, x in v.items()}
    return v


def record_places(base, app_src):
    folder = os.path.join(base, "places")
    os.makedirs(folder)
    env_base = {k: os.environ[k] for k in ("SYSTEMROOT", "PATH", "PATHEXT", "COMSPEC") if k in os.environ}
    env_base.update(PYTHONDONTWRITEBYTECODE="1", PYTHONIOENCODING="utf-8")
    out = []
    for n, (kind, name, changes, docs, apo, beside, settings) in enumerate(place_cases()):
        case = os.path.join(folder, f"c{n:02d}")
        program = os.path.join(case, "AutoEQ Studio")
        for rel in PROGRAM_FILES:
            os.makedirs(os.path.dirname(os.path.join(program, "app", rel)), exist_ok=True)
            shutil.copy(os.path.join(app_src, rel), os.path.join(program, "app", rel))
        for marker in KINDS[kind]:
            with open(os.path.join(program, "app", marker), "w") as fh:
                fh.write("marker")
        drive, nodrive = os.path.splitdrive(case)
        marks = (("{program}", program), ("{case}", case), ("{drive}", drive), ("{nodrive}", nodrive))

        def fill(t, marks=marks):
            return filled(t, marks)
        for b in beside:
            os.makedirs(os.path.join(case, b, "data"))
            with open(os.path.join(case, b, "data", "settings.json"), "w") as fh:
                fh.write("{}")
        if settings:
            at, mode, payload = fill(settings[0]), settings[1], fill(settings[2])
            os.makedirs(os.path.dirname(at), exist_ok=True)
            text = payload if mode == "raw" else json.dumps(payload)
            data = {"raw": text.encode(), "json": text.encode(), "bom": b"\xef\xbb\xbf" + text.encode(),
                    "utf16": text.encode("utf-16")}[mode]
            with open(at, "wb") as fh:
                fh.write(data)
        env_t = dict(VAR_DEFAULTS, **changes)
        env = dict(env_base)
        env.update({k: fill(v) for k, v in env_t.items() if v is not None})
        env["TEMP"] = env["TMP"] = os.path.join(case, "tmp")
        os.makedirs(env["TEMP"])
        # (eq.paths makes its cache folder: only where that is inside the case's own folder)
        with_eq = not any(str(v).startswith(("{drive}", "{nodrive}")) for v in env_t.values() if v)
        p = subprocess.run([sys.executable, "-I", "-c", CHILD, os.path.join(program, "app"), docs, apo,
                            "1" if with_eq else "0", DOCS, APO_INSTALL, APO_CONFIG], env=env, capture_output=True,
                           text=True, encoding="utf-8", creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
        if p.returncode != 0:
            raise SystemExit(f"case {n} ({kind}, {name}) failed:\n{p.stderr}")
        got = json.loads(p.stdout)
        test_key = got.pop("_TEST")
        server = "AutoEQStudio-" + env.get("USERNAME", "user")
        if test_key:
            server += f"-test{zlib.crc32(os.path.normcase(test_key).encode()):08x}"
        if got["SERVER"] != server:
            raise SystemExit(f"case {n}: the channel {got['SERVER']} isn't start.py's rule ({server})")
        got["SERVER"] = "AutoEQStudio-" + env.get("USERNAME", "user") + ("-test{crc}" if test_key else "")

        reals = ((program, "{program}"), (case, "{case}"), (nodrive, "{nodrive}"), (DOCS, "{documents}"),
                 (APO_INSTALL, "{apo}"))

        def template(v, reals=reals, n=n, nodrive=nodrive):
            return templated(v, reals, (base, nodrive), f"case {n}")
        out.append({"kind": kind, "name": name, "env": {k: v for k, v in env_t.items()}, "docs": docs, "apo": apo,
                    "beside": list(beside),
                    "settings": None if not settings else {"mode": settings[1], "payload": settings[2]},
                    "test_key": template(test_key) or None, "out": template(got)})
    return out


# ---------------------------------------------------------------- file names
def record_safe_names(textfile):
    pad = "abcdefghij klmnopqrst "
    names = ["CON", "a:b*c?.txt", "....", "CON .txt", "conin$", "aux  .json", "COM1", "com\u00b9", "LPT9.txt",
             "lpt\u00b3.cfg", "NUL.tar.gz", "con\u0131n$", "con\u0131n$.txt", "Cons", "graph\u202egnp.exe",
             "\u200bzero width", "tab\there", "new\nline", "quote \" and <angle> | pipe", "back\\slash/slash",
             "trailing dots...", "trailing spaces   ", "  leading spaces", "\u3000ideographic space\u3000",
             "\x1cfile separator\x1f", "\x85next line", "", " ", ".", "..", "-", "(", "((((", "----.txt",
             "Truthear GATe (Wide Bore Tips) (L800 IEM) L1.txt", "HD 600 Mk.II", "v2.1", "a.b.c.txt",
             "Speakers (Realtek(R) High Definition Audio)", "emoji \U0001f3a7\U0001f600 name", "e\u0301\u0301",
             "\U0001f600" * 100 + ".txt", "x" * 79 + "\U0001f600", "\u00df" * 100, "\ufeffbom",
             (pad * 20)[:100], (pad * 20)[:10] + "." + (pad * 20)[11:100], "CON." + (pad * 10)[:90],
             "Sennheiser HD 600 Harman in-ear v2.1 - best fit 10 filters and more words for the length",
             "Truthear GATe (Wide Bore Tips) (L800 IEM) L1 " + "x" * 120 + ".txt",
             "W" * 77 + "A (2)", "W" * 77 + "B (2)", "HD 600 Mk.II " + "y" * 100, "CON" + " " * 200 + "x",
             "y" * 100 + " HD 600 Mk.II", "a" * 100 + "." + ("ab cd " * 7)[:39], "a" * 100 + ".abcdefgh",
             "(" * 200 + ".txt", "-" * 200 + ".txt", "(" * 200, "-" * 200, "name ending in comma," + "z" * 100,
             "a" * 150, "a" * 151, "a" * 149 + ".txt", "x." + "y" * 200, "." + "y" * 200, "COM1 " + "x" * 200]
    params = [("file", 150, True), ("EQ", 80, True), ("EQ", 78, True), ("EQ", 80, False), ("", 10, True),
              ("x", 5, False), ("((", 3, True), ("CON", 1, True), ("file", 2, False)]
    out = [[n, fb, m, k, textfile.safe_name(n, fb, m, k)] for n in names for fb, m, k in params]
    rnd = random.Random(1)
    pool = list("abcXYZ019 ._-()[],;:*?\"<>|/\\\t") + ["\x00", "\x1f", "\x7f", "\u00e9", "\u00df", "\u0131", "\u017f",
                                                       "\u200b", "\u202e", "\u2028", "\u3000", "\ufeff", "\U0001f600",
                                                       "\u0301", "\x85", "\u00b9"]
    for _ in range(400):
        n = "".join(rnd.choice(pool) for _ in range(rnd.randint(0, 200)))
        if rnd.random() < 0.3:
            n = rnd.choice(["CON", "con ", "NUL.", "lpt1", "Com9.x"]) + n
        fb, m, k = rnd.choice(["file", "EQ", "", "((", "CON", " "]), rnd.choice([1, 2, 3, 5, 8, 10, 20, 80, 150]), rnd.random() < 0.7
        out.append([n, fb, m, k, textfile.safe_name(n, fb, m, k)])
    return out


# ---------------------------------------------------------------- one-step writes
def hexed(raw):
    return raw.hex()


def record_writes(textfile, folder):
    os.makedirs(folder)
    out = []

    def one(name, **kw):
        path = os.path.join(folder, f"w{len(out):03d}.txt")
        before = kw.pop("before", None)
        if before is not None:
            with open(path, "wb") as fh:
                fh.write(before)
        text = kw.pop("text")
        try:
            textfile.write_atomic(path, text, **kw)
            error = None
        except Exception as e:  # (the write's own refusal is what's recorded)
            error = type(e).__name__
        left = [n for n in os.listdir(folder) if n.endswith(".tmp")]
        if left:
            raise SystemExit(f"write {name} left {left}")
        raw = open(path, "rb").read() if os.path.exists(path) else None
        enc = {"text_hex": hexed(text) if isinstance(text, bytes) else None,
               "text": None if isinstance(text, bytes) else text}
        out.append(dict(enc, name=name, encoding=kw.get("encoding", "utf-8"), newline=kw.get("newline"),
                        errors=kw.get("errors", "strict"), before=None if before is None else hexed(before),
                        error=error, bytes=None if raw is None else hexed(raw)))
    lines = "a\nb\r\nc\rd\n"
    for nl in (None, "", "\n", "\r\n", "\r"):
        one(f"line ends, newline={nl!r}", text=lines, newline=nl)
    odd = "\u00e9\u20ac\U0001f600 \u00ff\n"
    for enc, err in (("utf-8", "strict"), ("utf-8-sig", "strict"), ("utf-16", "strict"), ("cp1252", "strict"),
                     ("cp1252", "replace"), ("latin-1", "xmlcharrefreplace"), ("ascii", "replace"),
                     ("latin-1", "strict"), ("ascii", "xmlcharrefreplace")):
        one(f"{enc}, errors={err}", text=odd, encoding=enc, errors=err)
    one("cp1252 that it can write", text="caf\u00e9 \u20ac \u2019quote\u2019\n", encoding="cp1252")
    one("bytes", text=b"\x00\xff\r\n\n")
    one("empty", text="")
    one("over a file there", text="new\n", before=b"old")
    one("a refused encoding keeps the file there", text="\U0001f600", encoding="cp1252", before=b"old")
    for indent in (None, 1, 2):
        path = os.path.join(folder, f"j{indent}.json")
        textfile.write_json(path, {"b": [1, 2.5, "\u00e9"], "a": None, "n": float("nan"), "e": {}, "l": []}, indent=indent)
        out.append({"name": f"write_json, indent={indent}", "json_indent": indent, "bytes": hexed(open(path, "rb").read())})
    return out


def record_encodings(textfile, folder):
    os.makedirs(folder)
    samples = {"utf-16 little end": b"\xff\xfea\x00", "utf-16 big end": b"\xfe\xff\x00a", "utf-8 mark": b"\xef\xbb\xbfa",
               "plain": b"plain text", "not utf-8": b"caf\xe9", "empty": b"", "utf-8 accents": "caf\u00e9".encode()}
    out = []
    for name, raw in samples.items():
        p = os.path.join(folder, name + ".txt")
        with open(p, "wb") as fh:
            fh.write(raw)
        out.append({"name": name, "bytes": hexed(raw), "encoding": textfile.encoding_of(p),
                    "with_default": textfile.encoding_of(p, "cp1252")})
    out.append({"name": "missing", "bytes": None, "encoding": textfile.encoding_of(os.path.join(folder, "none.txt")),
                "with_default": textfile.encoding_of(os.path.join(folder, "none.txt"), "cp1252")})
    return out


def safe_value(v):
    """A value read from JSON, for the fixture (which has no NaN): non-finite numbers as their words, in a tagged form."""
    if isinstance(v, float) and not math.isfinite(v):
        return {"$float": "NaN" if v != v else ("Infinity" if v > 0 else "-Infinity")}
    if isinstance(v, list):
        return [safe_value(x) for x in v]
    if isinstance(v, dict):
        return {k: safe_value(x) for k, x in v.items()}
    return v


def record_aside(textfile, folder):
    os.makedirs(folder)
    p = os.path.join(folder, "twice.json")
    steps = []

    def step(name, raw, kind, reader="kept"):
        spec = None
        if isinstance(raw, list):  # (a long input kept short in the fixture: its pieces and how often each)
            spec, raw = raw, b"".join(piece.encode() * count for piece, count in raw)
        if raw is None:
            if os.path.exists(p):
                os.remove(p)
        else:
            with open(p, "wb") as fh:
                fh.write(raw)
        said = io.StringIO()
        real = sys.stdout
        sys.stdout = said
        try:
            got = textfile.read_json_kept(p, kind) if reader == "kept" else textfile.read_json(p, "default")
        finally:
            sys.stdout = real
        steps.append({"name": name, "bytes": None if raw is None or spec else hexed(raw), "made": spec,
                      "kind": kind.__name__, "reader": reader, "value": safe_value(got),
                      "files": sorted(os.listdir(folder)),
                      "log": said.getvalue().replace(folder, "{dir}")})
    textfile.take_set_aside()
    step("damaged", b"{ first", list)
    step("damaged again", b"{ second", list)
    taken = textfile.take_set_aside_files()
    words = [textfile.set_aside_words(a, b) for a, b in taken]
    step("a list", b"[1, 2]", list)
    step("the wrong kind", b'{"a": 1}', list)
    step("missing", None, dict)
    step("UTF-16", '{"a": "\u00e9"}'.encode("utf-16"), dict)
    step("a byte-order mark", b'\xef\xbb\xbf{"a": 2}', dict)
    step("nested too deep", [["[", 100000], ["]", 100000]], list)
    step("NaN words", b"[NaN, Infinity, -Infinity, 1]", list)
    step("Windows-1252", b'{"a": "caf\xe9"}', dict)
    step("the cache reader, damaged", b"{ cache", dict, reader="cache")
    step("the cache reader, missing", None, dict, reader="cache")
    step("the cache reader, a list", b"[3]", dict, reader="cache")
    after = textfile.take_set_aside()
    return {"steps": steps, "words": words, "taken_after": after.replace(folder, "{dir}")}


def record_inside(textfile):
    """textfile.inside of paths that are only compared as text (none is looked at on the disk): any case and slash,
    ".." taken out, and the capitals os.path.normcase keeps apart where str.lower makes them alike; a folder written
    with a separator at its end and "." parts (abspath runs normpath before it asks Windows), a pair of relative
    paths, and \\\\?\\ paths, whose trailing dots and spaces Windows' full path takes away all the same."""
    pairs = [("C:\\Users\\A\\Data\\x", "c:/users/a/data"), ("C:\\inputs2\\x", "C:\\inputs"), ("C:\\inputs", "C:\\inputs"),
             ("C:\\inputs\\", "C:\\inputs"), ("C:\\inputs\\x", "C:\\inputs\\"), ("C:\\a\\..\\b\\x", "C:\\b"),
             ("D:\\x\\y", "C:\\x"), ("\\\\server\\share\\x\\y", "\\\\SERVER\\Share\\x"),
             ("C:\\x\\\u00df\\y", "C:\\x\\\u1e9e"), ("C:\\x\\\u0130\\y", "C:\\x\\i\u0307"),
             ("C:\\\u1c90\u1c91\\f", "C:\\\u10d0\u10d1"), ("C:\\\u039f\u0394\u039f\u03a3\\x", "C:\\\u03bf\u03b4\u03bf\u03c3"),
             ("C:\\\u03bf\u03b4\u03bf\u03c2\\x", "C:\\\u039f\u0394\u039f\u03a3"), ("C:\\\u13a0\\x", "C:\\\uab70"),
             ("C:\\\u00c4RGER\\x", "C:\\\u00e4rger"), ("C:\\\U00010400\\x", "C:\\\U00010428"),
             ("C:\\inputs", "C:\\inputs\\"), ("C:\\inputs", "c:/INPUTS//"), ("C:\\inputs2", "C:\\inputs\\"),
             ("\\\\server\\share\\x", "\\\\server\\share\\x\\"), ("C:\\a\\.\\b\\..\\inputs", "C:\\a\\inputs\\."),
             ("C:\\a\\..\\..\\..\\x", "C:\\"), ("C:\\x \\y", "C:\\x"), ("inputs", "inputs\\"),
             ("\\\\?\\C:\\x.\\y", "\\\\?\\C:\\x\\"), ("\\\\?\\C:\\x \\", "\\\\?\\C:\\x")]
    return [[p, f, textfile.inside(p, f)] for p, f in pairs]


# ---------------------------------------------------------------- JSON
def record_dumps():
    nan, inf = float("nan"), float("inf")
    strings = ["", "plain", "quote \" and backslash \\", "slash /", "\b\f\n\r\t", "".join(chr(i) for i in range(32)),
               "\x7f\x80\x9f\xa0", "\u00e9 \u00df \u00fc", "\u20ac \u2018 \u2019 \u201c \u201d \u2026", "\u2028\u2029",
               "\ufeff", "\U0001f600 \U0001f3a7", "\u65e5\u672c\u8a9e", "e\u0301", "\U00010000\U0010ffff", "a\x00b"]
    numbers = [0, 1, -1, 2 ** 31, 2 ** 53, 2 ** 53 + 1, 2 ** 63 - 1, -2 ** 63, 2 ** 64, 10 ** 30, -10 ** 30, 0.0, -0.0,
               0.1, 1.0, -1.5, 1e16, 1e15, 1e-5, 1e-4, 123456789.123, 1e300, 5e-324, 1.7976931348623157e308, nan, inf,
               -inf, 2.675, 1 / 3, 100.0, 1e22, 1e23, True, False, None]
    values = strings + numbers + [
        [], {}, [[]], [{}], {"a": []}, {"a": {}}, [[1, [2, [3, []]]], {"x": {"y": {}}}],
        {"z": 1, "a": 2, "\u00e9": 3, "A": 4, "\U0001f600": 5, "\u00e4": 6, "Z": 7, "10": 8, "9": 9, "": 10},
        strings, numbers, {s: i for i, s in enumerate(strings)},
        {"key": "ab12cd34", "filters": [{"type": "PK", "freq": 1000.0, "gain": -3.5, "q": 1.41, "enabled": True}],
         "rms": nan, "when": 1766140800.123456, "band": None, "site": {}},
        ["https://example.invalid/", "measurement", "Name \u00e9", {"file": "x.txt", "files": ["a", "b"], "b": 1}],
        sorted(json.dumps(["PK", 100.0, -2.0, 0.7, True]) for _ in range(2)),
    ]
    out = []
    for v in values:
        styles = []
        for indent in (None, 1, 2):
            for ascii_ in (True, False):
                for sort in (False, True):
                    styles.append([indent, ascii_, sort, json.dumps(v, indent=indent, ensure_ascii=ascii_, sort_keys=sort)])
        out.append({"value": json.dumps(v), "styles": styles})
    return out


def record_floats():
    rnd = random.Random(7)
    picks = [0.0, -0.0, 5e-324, -5e-324, 2.2250738585072014e-308, 1.7976931348623157e308, 0.1, 0.2, 0.3, 1 / 3, 2 / 3,
             1e16, 9999999999999998.0, 1e15, 1.0000000000000002e16, 1e17, 0.0001, 0.00009999999999999999, 1e-5,
             0.00011, 123456789012345678.0, 2.675, 1.5, 100.0, 1e22, 1e23, 4.35, 0.07, 9007199254740993.0, 1e300,
             1e-300, 12345.678, 3.14159, 2.718281828459045, 1e21, 1e-7, 60.0, -26.7, 0.70]
    for _ in range(3000):
        x = struct.unpack("<d", rnd.getrandbits(64).to_bytes(8, "little"))[0]
        if math.isfinite(x):
            picks.append(x)
    for _ in range(1000):
        picks.append(round(rnd.uniform(-100, 100), rnd.choice([1, 2, 3, 6, 9])))
    return [[struct.pack("<d", x).hex(), json.dumps(x)] for x in picks]


def midway(x):
    """Whether x lies exactly halfway between two decimals with as many digits as repr(x) has: repr then takes the
    one ending in an even digit (9165660643460.0625 is written ...062, not ...063)."""
    mantissa = repr(abs(x)).split("e")[0].replace(".", "").strip("0")
    exact = format(Decimal(abs(x)), "f").replace(".", "").strip("0")
    return len(exact) == len(mantissa) + 1 and exact.endswith("5")


def record_float_ties():
    """Floats halfway between two shortest texts, at the sizes the app's numbers have (time stamps, sums, the large
    and small): about 1 in 30,000 of time.time()'s values is one."""
    rnd = random.Random(11)
    picks = [9165660643460.0625, -1400319113049829.25, 81952503575440.625]
    while len(picks) < 40:
        x = 1.7e9 + rnd.getrandbits(52) / 2 ** 22
        if midway(x):
            picks.append(x)
    while len(picks) < 400:
        whole = rnd.randrange(*rnd.choice([(10 ** 11, 9 * 10 ** 11), (10 ** 13, 9 * 10 ** 13), (10 ** 15, 9 * 10 ** 15),
                                           (2 ** 52, 2 ** 53)]))
        x = (whole + rnd.choice([0.25, 0.75, 0.0625, 0.3125, 0.5])) * rnd.choice([1, -1, 2.0 ** -40, 2.0 ** 600])
        if math.isfinite(x) and midway(x):
            picks.append(x)
    return [[struct.pack("<d", x).hex(), json.dumps(x)] for x in picks]


def record_loads():
    texts = ["NaN", "-Infinity", "Infinity", "nan", "inf", " 1 ", "1.", "01", "-", "-0", "-0.0", "1e5", "1E+05",
             "1e400", "-1e400", "1e-400", "[1,]", '{"a":1,}', '{"a":1,"a":2,"b":3}', '"\\u00e9"', '"\\ud83d\\ude00"',
             '"\t"', '"\\/"', '"\\x"', "[1 2]", "true false", "", "   ", "\ufeff{}", "[]", "{}", " [ 1 , { } ] ",
             '{"a": [1, 2.5, "x", null, true, false]}', "1e", "1.5e", "1.5e+", ".5", "+1", "0x10", "[01]", "1_000",
             '"\\u00E9\\u00e9"', '"a\\u0000b"', "[\n]", '{"a" 1}', '{1: 2}', "[NaN, -Infinity]", "Infinityx", "nul",
             "123456789012345678901234567890", "-9223372036854775809", "9223372036854775807", "\"\x7f\"",
             # (long ones as their pieces; how deep Python reads depends on the stack it has left, between about 990
             # and 16,913 lists here: only depths far from that are recorded)
             [["1", 4300]], [["1", 4301]], [["[", 100], ["]", 100]], [["[", 100000], ["]", 100000]],
             [['{"a":', 100], ["1", 1], ["}", 100]]]
    out = []
    for t in texts:
        spec = None
        if isinstance(t, list):
            spec, t = t, "".join(piece * count for piece, count in t)
        case = {"text": None, "made": spec} if spec else {"text": t}
        try:
            v = json.loads(t)
            case.update(ok=True, value=safe_value(v) if not (isinstance(v, int) and abs(v) > 2 ** 64)
                        else {"$int": str(v)})
        except (ValueError, RecursionError) as e:
            case.update(ok=False, error=type(e).__name__)
        out.append(case)
    return out


# ---------------------------------------------------------------- Python's text rules
def ranges(pred):
    out, start = [], None
    for cp in range(0x110001):
        hit = cp <= 0x10FFFF and not 0xD800 <= cp <= 0xDFFF and pred(chr(cp))
        if hit and start is None:
            start = cp
        elif not hit and start is not None:
            out.append([start, cp - 1])
            start = None
    return out


def record_unicode():
    digits = ranges(lambda c: unicodedata.category(c) == "Nd")
    for lo, hi in digits:
        for cp in range(lo, hi + 1):
            if unicodedata.decimal(chr(cp)) != (cp - lo) % 10:
                raise SystemExit(f"U+{cp:04X}'s digit isn't its place in its range")
    chars = [chr(cp) for cp in range(0x110000) if not 0xD800 <= cp <= 0xDFFF]
    # (str.lower's one rule that looks at the letters around: a capital sigma ending a word is ς)
    sigmas = ["\u03a3", "\u0391\u03a3", "\u0391\u03a3 \u0392", "\u03a3\u0391", "\u0391\u03a3\u0391", "\u0391\u03a3.",
              "\u0391\u03a3'\u0392", "\u0391'\u03a3", "\u0391\u03a3'", "\u03a3'\u0391", "\u0391\u03a3\u0301",
              "\u0391\u03a3\u0301\u0392", "1\u03a3", "\u0391\u03a31", "\u039f\u0394\u03a5\u03a3\u03a3\u0395\u03a5\u03a3",
              "\u0391\u03a3 \u03a3\u0391", "\u0391\u00ad\u03a3", "\u0391\u03a3\u00ad", "\u01c5\u03a3", "\u02b0\u03a3",
              "A\u03a3", "\u03a3\u03a3", "\u0391\u03a3\u03a3", "\u03a3 \u03a3", "a\u03a3b", "\u0391\u03a3\n",
              "\u0391\u03a3\u2019", "\u0130\u03a3", "\u0391\u03a3\u0130"]
    paths = ["C:/Users/STRA\u1e9eE/Data", "C:\\\u0130stanbul", "\u039f\u0394\u039f\u03a3", "\u13a0\u13a1 \u01c5",
             "D:\\\u1c90\u1c91/\u10d0", "\U00010400\U00010401"]
    return {"version": unicodedata.unidata_version, "space": ranges(str.isspace), "digit": digits,
            "format": ranges(lambda c: unicodedata.category(c) == "Cf"),
            "casefold": {f"{ord(c):X}": c.casefold() for c in chars if c.casefold() != c},
            "upper": {f"{ord(c):X}": c.upper() for c in chars if c.upper() != c},
            "lower": {f"{ord(c):X}": c.lower() for c in chars if c.lower() != c},
            "lower_strings": [[s, s.lower()] for s in sigmas],
            # (os.path.normcase: "/" as "\" and Windows' own lower case, LCMapStringEx's, one character at a time)
            "normcase": {f"{ord(c):X}": os.path.normcase(c) for c in chars
                         if c != "/" and os.path.normcase(c) != c},
            "normcase_strings": [[s, os.path.normcase(s)] for s in paths + sigmas]}


# ---------------------------------------------------------------- words
def record_words():
    from switcher import check, core
    from ui import eq_page_parts, eq_page_result, trace_core
    from ui.search_combo import natural_key
    lists = [["IEM 10", "iem 2", "IEM 1", "Alpha  b"], ["0.8", "0.707", "0.42", "0.5"],
             ["a10b2", "a10b10", "a9b", "A 1", "a  1", "a1", "", " ", "\u00df", "SS", "ss", "\ufb01", "fi", "x1.5",
              "x1.10", "x1.", "x.5", "\u216b", "\u0663", "3", "\u0662\u0660", "\u00b2", "file (2)", "file (10)", "file",
              "File", "Zebra", "apple", "\u00c4pfel", "zebra 1.0.2", "zebra 1.0.10", "a\u3000b", "a\x1cb", "a b",
              "\u03a3", "\u03c3", "\u03c2", "1e5", "007", "7", "0.50", "0.5", "\U0001d7d8", "\U0001d7ce",
              "1" * 400, "9" * 400, "\u0130", "i\u0307"]]
    rnd = random.Random(3)
    pool = list("aAbB zZ019.,-") + ["\u00e9", "\u00df", "\u0663", "\u3000", "\u00b2", "\ufb01"]
    for _ in range(20):
        lists.append(["".join(rnd.choice(pool) for _ in range(rnd.randint(0, 12))) for _ in range(30)])

    class Fake:  # (the device order of the switcher's lists: no device connected, each named by its label)
        def device(self, key):
            return None

        def record(self, key):
            return {"label": key}
    natural = [{"names": names, "natural": sorted(names, key=natural_key),
                "devices": sorted(names, key=lambda n: core.Switcher.device_sort_key(Fake(), n))} for names in lists]
    parts = [[], [""], ["One"], ["One", "Two"], ["One.", "Two"], ["One!", "Two?", "Three"], ["", "One", "", "Two", ""],
             ["Opening image\u2026", "Next"], ["Ends with a colon:", "next"], ["a", "b.", "c"], ["x\u2026", "y"],
             ["A sentence. ", "Two"]]
    sentences = [{"parts": p, "make_an_eq": eq_page_result.sentences(p), "tracer": trace_core.sentences(p),
                  "check": check.join(p)} for p in parts]
    names = [[], ["A"], ["A", "B"], ["A", "B", "C"], ["A", "B", "C", "D", "E"], ["Headset (EarPods)", "Speakers"]]
    lists_words = [{"names": n, "and_list": eq_page_parts.and_list(n),
                    "first": [eq_page_parts.first_names(n, s) for s in (1, 2, 3)]} for n in names]
    return {"natural": natural, "sentences": sentences, "names": lists_words}


# ---------------------------------------------------------------- the log
def record_log(paths, folder):
    import start
    os.makedirs(folder)
    stamp = "2026-12-19 10:20:30  "
    real_strftime = start.time.strftime
    start.time.strftime = lambda fmt: stamp if fmt == "%Y-%m-%d %H:%M:%S  " else real_strftime(fmt)
    try:
        sink = io.StringIO()
        log = start._Stamped(sink)
        writes = ["first line\n", "two\nlines\n", "no end", " continued\n", "\n", "", "a\rb\n", "x\x0cy\n",
                  "z\u2028w\n", "\r\n", "last"]
        for w in writes:
            log.write(w)
        stamped = {"stamp": stamp, "writes": writes, "text": sink.getvalue()}
        files = []
        for name, size in (("over the limit", 1_000_001), ("at the limit", 1_000_000), ("none", None)):
            sub = os.path.join(folder, name)
            os.makedirs(sub)
            real = (paths.DATA, paths.LOG, sys.stdout, sys.stderr)
            paths.DATA, paths.LOG = sub, os.path.join(sub, "app.log")
            if size is not None:
                with open(paths.LOG, "wb") as fh:
                    fh.write(b"x" * size)
            try:
                start.open_log()
                print("hello")
                print("two\nlines")
                sys.stdout.flush()
                sys.stdout.f.close()
            finally:
                paths.DATA, paths.LOG, sys.stdout, sys.stderr = real
            raw = open(os.path.join(sub, "app.log"), "rb").read()
            old = os.path.join(sub, "app.log.old")
            files.append({"name": name, "size_before": size, "log": hexed(raw[-200:]), "log_size": len(raw),
                          "old_size": os.path.getsize(old) if os.path.exists(old) else None})
    finally:
        start.time.strftime = real_strftime
    return {"stamped": stamped, "files": files}


# ---------------------------------------------------------------- what repr() escapes
def record_printable():
    """The characters str.isprintable() says aren't printable: repr() writes them as escapes."""
    return {"version": unicodedata.unidata_version, "not_printable": ranges(lambda c: not c.isprintable())}


# ---------------------------------------------------------------- read-only files
def record_read_only(textfile, folder):
    """What Windows lets 1.7.17 do with a read-only file: os.remove and os.replace onto it refused, textfile's savers
    onto it giving up after their tries, the file itself renamed (to its own name in other capitals, onto itself and
    onto its own hard link too) and copied with its mark. Each step on files of its own, then every file in the folder
    (its text and mark); an error's words with the folder as {folder} and a saver's temporary name as
    <file>.{tmp}.tmp."""
    os.makedirs(folder)
    shown = repr(folder)[1:-1]  # (the folder as it shows inside a repr of one of its files)
    steps = []

    def made(name, text="old", read_only=False):
        p = os.path.join(folder, name)
        with open(p, "w", encoding="utf-8", newline="") as fh:
            fh.write(text)
        if read_only:
            os.chmod(p, stat.S_IREAD)
        return p

    def step(name, fn):
        try:
            fn()
            error = None
        except OSError as e:
            words = re.sub(r"\.\d+-\d+\.tmp", ".{tmp}.tmp", str(e).replace(shown, "{folder}"))
            error = {"type": type(e).__name__, "winerror": e.winerror, "words": words}
        found = {}
        for n in sorted(os.listdir(folder)):
            p = os.path.join(folder, n)
            with open(p, encoding="utf-8") as fh:
                found[n] = {"text": fh.read(), "read_only": not os.access(p, os.W_OK)}
            os.chmod(p, stat.S_IWRITE | stat.S_IREAD)  # (the next step starts from an empty folder)
            os.remove(p)
        steps.append({"name": name, "error": error, "files": found})

    ro = made("RO L.txt", read_only=True)
    step("os.remove of a read-only file", lambda: os.remove(ro))
    odd = made("it's \u00a0\u200b\u3000 RO.txt", read_only=True)
    step("os.remove of a read-only file whose name has a ' and characters that don't print", lambda: os.remove(odd))
    src, dst = made("new.txt", "new"), made("RO.txt", read_only=True)
    step("os.replace onto a read-only file", lambda: os.replace(src, dst))
    dst = made("RO.txt", read_only=True)
    step("write_atomic onto a read-only file", lambda: textfile.write_atomic(dst, "new"))
    src, dst = made("new.txt", "new"), made("RO.txt", read_only=True)
    step("copy_atomic onto a read-only file, no retries", lambda: textfile.copy_atomic(src, dst, retries=0))
    src, dst = made("new.txt", "new"), made("RO.txt", read_only=True)
    step("move_file onto a read-only file", lambda: textfile.move_file(src, dst))
    ro = made("RO.txt", read_only=True)
    step("os.replace of a read-only file", lambda: os.replace(ro, os.path.join(folder, "moved.txt")))
    ro, other = made("RO.txt", "ro", read_only=True), made("w.txt", "w")
    step("os.replace of a read-only file onto another file", lambda: os.replace(ro, other))
    ro = made("RO.txt", "ro", read_only=True)
    step("copy_atomic of a read-only file", lambda: textfile.copy_atomic(ro, os.path.join(folder, "copy.txt")))
    ro = made("RO.json", "{ cut", read_only=True)
    step("set_aside of a read-only file", lambda: textfile.set_aside(ro))
    textfile.take_set_aside()
    # (a move to another drive: the rename refused as one across drives, so the file is copied, then its source
    # removed. Windows refuses to remove the read-only source, and then the copy, read-only as its source: 1.7.17
    # left the file twice)
    ro = made("RO L.txt", read_only=True)
    moved = os.path.join(folder, "moved L.txt")
    real_replace = os.replace

    def across_drives(a, b, *args, **kw):
        if (a, b) == (ro, moved):
            raise OSError(18, "The system cannot move the file to a different disk drive", a, None, b)
        return real_replace(a, b, *args, **kw)
    os.replace = across_drives
    try:
        step("move_file of a read-only file to another drive", lambda: textfile.move_file(ro, moved))
    finally:
        os.replace = real_replace
    # (a rename whose target is the file itself, under its name in other capitals, its own name or a hard link of it:
    # Windows lets it through, read-only or not; the switcher renames so when only capitals change, with os.rename)
    for how, rename in (("os.replace", os.replace), ("os.rename", os.rename), ("move_file", textfile.move_file)):
        ro = made("bass.txt", read_only=True)
        step(f"{how} of a read-only file to its name in other capitals",
             functools.partial(rename, ro, os.path.join(folder, "Bass.txt")))
        if how == "os.rename":
            continue
        ro = made("same.txt", read_only=True)
        step(f"{how} of a read-only file onto itself", functools.partial(rename, ro, ro))
        ro, link = made("a.txt", read_only=True), os.path.join(folder, "link.txt")
        os.link(ro, link)
        step(f"{how} of a read-only file onto its own hard link", functools.partial(rename, ro, link))
    return {"steps": steps}


if __name__ == "__main__":
    main()
