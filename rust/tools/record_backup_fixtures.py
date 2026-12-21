"""Records what the app does today with backups and your files' folder, as the fixtures the Rust backup crate is
checked against (rust/backup/tests/fixtures/backup.json, and python-backup.zip: a backup made by python-final, TS-D13).
Run it again after a change to backup.py, userfiles.py, paths.first_start or ui\\your_files.py's words:

    ".venv\\Scripts\\python.exe" rust\\tools\\record_backup_fixtures.py

It works on a temporary copy of the app as the tag python-final has it (fixtures_common.py: never your files,
settings, Equalizer APO or registry) and calls the app's own functions, each scenario in a folder of the copy's own
(AUTOEQSTUDIO_ROOT and AUTOEQSTUDIO_DATA pointed there, then paths.locate(), as the Python tests do), the clock fixed:
- backup.make of a set of files of every kind a backup takes or leaves out, each dated the same: the .zip itself,
  its names in order, each file's bytes and date, the manifest; backup.make with Equalizer APO not found; a file dated
  before 1980 (1.7.17 stopped with an error there);
- backup.read of that .zip, and backup.restore of it into places that hold files of their own, with and without
  Equalizer APO: the result, every file after, and what the copy kept first holds;
- backups made by hand (odd names, zip bombs, manifests of every form, damaged ones, profiles that aren't EQ files,
  settings of every form, names as another program may write them: "\\" between folders, a NUL): what read and
  restore say, and every file a restore changed;
- backup._safe of odd names, backup._runs_other_files of odd profile texts, backup._folder_here of settings texts
  (the bytes restored), backup.default_name;
- userfiles: test_userfiles.py's chain (an older copy's files moved in, a folder moved onto itself, Change… to a new
  folder) with every file and folder after each step, the highest copy number, the next free names, the records
  merged in each case, and problem_with's words;
- ui\\your_files.py's words: files() and moved_words() for each count;
- paths.first_start: a new copy, a start cut between its folders, a cut copy left, files of yours already there, no
  seed.
A file's bytes are kept as text when they are UTF-8, else as hex. The copy goes to the Recycle Bin at the end.
"""
import json
import os
import sys
import time
import zipfile

from fixtures_common import FIXED_TIME, ROOT, app_copy, faults, fixed_clock, from_copy, write_fixture

OUT = os.path.join(ROOT, "rust", "backup", "tests", "fixtures", "backup.json")
ZIP_OUT = os.path.join(ROOT, "rust", "backup", "tests", "fixtures", "python-backup.zip")
# (every file's time: 2026-11-19 12:00:07 UTC, an odd second, which a .zip's date rounds down)
MTIME = FIXED_TIME - 30 * 86400 + 7
OLD_TIME = 365 * 86400.0  # 1971-01-01: before the dates a .zip can hold
PROFILES = os.path.join("apo", "AutoEQ Studio", "profiles")


LONG = 4000  # (bytes: a longer file of one repeated character is kept as that character and its count)


def blob(raw):
    """A file's bytes: as text when they are UTF-8, else as hex; a long run of one character as {"repeat": [the
    character, how many]}. Any other long file stops the recorder (the fixture stays small)."""
    if isinstance(raw, str):
        raw = raw.encode("utf-8")
    if len(raw) > LONG:
        if raw == raw[:1] * len(raw):
            return {"repeat": [raw[:1].decode("latin-1"), len(raw)]}
        raise SystemExit(f"a file of {len(raw)} bytes that isn't one repeated character: nothing recorded")
    try:
        return {"text": raw.decode("utf-8")}
    except UnicodeDecodeError:
        return {"hex": raw.hex()}


def put(top, rel, raw, mtime=MTIME):
    """A file below top (rel with "/"), its folders made, dated mtime."""
    p = os.path.join(top, *rel.split("/"))
    os.makedirs(os.path.dirname(p), exist_ok=True)
    with open(p, "wb") as fh:
        fh.write(raw.encode("utf-8") if isinstance(raw, str) else raw)
    os.utime(p, (mtime, mtime))
    return p


def tree(top, skip=()):
    """{"files": [[rel, blob]], "folders": [rel]} of everything below top, A to Z (rel with "/"); paths starting with
    one of skip left out."""
    files, folders = [], []
    for d, subs, names in os.walk(top):
        for s in subs:
            rel = os.path.relpath(os.path.join(d, s), top).replace(os.sep, "/")
            if not rel.startswith(skip):
                folders.append(rel)
        for n in names:
            rel = os.path.relpath(os.path.join(d, n), top).replace(os.sep, "/")
            if not rel.startswith(skip):
                with open(os.path.join(d, n), "rb") as fh:
                    files.append([rel, blob(fh.read())])
    return {"files": sorted(files), "folders": sorted(folders)}


def outcome(fn, *args):
    """{"ok": fn(*args)}, or {"error": the type of what it raised, "words": its words}."""
    try:
        return {"ok": fn(*args)}
    except Exception as e:  # (recorded: the Rust checks compare the words)
        return {"error": type(e).__name__, "words": str(e)}


class Place:
    """The app's folders pointed at top (AUTOEQSTUDIO_ROOT top, AUTOEQSTUDIO_DATA top\\data, then paths.locate()), as
    the Python tests point them, and put back at the end."""

    def __init__(self, paths, top):
        self.paths, self.top = paths, top
        self.prof = os.path.join(top, PROFILES)

    def __enter__(self):
        self.before = {k: os.environ.get(k) for k in ("AUTOEQSTUDIO_ROOT", "AUTOEQSTUDIO_DATA")}
        os.makedirs(self.top, exist_ok=True)
        os.environ["AUTOEQSTUDIO_ROOT"] = self.top
        os.environ["AUTOEQSTUDIO_DATA"] = os.path.join(self.top, "data")
        self.paths.locate()
        return self

    def __exit__(self, *exc):
        for k, v in self.before.items():
            os.environ[k] = v
        self.paths.locate()


# ---------------------------------------------------------------- a backup made (TS-D13)
YOURS = [
    ("data/settings.json", '{"profiles": {"a": {"name": "A", "file": "A.txt", "filters": 3, "preamp": -1.5, '
                           '"source": "C:\\\\Elsewhere\\\\A.txt"}}, "files_folder": "Z:/gone", "notify": true}'),
    ("data/eq/settings.json", '{\n  "library": {}\n}'),
    ("data/eq/history.json", "[\r\n {\r\n  \"name\": \"EQ \\u00e9\"\r\n }\r\n]"),
    ("data/eq/listen.json", "{}"),
    ("data/eq/sources.json", '{"T.csv": {"site": "Site"}}'),
    ("data/app.log", "2026-12-19 12:00:00 the log\r\n"),
    ("data/eq/cache/databases.json", "{}"),
    ("data/backups/old.zip", b"PK\x05\x06" + bytes(18)),
    ("Targets/T.csv", "20 0\n"),
    ("Targets/A.txt", "20 1\n"),
    ("Targets/b.txt", "20 2\n"),
    ("Targets/Sub/Deep.txt", "20 3\n"),
    ("Targets/Sub/More/Deeper.txt", "20 4\n"),
    ("Targets/\u00dcn\u00efc\u00f6d\u00e9 \u2713.txt", "20 5\n"),
    ("Measurements/M L.txt", "20 6\n"),
    ("Measurements/M R.txt", "20 7\n"),
    ("Saved EQs/My EQ.txt", "Preamp: -3 dB\r\n"),
    ("Saved EQs/My EQ.wav", bytes(range(256)) * 4),
    ("downloads/site/M.txt", "20 0"),
    (PROFILES.replace(os.sep, "/") + "/P.txt", "Preamp: -1 dB\r\n"),
    (PROFILES.replace(os.sep, "/") + "/_Aux.txt", "Preamp: -2 dB"),
    (PROFILES.replace(os.sep, "/") + "/_trying.txt", "Preamp: 0 dB"),
    (PROFILES.replace(os.sep, "/") + "/_compare.txt", "Preamp: -1.0 dB\r\n"),
    (PROFILES.replace(os.sep, "/") + "/UPPER.TXT", "Preamp: -4 dB"),
    (PROFILES.replace(os.sep, "/") + "/Notes.md", "notes"),
    (PROFILES.replace(os.sep, "/") + "/Folder.txt/x.txt", "Preamp: -5 dB"),
]


def entries(zip_path):
    """[[name, blob, date_time, compress_type]] of a .zip, in its order."""
    with zipfile.ZipFile(zip_path) as z:
        return [[i.filename, blob(z.read(i)), list(i.date_time), i.compress_type] for i in z.infolist()]


def record_make(backup, paths, work):
    top = os.path.join(work, "make")
    for rel, raw in YOURS:
        put(top, rel, raw)
    os.makedirs(os.path.join(top, "Measurements", "Empty"))
    with Place(paths, top) as place, fixed_clock():
        dest = os.path.join(top, "out", "b.zip")
        info = backup.make(dest, place.prof)
        no_apo = backup.make(os.path.join(top, "out", "no apo.zip"), None)
        with open(dest, "rb") as fh:
            zipped = fh.read()
        with zipfile.ZipFile(dest) as z:
            manifest = z.read("backup.json").decode("utf-8")
        got = {"inputs": [[rel, blob(raw)] for rel, raw in YOURS], "empty_folders": ["Measurements/Empty"],
               "info": info, "manifest": manifest, "entries": entries(dest), "no_apo": no_apo,
               "no_apo_names": [e[0] for e in entries(os.path.join(top, "out", "no apo.zip"))],
               "out": sorted(os.listdir(os.path.join(top, "out")))}
    return got, zipped, dest


def record_old_date(backup, paths, work):
    """A file dated before 1980: zipfile refuses its date, and 1.7.17's Save a backup stopped (ValueError, which no box
    showed); no backup and no .part are left."""
    top = os.path.join(work, "old date")
    put(top, "Targets/Old.txt", "20 1\n", OLD_TIME)
    with Place(paths, top) as place, fixed_clock():
        got = outcome(backup.make, os.path.join(top, "out", "b.zip"), place.prof)
    return {"result": got, "out": sorted(os.listdir(os.path.join(top, "out")))}


# ---------------------------------------------------------------- the backup read and restored
def kept_of(top, kept):
    """What the copy kept before a restore holds: its name below top, its names, its manifest."""
    with zipfile.ZipFile(kept) as z:
        return {"name": os.path.relpath(kept, top).replace(os.sep, "/"), "names": z.namelist(),
                "manifest": json.loads(z.read("backup.json"))}


RESTORES = [
    # (the scenario, the files there before (rel, bytes), whether Equalizer APO is found)
    ("into a place with files of its own", [
        ("data/settings.json", '{"profiles": {}, "files_folder": "D:\\\\Mine", "notify": false}'),
        ("Targets/T.csv", "other"), ("Targets/New.csv", "20 9\n"), ("Saved EQs/x.txt", "mine"),
        (PROFILES.replace(os.sep, "/") + "/Other.txt", "Preamp: -6 dB")], True),
    ("without Equalizer APO", [], False),
]


def record_restore(backup, paths, work, zip_path):
    out = []
    for name, before, apo in RESTORES:
        top = os.path.join(work, "restore", name)
        for rel, raw in before:
            put(top, rel, raw)
        with Place(paths, top) as place, fixed_clock():
            got = outcome(backup.restore, zip_path, place.prof if apo else None)
        kept = None
        if "ok" in got:
            kept = kept_of(top, got["ok"]["kept"])
            got["ok"]["kept"] = kept["name"]
        out.append({"name": name, "apo": apo, "before": [[rel, blob(raw)] for rel, raw in before], "result": got,
                    "kept": kept, "after": tree(top, ("data/backups",))})
    return out


# ---------------------------------------------------------------- backups made by hand
MANIFEST = json.dumps({"app": "AutoEQ Studio", "format": 1})
GOOD = {"backup.json": MANIFEST, "data/settings.json": "{}", "inputs/target/A.txt": "20 1\n"}
P = "apo-profiles/"
ODD = [
    # (the case, its files, how they're packed, a corruption (bytes found, bytes written over them) or None,
    # whether Equalizer APO is found)
    ("odd names and profiles", {"backup.json": MANIFEST, "inputs/target/NUL": "1", "inputs/target/COM1.txt": "1",
                                "inputs/target/end.": "1", "inputs/target/ok.txt": "20 1\n",
                                P + "Inc.txt": "Include: C:\\other.txt\nPreamp: -1 dB\n",
                                P + "Dev.txt": "Device: all\nPreamp: -1 dB\n", P + "sub/P.txt": "Preamp: -1 dB\n",
                                P + "P.exe": "MZ", P + "Good.txt": "Preamp: -2 dB\nFilter 1: ON PK Fc 100 Hz Gain 3 dB Q 1\n",
                                "../evil.txt": "x", "C:/evil.txt": "x", "data/../../evil.txt": "x"},
     "deflated", None, True),
    ("odd backups", {"backup.json": json.dumps({"app": "AutoEQ Studio", "format": 1, "made": "x", "files": 3,
                                                "profiles": 0}),
                     "../evil.txt": "x", "data/../../evil2.txt": "x", "data/other.json": "x",
                     "inputs/target/Ok.csv": "20 0"}, "deflated", None, True),
    ("a newer backup", {"backup.json": json.dumps({"app": "AutoEQ Studio", "format": 99})}, "deflated", None, True),
    ("format true", {"backup.json": json.dumps({"app": "AutoEQ Studio", "format": True}),
                     "inputs/target/A.txt": "20 1\n"}, "deflated", None, True),
    ("format 1.0", {"backup.json": json.dumps({"app": "AutoEQ Studio", "format": 1.0})}, "deflated", None, True),
    ("format a word", {"backup.json": json.dumps({"app": "AutoEQ Studio", "format": "1"})}, "deflated", None, True),
    ("format below 1", {"backup.json": json.dumps({"app": "AutoEQ Studio", "format": -3}),
                        "inputs/target/A.txt": "20 1\n"}, "deflated", None, True),
    ("format past 64 bits", {"backup.json": '{"app": "AutoEQ Studio", "format": 100000000000000000000000}'},
     "deflated", None, True),
    ("another app", {"backup.json": json.dumps({"app": "AutoEQ Local", "format": 1})}, "deflated", None, True),
    ("a manifest that is a list", {"backup.json": "[1]"}, "deflated", None, True),
    ("a manifest with a byte-order mark", {"backup.json": "\ufeff" + MANIFEST}, "deflated", None, True),
    ("a manifest in UTF-16", {"backup.json": MANIFEST.encode("utf-16")}, "deflated", None, True),
    ("a manifest past 1 MB", {"backup.json": {"padded": [MANIFEST[:-1] + ', "pad": "', "0", 3_000_000, '"}']}},
     "deflated", None, True),
    ("a manifest without its date and counts", {"backup.json": MANIFEST}, "deflated", None, True),
    ("counts and date of other forms", {"backup.json": json.dumps({"app": "AutoEQ Studio", "format": 1, "made": 5,
                                                                   "files": "3", "profiles": True})},
     "deflated", None, True),
    ("counts of another number form", {"backup.json": json.dumps({"app": "AutoEQ Studio", "format": 1, "made": "m",
                                                                  "files": 2.0, "profiles": -1})},
     "deflated", None, True),
    ("not json", {"backup.json": "{"}, "deflated", None, True),
    ("deep", {"backup.json": {"padded": ["", "[", 100_000, ""]}}, "deflated", None, True),
    ("no manifest", {"x.txt": "1"}, "deflated", None, True),
    ("a manifest packed without compression", dict(GOOD), "stored", None, True),
    ("a file and a folder", dict(GOOD, **{"inputs/target/x": "1", "inputs/target/x/y.txt": "2"}), "deflated", None,
     True),
    ("a bad checksum", dict(GOOD), "stored", ["20 1\n", "21"], True),
    ("too large", dict(GOOD, **{"inputs/target/big.txt": {"padded": ["", "0", 50_000_001, ""]}}), "deflated", None,
     True),
    ("just within the limit", dict(GOOD, **{"inputs/target/big.txt": {"padded": ["", "0", 50_000_000, ""]}}),
     "deflated", None, True),
    ("settings nested too deep", {"backup.json": MANIFEST, "inputs/target/A.txt": "20 1\n",
                                  "data/settings.json": {"padded": ["", "[", 100_000, ""]},
                                  P + "Real.txt": "# made in AutoEQ Studio\n",
                                  P + "Conv.txt": "Convolution: room.wav\n"}, "deflated", None, True),
    ("profiles' sources", {"backup.json": MANIFEST, "data/settings.json": json.dumps(
        {"profiles": {"p": {"name": "P", "file": "P.txt", "filters": 1, "source": "C:\\Elsewhere\\Preset.txt"},
                      "q": "a word", "r": {"name": "R"}}, "files_folder": "Z:\\gone", "zeta": [1, 2.5, None]}),
        P + "P.txt": "Preamp: -1 dB\n"}, "deflated", None, True),
    ("profiles without Equalizer APO", {"backup.json": MANIFEST, P + "P.txt": "Preamp: -1 dB\n",
                                        P + "Inc.txt": "Include: x.txt\n", "inputs/target/A.txt": "20 1\n"},
     "deflated", None, False),
    ("a profile left out with Equalizer APO", {"backup.json": MANIFEST, P + "Inc.txt": "Include: x.txt\n",
                                               "inputs/target/A.txt": "20 1\n"}, "deflated", None, True),
    ("files of no folder of the app's", {"backup.json": MANIFEST, "inputs/old/x.csv": "1", "presets/x.txt": "1",
                                         "inputs/target": "1", "output/Sub/E.txt": "Preamp: -1 dB",
                                         "inputs/sources.json": '{"A.txt": {"site": "S"}}', "inputs/target/": "",
                                         "data/eq/history.json": "[]", "data/eq/listen.json": "{}",
                                         "data/eq/settings.json": "{}", "data/eq/cache/x.json": "{}"},
     "deflated", None, True),
    ("names in other scripts", {"backup.json": MANIFEST, "inputs/target/\u00dcn\u00efc\u00f6d\u00e9 \u2713.txt": "1",
                                "inputs/measurement/\u65e5\u672c L.txt": "2", P + "\u00c9Q.txt": "Preamp: -1 dB"},
     "deflated", None, True),
    ("names with backslashes between folders", {"backup.json": MANIFEST,
                                                 "data\\settings.json": '{"profiles": {}, "x": 1}',
                                                 "inputs\\target\\T.csv": "20 0", "inputs/target\\Sub\\S.txt": "20 1",
                                                 "output\\My EQ.txt": "Preamp: -3 dB",
                                                 "apo-profiles\\P.txt": "Preamp: -1 dB\n",
                                                 "inputs/target/D.txt": "first", "inputs\\target\\D.txt": "second",
                                                 "inputs\\..\\..\\evil.txt": "x", "\\inputs\\target\\x.txt": "x"},
     "deflated", None, True),
    ("names cut at a NUL character", {"backup.json\x00.txt": MANIFEST, "inputs/target/A.txt\x00.exe": "20 1\n",
                                      "inputs/target/B\x00/C.txt": "20 2\n"}, "deflated", None, True),
    ("a backup packed with bzip2", {"backup.json": MANIFEST, P + "B.txt": "Preamp: -1 dB\n"}, "bzip2", None, True),
    ("a profile packed with bzip2", {"backup.json": MANIFEST, P + "B.txt": "Preamp: -1 dB\n",
                                     "inputs/target/A.txt": "20 1\n"}, "bzip2 profiles", None, True),
]

# (how a hand-made backup's files are packed: all one way, or the profiles' files with bzip2 and the others deflated)
METHODS = {"deflated": zipfile.ZIP_DEFLATED, "stored": zipfile.ZIP_STORED, "bzip2": zipfile.ZIP_BZIP2,
           "bzip2 profiles": zipfile.ZIP_DEFLATED}


def member_bytes(data):
    """A hand-made backup's file: text, bytes, or {"padded": [before, a character, how many of it, after]}."""
    if isinstance(data, dict):
        before, ch, n, after = data["padded"]
        return (before + ch * n + after).encode("utf-8")
    return data.encode("utf-8") if isinstance(data, str) else data


def member_record(data):
    return data if isinstance(data, dict) else blob(member_bytes(data))


# (zipfile on Windows writes a name's "\" as "/" and cuts it at a NUL, as it does when it reads one: such a name is
# written with a stand-in character in that place, then put back in the .zip's bytes, as another program writes it)
RAW_NAME = {"\\": "\x01", "\x00": "\x02"}


def hand_made(path, members, method, corrupt):
    stand_ins = {}
    with zipfile.ZipFile(path, "w", METHODS[method]) as z:
        for name, data in members.items():
            stored = "".join(RAW_NAME.get(ch, ch) for ch in name)
            if stored != name:
                stand_ins[stored] = name
            bzip2 = method == "bzip2 profiles" and name.startswith(P)
            z.writestr(stored, member_bytes(data), compress_type=zipfile.ZIP_BZIP2 if bzip2 else None)
    if stand_ins:
        with open(path, "rb") as fh:
            raw = fh.read()
        for stored, name in stand_ins.items():
            # (twice: the file's own header and the list at the .zip's end)
            if raw.count(stored.encode("utf-8")) != 2:
                raise SystemExit(f"{name!r} isn't twice in {path}: nothing recorded")
            raw = raw.replace(stored.encode("utf-8"), name.encode("utf-8"))
        with open(path, "wb") as fh:
            fh.write(raw)
    if corrupt:
        with open(path, "r+b") as fh:
            raw = fh.read()
            fh.seek(raw.index(corrupt[0].encode("utf-8")))
            fh.write(corrupt[1].encode("utf-8"))
    return path


BEFORE = [("data/settings.json", '{"profiles": {}}')]


def record_odd(backup, paths, work):
    out = []
    for name, members, method, corrupt, apo in ODD:
        top = os.path.join(work, "odd", name)
        for rel, raw in BEFORE:
            put(top, rel, raw)
        os.makedirs(os.path.join(top, PROFILES))
        src = hand_made(os.path.join(work, "odd", name + ".zip"), members, method, corrupt)
        with open(src, "rb") as fh:
            zipped = fh.read()
        with Place(paths, top) as place, fixed_clock():
            before = tree(top)
            read = outcome(backup.read, src)
            restored = outcome(backup.restore, src, place.prof if apo else None)
            if "ok" in restored:
                restored["ok"]["kept"] = os.path.relpath(restored["ok"]["kept"], top).replace(os.sep, "/")
            after = tree(top, ("data/backups",))
        out.append({"name": name, "members": [[n, member_record(d)] for n, d in members.items()], "method": method,
                    "corrupt": corrupt, "apo": apo, "zip": zipped.hex(),
                    "before": [[rel, blob(raw)] for rel, raw in BEFORE],
                    "read": read, "restore": restored,
                    "changed": [f for f in after["files"] if f not in before["files"]],
                    "gone": [f for f in before["files"] if f not in after["files"]]})
    return out


# ---------------------------------------------------------------- the rules, one by one
SAFE = [
    "", "/", "inputs", "inputs/", "inputs/x", "inputs/target", "inputs/target/", "inputs/target/x.txt",
    "inputs/target/Sub/x.txt", "inputs//x", "inputs/target//x", "/inputs/x", "\\inputs\\x", "inputs\\target\\x",
    "inputs/../x", "inputs/target/../../x", "inputs/target/..", "inputs/target/.", "inputs/target/..x",
    "inputs/target/x..", "C:/x", "inputs/ta:rget/x", "inputs/target/x:y", "inputs/target/NUL", "inputs/target/nul.txt",
    "inputs/target/Con .txt", "inputs/target/ CON.txt", "inputs/target/COM1", "inputs/target/com9.json",
    "inputs/target/COM0.txt", "inputs/target/COM10.txt", "inputs/target/LPT\u00b9.txt", "inputs/target/lpt\u00b3",
    "inputs/target/COM\u2074.txt", "inputs/target/CONIN$", "inputs/target/conout$.x", "inputs/target/AUX.a.b",
    "inputs/target/PRN.", "inputs/target/\u3000CON\u3000.txt", "inputs/target/\u00a0NUL.txt",
    "inputs/target/\uff23\uff2f\uff2e.txt", "inputs/target/CONSOLE.txt", "inputs/target/x ", "inputs/target/x.",
    "inputs/target/ x", "inputs/target/x\u3000", "inputs/target/x\u00a0", "inputs/target/a\x1fb", "inputs/target/a\x7fb",
    "inputs/target/a\x85b", "inputs/target/a\u2028b", "inputs/target/a\tb", "inputs/target/\u00dcn\u00efc\u00f6d\u00e9.txt",
    "inputs/measurement/M L.txt", "inputs/sources.json", "inputs/old/x.csv", "INPUTS/target/x", "Inputs/target/x",
    "output", "output/", "output/x", "output/Sub/x", "output/x/", "presets/x.txt", "backup.json", "data/settings.json",
    "data/eq/settings.json", "data/eq/history.json", "data/eq/listen.json", "data/eq/sources.json",
    "data/eq/cache/x.json", "data/other.json", "data/SETTINGS.JSON", "data/", "data", "data/eq/", "Data/settings.json",
    "apo-profiles", "apo-profiles/", "apo-profiles/x.txt", "apo-profiles/X.TXT", "apo-profiles/x.Txt",
    "apo-profiles/x.txt.exe", "apo-profiles/x.exe", "apo-profiles/x", "apo-profiles/.txt", "apo-profiles/sub/x.txt",
    "apo-profiles//x.txt", "apo-profiles/x.txt/", "apo-profiles/_Aux.txt", "apo-profiles/Aux.txt",
    "apo-profiles/_trying.txt", "apo-profiles/_compare.txt", "apo-profiles/x .txt", "apo-profiles/x.txt ",
    "apo-profiles/\u0130.txt", "apo-profiles/x.\u0130XT", "apo-profiles/\u00e9.TXT", "APO-PROFILES/x.txt",
    "inputs/target/\u0000x", "inputs/target/a/b/c/d/e.txt",
]


def record_safe(backup):
    return [[name, backup._safe(name)] for name in SAFE]


RUNS = [
    "Preamp: -1 dB", "Include: x.txt", "include:x.txt", "INCLUDE : x", "  Include: x", "\tDevice: all", "Device 1: all",
    "Device1: x", "#Include: x", "# Include: x", "Include x", "Includes: x", "Preamp: -1 dB\r\nInclude: x",
    "Preamp: -1 dB\nDevice: all\n", "Preamp: -1 dB\u2028Include: x", "Preamp: -1 dB\x0bDevice: x",
    "Preamp: -1 dB\x85Include: x", "Filter 1: ON PK Fc 100 Hz Gain 3 dB Q 1", "Channel: L\nStage: pre-mix",
    "Convolution: room.wav", "VSTPlugin: Library x.dll", "Eval: x = 1", "Copy: L=R", "\u3000Include: x",
    "\u00a0Device: x", "Inc lude: x", "\u0130nclude: x", "Include\u3000: x", "Include2: x", "Include 2 : x", "",
    "\n\n", "Device:", "device", "Include:", "Ünïcode: x",
]


def record_runs(backup):
    return [[text, backup._runs_other_files(text)] for text in RUNS]


SETTINGS = [
    ('{"profiles": {"p": {"name": "P", "source": "C:\\\\x.txt", "file": "P.txt"}}, "files_folder": "Z:\\\\gone"}',
     "D:\\Here"),
    ('{"profiles": {"p": {"name": "P", "source": "C:\\\\x.txt"}}, "files_folder": "Z:\\\\gone", "notify": true}', None),
    ('{"files_folder": "Z:\\\\gone", "a": 1, "b": [1, 2]}', "D:\\Here"),
    ('{"a": 1}', "D:\\Here"),
    ('{"a": 1}', ""),
    ('{"profiles": "a word", "x": NaN, "y": Infinity, "z": -0.0}', None),
    ('{"profiles": {"p": [1], "q": null, "r": {"source": 1}}}', None),
    ('{"profiles": null, "big": 100000000000000000000000, "f": 1e400, "e": 1.5e-7}', None),
    ('{"name": "\u00e9\u65e5\U0001f3a7 \\u00e9\\ud83c\\udfa7", "files_folder": 5}', "C:\\Users\\\u00c9\\Docs"),
    ('{"a": 1, "a": 2, "profiles": {}, "files_folder": "x", "files_folder": "y"}', None),
    ('[1, 2]', "D:\\Here"),
    ('null', "D:\\Here"),
    ('"text"', None),
    ('', "D:\\Here"),
    ('{"cut', "D:\\Here"),
    ('[' * 2000, "D:\\Here"),
    ('{"a": [[[[[[[[[[1]]]]]]]]]], "profiles": {}}', None),
    ('{\r\n "devices": {\r\n  "x|y": {\r\n   "label": "X"\r\n  }\r\n }\r\n}', "D:\\Here"),
]
# (settings saved by Notepad with a byte-order mark or as UTF-16, or in Windows-1252: 1.7.17 restored them as they
# were; the Rust checks compare this app's answer with 1.7.17's answer for the same settings in plain UTF-8)
ENCODED = [
    ('{"profiles": {"p": {"name": "P", "source": "C:\\\\x.txt"}}, "files_folder": "Z:\\\\gone"}', "D:\\Here"),
    ('{"name": "caf\u00e9", "files_folder": "Z:\\\\gone"}', None),
]


def record_settings_here(backup):
    out = [[blob(text), here, blob(backup._folder_here(text.encode("utf-8"), here))] for text, here in SETTINGS]
    encoded = []
    for text, here in ENCODED:
        for name, raw in (("byte-order mark", b"\xef\xbb\xbf" + text.encode("utf-8")), ("UTF-16", text.encode("utf-16")),
                          ("Windows-1252", text.encode("cp1252"))):
            encoded.append({"encoding": name, "raw": blob(raw), "here": here,
                            "python": blob(backup._folder_here(raw, here)),
                            "as_utf8": blob(backup._folder_here(text.encode("utf-8"), here))})
    return {"plain": out, "encoded": encoded}


# ---------------------------------------------------------------- your files' folder
def record_userfiles(paths, userfiles, work):
    """tests\\app\\test_userfiles.py's chain on one set of folders (your files in top\\files, the data in top\\fdata,
    an older copy's in top\\old), every file and folder after each step."""
    top = os.path.join(work, "userfiles")
    old = os.path.join(top, "old")
    out = {}
    with Place(paths, os.path.join(top, "files")):
        os.environ["AUTOEQSTUDIO_DATA"] = os.path.join(top, "fdata")
        paths.locate()
        for rel, text in (("old/inputs/target/T.csv", "20 0"), ("old/inputs/measurement/M L.txt", "20 1"),
                          ("old/output/My EQ.txt", "Preamp: -3 dB"),
                          ("old/inputs/sources.json", '{"M L.txt": {"site": "Old"}, "T.csv": {"site": "Old"}}'),
                          ("files/Measurements/M L.txt", "20 9"), ("files/Targets/T.csv", "20 0"),
                          ("fdata/eq/sources.json", json.dumps({"T.csv": {"site": "Ours"}}))):
            put(top, rel, text)
        out["before"] = tree(top)
        pairs, sources = userfiles.old_places([old])
        rel = lambda p: os.path.relpath(p, top).replace(os.sep, "/")
        out["old_places"] = {"pairs": [[rel(o), rel(n)] for o, n in pairs], "sources": [rel(s) for s in sources]}
        out["count"] = userfiles.count_files(pairs)
        out["moved_in"] = list(userfiles.move_all(pairs, sources))
        out["after_moved_in"] = tree(top)
        out["onto_itself"] = list(userfiles.move_tree(paths.TARGETS, paths.TARGETS))
        out["after_onto_itself"] = tree(top)
        new = os.path.join(top, "elsewhere")
        pairs = userfiles.change_pairs(new)
        out["change_pairs"] = [[rel(o), rel(n)] for o, n in pairs]
        out["change_count"] = userfiles.count_files(pairs)
        out["changed"] = list(userfiles.move_all(pairs))
        out["after_change"] = tree(top)
        out["problems"] = [[case, userfiles.problem_with(p)] for case, p in (
            ("inside the program", os.path.join(paths.PROGRAM, "mine")),
            ("the program", paths.PROGRAM),
            ("inside Targets", os.path.join(paths.TARGETS, "x")),
            ("Targets", paths.TARGETS),
            ("inside Saved EQs in other capitals", os.path.join(paths.ROOT.upper(), "SAVED EQS", "y")),
            ("beside Targets", os.path.join(paths.ROOT, "Targets2")),
            ("a new folder", os.path.join(top, "fine", "new")),
            ("your files' folder", paths.ROOT))]
        blocked = os.path.join(top, "blocked")
        os.makedirs(os.path.join(blocked, f".autoeq-studio-probe-{os.getpid()}"))
        out["problems"].append(["a folder where the probe file can't be made", userfiles.problem_with(blocked)])
        out["after_problems"] = tree(top, ("blocked",))
    return out


def record_highest(userfiles, work):
    """tests\\ui\\test_your_files_words.py's test_move_gives_the_highest_copy_number, and more copies: the numbers
    a move gives."""
    out = []
    for name, old_files, new_files in (
            ("(2) taken", [("M.txt", "20 1"), ("N.txt", "20 5")],
             [("M.txt", "20 2"), ("M (2).txt", "20 3"), ("N.txt", "20 6")]),
            ("the same bytes", [("S.txt", "same"), ("D.txt", "one")], [("S.txt", "same"), ("D.txt", "two")]),
            ("a folder of the name", [("x", "a file")], [("x/inside.txt", "1")]),
            ("names of every form", [(".hidden", "1"), ("a.b.c", "2"), ("noext", "3"), ("Sub/x.txt", "4"),
                                     ("..x.y", "5")],
             [(".hidden", "x"), ("a.b.c", "x"), ("noext", "x"), ("Sub/x.txt", "x"), ("Sub/x (2).txt", "x"),
              ("Sub/x (3).txt", "x"), ("..x.y", "x")]),
            ("nothing there yet", [("A/B/c.txt", "1"), ("d.txt", "2")], []),
    ):
        top = os.path.join(work, "highest", name)
        for rel, text in old_files:
            put(os.path.join(top, "old"), rel, text)
        for rel, text in new_files:
            put(os.path.join(top, "new"), rel, text)
        before = tree(top)
        got = list(userfiles.move_tree(os.path.join(top, "old"), os.path.join(top, "new")))
        out.append({"name": name, "before": before, "result": got, "after": tree(top)})
    return out


def record_merges(paths, userfiles, work):
    """userfiles.merge_sources: an older record merged into ours in each case (ours there or not, either of another
    form), and whether the older record and its folder went."""
    out = []
    for name, theirs, ours in (
            ("ours missing", '{"a": {"site": "A"}}', None),
            ("nothing new", '{"a": {"site": "A"}}', '{"a": {"site": "Ours"}}'),
            ("both empty", "{}", "{}"),
            ("theirs empty, ours missing", "{}", None),
            ("theirs a list", "[1]", '{"a": 1}'),
            ("ours a list", '{"a": 1}', "[1]"),
            ("theirs damaged", '{"cut', '{"a": 1}'),
            ("ours damaged", '{"b": {"site": "B"}}', '{"cut'),
            ("new ones after ours", '{"z": 1, "a": 2, "m": 3}', '{"a": 9, "\u00e9": 8}'),
    ):
        top = os.path.join(work, "merges", name)
        with Place(paths, top):
            put(top, "old/inputs/sources.json", theirs)
            put(top, "old/inputs/keep.txt" if name == "nothing new" else "old/other.txt", "x")
            if ours is not None:
                put(top, "data/eq/sources.json", ours)
            before = tree(top)
            got = outcome(userfiles.merge_sources, os.path.join(top, "old", "inputs", "sources.json"))
            out.append({"name": name, "before": before, "result": got, "after": tree(top)})
    return out


def record_words(paths, your_files, work):
    with Place(paths, os.path.join(work, "words")):
        return {"root": paths.ROOT, "files": [[n, your_files.files(n)] for n in range(4)],
                "moved": [[[m, r, h], your_files.moved_words(m, r, h)] for m, r, h in (
                    (0, 0, 0), (1, 0, 0), (2, 0, 0), (1, 1, 2), (2, 2, 2), (3, 2, 3), (5, 1, 4), (0, 1, 2),
                    (1, 1, 0))]}


# ---------------------------------------------------------------- the first start
FIRST = [
    # (the case, the seed's files, the files there before)
    ("a new copy", [("Targets/T.txt", "20 1\n"), ("Measurements/M.txt", "20 2\n"), ("Measurements/Sub/S.txt", "3"),
                    ("sources.json", "{}"), ("cache/databases.json", "{}"), ("cache/squigsites.json", "[]")], []),
    ("a start cut between its folders", [("Targets/T.txt", "20 1\n"), ("Measurements/M.txt", "20 1\n")],
     [("files/Targets/Mine.txt", "mine"), ("files/Measurements.part/M.txt", "20 1\n")]),
    ("a cut copy left", [("Targets/T.txt", "20 1\n"), ("Measurements/M.txt", "20 2\n")],
     [("files/Targets.part/half.txt", "half")]),
    ("files of yours there", [("Targets/T.txt", "20 1\n"), ("Measurements/M.txt", "20 2\n"), ("sources.json", "{}"),
                              ("cache/databases.json", "{}"), ("cache/squigsites.json", "[]")],
     [("files/Measurements/Mine.txt", "mine"), ("fdata/eq/sources.json", '{"Mine.txt": {}}'),
      ("fdata/eq/cache/databases.json", "mine")]),
    ("an installed copy's seed", [("Targets/T.txt", "seed"), ("cache/databases.json", "seed")], []),
    ("no seed", [], []),
]


def record_first_start(paths, work):
    out = []
    for name, seed, before in FIRST:
        top = os.path.join(work, "first start", name)
        os.makedirs(top)
        for rel, text in seed:
            put(os.path.join(top, "seed"), rel, text)
        for rel, text in before:
            put(top, rel, text)
        with Place(paths, os.path.join(top, "files")):
            os.environ["AUTOEQSTUDIO_DATA"] = os.path.join(top, "fdata")
            paths.locate()
            real = paths.SEED
            paths.SEED = os.path.join(top, "seed")
            try:
                got = outcome(paths.first_start)
            finally:
                paths.SEED = real
        out.append({"name": name, "seed": [[rel, blob(text)] for rel, text in seed],
                    "before": [[rel, blob(text)] for rel, text in before], "result": got,
                    "after": tree(top, ("seed",))})
    return out


def write_zip_fixture(app, path, raw):
    """The backup .zip itself, written as write_fixture writes (whole to <path>.tmp, then put in place), only when no
    fault stops the recording."""
    found = faults(app)
    if found:
        raise SystemExit(f"{path}: {'; '.join(found)}: nothing recorded")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path + ".tmp", "wb") as fh:
        fh.write(raw)
    os.replace(path + ".tmp", path)
    print(path, len(raw), "bytes")


def main():
    if sys.argv[1:]:
        raise SystemExit(__doc__)
    with app_copy() as app:
        import backup
        import paths
        import textfile
        import userfiles
        from ui import your_files
        from_copy(app, backup, paths, textfile, userfiles, your_files)
        work = os.path.join(app.base, "work")
        made, zipped, zip_path = record_make(backup, paths, work)
        with fixed_clock():
            local = list(time.localtime(time.time())[:6])
            default_name = backup.default_name()
        data = {
            "when": FIXED_TIME,
            "local": local,
            "mtime": MTIME,
            "mtime_local": list(time.localtime(MTIME)[:6]),
            "default_name": default_name,
            "make": made,
            "read": outcome(backup.read, zip_path),
            "old_date": record_old_date(backup, paths, work),
            "restore": record_restore(backup, paths, work, zip_path),
            "odd": record_odd(backup, paths, work),
            "safe": record_safe(backup),
            "runs_other_files": record_runs(backup),
            "settings_here": record_settings_here(backup),
            "userfiles": record_userfiles(paths, userfiles, work),
            "highest": record_highest(userfiles, work),
            "merges": record_merges(paths, userfiles, work),
            "words": record_words(paths, your_files, work),
            "first_start": record_first_start(paths, work),
        }
        write_zip_fixture(app, ZIP_OUT, zipped)
        write_fixture(OUT, data)


if __name__ == "__main__":
    main()
