"""Records what the app does today with This PC and Find…'s rows, as the fixtures the Rust library and find crates are
checked against (rust/library/tests/fixtures/library.json and rust/find/tests/fixtures/find.json). Run it again after a
change to eq\\library.py, ui\\picker.py or what they read (inputs.py's names, rigs.py's tags):

    ".venv\\Scripts\\python.exe" -X utf8 rust\\tools\\record_library_fixtures.py

It works on a temporary copy of the app as the tag python-final has it (fixtures_common.py: never your files,
settings, Equalizer APO or registry), offline, and calls the app's own functions:
- library.sniff_text of made-up texts (the least number of rows, rising rows, the range, comments, separators, line
  breaks, odd numbers); library._good_cache of caches of other forms; library._group and guess_kind of made-up paths,
  with the app's Targets and Measurements put at fixed made-up places for the call, so the ids don't depend on where
  the copy is; os.path.expanduser and expandvars, library._asked_for and _usual_folders under a made-up home and
  variables (set for the call, then put back);
- library._scan of a made folder tree: the copy's own folder, with folders of curves, the app's folders, folders never
  searched, a folder 16 deep and one 17 deep, another copy's downloads, a junction back up and one out, files that
  aren't curves; every file's time set to a fixed value first. Its paths are kept with "{TOP}" for the copy's folder
  ("{top}" in the cache's lower-case keys), so the Rust test builds the same tree in a folder of its own;
- ui\\picker.py's drawing (render, _render_filters, failed_filters, app_rows, pc_rows, db_rows, _rig_tag, _add_row,
  _add_file_row) on a stand-in of the window: real Qt widgets (offscreen, never shown) for its search box, ticks,
  lists and rows, and the page's state as data. The data: the copy's files in the app (more targets and measurements
  added, some unticked), This PC's rows of a search of made folders (under the home and under the copy) with their
  rig tags, the tests' online lists with their rig tags (/api/db), plus made-up rows (200 online entries, 45 This PC
  rows, nameless entries, entries of databases with their own conversions, a row in a database's downloads folder).
  Every path in that data is made a fixed made-up one before the drawing, so the fixture holds no folder of this PC.
  Each case: an ask (kind, tab, words, filters, the tick, files shown, previews, a Use downloading, lists loading,
  This PC searched, offline) and what the window shows: each line of the list (headings, notes, rows with their
  words, tooltips, marks, buttons and ⋯ menus, files shown), the three filters' lists, the ticks, Clear filters, the
  tabs and the line under the filters.
The copy goes to the Recycle Bin at the end (about 20 seconds in all).
"""
import hashlib
import json
import os
import shutil
import sys
import types

from fixtures_common import ROOT, app_copy, from_copy, write_fixture

LIB_OUT = os.path.join(ROOT, "rust", "library", "tests", "fixtures", "library.json")
FIND_OUT = os.path.join(ROOT, "rust", "find", "tests", "fixtures", "find.json")

# (fixed made-up places: the find fixture's paths, and the app's folders for _group's ids)
FAKE_TOP = "C:\\Users\\Someone\\AutoEQ Studio"
FAKE_HOME = "C:\\Users\\Someone"
FIXED = "C:\\Fixed\\Studio"
# (each file's time: 2026-12-19 12:00:00.1234567 UTC, then a second and 100 ns more for each next file)
FIRST_NS, NS_STEP = 1_797_681_600_123_456_700, 1_000_000_100


def curve(n=80, start=20.0, step=1.1, db=lambda i: 80 + i % 5, sep="\t"):
    return "".join(f"{start * step ** i:.2f}{sep}{db(i)}\n" for i in range(n))


# ---------------------------------------------------------------- sniff_text, _good_cache, the variables
def sniff_cases():
    rows = lambda fs, sep="\t": "".join(f"{f}{sep}80\n" for f in fs)
    log = lambda n, lo, hi: [round(lo * (hi / lo) ** (i / (n - 1)), 3) for i in range(n)]
    cases = {
        "80 rows": curve(),
        "32 rows": rows(log(32, 20, 20000)),
        "31 rows": rows(log(31, 20, 20000)),
        "36 rows, 20 Hz to 11.8 kHz": "\n".join(f"{20 * 1.2 ** i:.2f} {i % 5}" for i in range(36)),
        "falling": rows(list(reversed(log(40, 20, 20000)))),
        "4 of 40 steps not rising": rows([f for f in log(37, 20, 20000)] + [19000, 18000, 17000, 16000]),
        "5 of 40 steps not rising": rows([f for f in log(36, 20, 20000)] + [19000, 18000, 17000, 16000, 15000]),
        "from 101 Hz": rows(log(40, 101, 20000)),
        "to 7999 Hz": rows(log(40, 20, 7999)),
        "exactly 100 Hz to 8 kHz": rows(log(40, 100, 8000)),
        "comments and a header": "* made\n# by\n; hand\nFrequency,dB\n\n" + curve(),
        "commas": curve(sep=","),
        "semicolons and spaces": curve(sep=" ; "),
        "Unicode spaces": curve(sep="\u3000"),
        "no-break spaces": curve(sep="\xa0"),
        "values at the edge": "".join(f"{f}\t{v}\n" for f in log(40, 20, 20000) for v in [250, -250, 249.9][:1])
        + "".join(f"{f}\t{v}\n" for f, v in zip(log(10, 30, 9000), [250, -250, 249.9, -249.9, "nan", "inf", "-inf",
                                                                     "1e3", "x", ""])),
        "frequencies at the edge": rows([0, -5, 50000, 49999.9, "nan", "inf"] + log(31, 20, 20000)),
        "odd numbers": rows(["1_000", "\u0661\u0660\u0660", "+20", "2e2", "20.", ".5e3", "0x10", "١_٠"] + log(30, 20, 20000)),
        "line breaks": "\r\n".join(f"{f}\t1" for f in log(12, 20, 20000)) + "\r"
        + "\x0b".join(f"{f}\t1" for f in log(12, 25, 19000)) + "\u2028"
        + "\x1c".join(f"{f}\t1" for f in log(12, 30, 18000)),
        "one column": "\n".join(str(f) for f in log(40, 20, 20000)),
        "three columns": rows([f"{f}\t80" for f in log(40, 20, 20000)]),
        "leading separators": "".join(f",{f},80\n" for f in log(40, 20, 20000)),
        "empty": "",
        "white space only": " \n\t\n",
    }
    return cases


CACHE_FORMS = [
    {"c:\\a.txt": [1.0, 10, {"points": 60, "fmin": 20.0, "fmax": 20000.0}], "c:\\b.txt": [1.0, 10, None],
     "c:\\x": [1, 2], "c:\\y": "z", "c:\\w": [1, "2", None], "c:\\v": [1, 2, {"points": "x"}]},
    {"c:\\int time.txt": [5, 10.0, {"points": 33, "fmin": 20, "fmax": 20000, "more": "kept"}],
     "c:\\bool time.txt": [True, 10, None], "c:\\bool size.txt": [1.5, False, None],
     "c:\\bool points.txt": [1.5, 10, {"points": True, "fmin": 20.0, "fmax": 20000.0}],
     "c:\\missing fmax.txt": [1.5, 10, {"points": 40, "fmin": 20.0}], "c:\\list info.txt": [1.5, 10, [1, 2, 3]],
     "c:\\four.txt": [1.5, 10, None, 1], "c:\\nan time.txt": [float("nan"), 10, None],
     "c:\\inf size.txt": [1.5, float("inf"), {"points": float("nan"), "fmin": 1, "fmax": 2.5}],
     "c:\\big.txt": [1.5, 10 ** 30, None], "c:\\null time.txt": [None, 10, None]},
    [1], None, "text", {},
]


def record_vars(library):
    """expanduser, expandvars, _asked_for and _usual_folders under made-up variables (set for the calls only)."""
    import ntpath
    from eq import settings
    names = ("USERPROFILE", "USERNAME", "HOMEDRIVE", "HOMEPATH", "OneDrive", "AEQ_FOLDER", "AEQ_EMPTY", "aeq_lower")
    kept = {k: os.environ.get(k) for k in names}
    setups = {
        "profile": {"USERPROFILE": "C:\\Users\\Someone", "USERNAME": "Someone", "AEQ_FOLDER": "D:\\Curves",
                    "AEQ_EMPTY": "", "aeq_lower": "E:\\lower"},
        "profile and OneDrive": {"USERPROFILE": "C:\\Users\\Someone", "USERNAME": "Someone",
                                 "OneDrive": "C:\\Users\\Someone\\OneDrive"},
        "OneDrive the same": {"USERPROFILE": "C:\\Users\\Someone", "OneDrive": "C:\\Users\\Someone"},
        "home path": {"HOMEDRIVE": "E:", "HOMEPATH": "\\Home\\Someone", "USERNAME": "Someone"},
        "no home": {"USERNAME": "Someone"},
    }
    paths = ["~", "~\\Music", "~/Music", "~Someone\\x", "~Other\\x", "~Other", "x~\\y", "%AEQ_FOLDER%\\a",
             "%aeq_folder%", "%AEQ_EMPTY%x", "%AEQ_NONE%\\a", "%%AEQ_FOLDER%%", "100%", "%a", "$AEQ_FOLDER\\b",
             "${AEQ_FOLDER}\\c", "${AEQ_FOLDER", "$$x", "$", "'%AEQ_FOLDER%'\\d", "'unended %AEQ_FOLDER%",
             "$AEQ-FOLDER", "${aeq_lower}", "%USERPROFILE%\\Docs", "~\\%AEQ_FOLDER%", "C:\\plain\\folder",
             "$ÄEQ", "%Ä%"]
    cfgs = [{"library": {"folders": []}}, {"library": {"folders": ["  ", ""]}},
            {"library": {"folders": [" ~\\Music ", "%AEQ_FOLDER%", "D:\\Curves", "D:\\Curves"]}},
            {"library": {}}, {}]
    out = []
    try:
        for name, env in setups.items():
            for k in names:
                os.environ.pop(k, None)
            os.environ.update(env)
            done = {"env": env, "paths": [[p, ntpath.expanduser(p), ntpath.expandvars(p)] for p in paths],
                    "usual": library._usual_folders(),
                    "asked": [[c, library._asked_for(dict(settings.DEFAULTS, **c))] for c in cfgs]}
            out.append([name, done])
    finally:
        for k, v in kept.items():
            os.environ.pop(k, None)
            if v is not None:
                os.environ[k] = v
    return out


# ---------------------------------------------------------------- _group and guess_kind
GROUP_CASES = [
    [["C:\\Fixed\\b\\Bee L.txt", 99]],
    [["C:\\Fixed\\a\\Ant L.txt", 99], ["C:\\Fixed\\b\\Bee L.txt", 99]],
    [[f"C:\\Fixed\\Mine\\GATe Wide {c}{n}.txt", 60 + n] for n in (3, 1, 5, 2, 4) for c in "RL"],
    [["C:\\Fixed\\Mine\\Lone L.txt", 40], ["C:\\Fixed\\Mine\\HD600_R.csv", 50], ["C:\\Fixed\\Mine\\HD600_L.csv", 51],
     ["C:\\Fixed\\Mine\\X (Left).txt", 40], ["C:\\Fixed\\Mine\\X (Right).txt", 40], ["C:\\Fixed\\Mine\\Foo [R].txt", 40],
     ["C:\\Fixed\\Mine\\Gate-L.txt", 40], ["C:\\Fixed\\Mine\\ L.txt", 40], ["C:\\Fixed\\Mine\\L.txt", 40],
     ["C:\\Fixed\\Mine\\Name R12.txt", 40], ["C:\\Fixed\\Mine\\Name R123.txt", 40], ["C:\\Fixed\\Mine\\Y RİGHT.txt", 40],
     ["C:\\Fixed\\Mine\\Y left 07.tsv", 40], ["C:\\Fixed\\Mine\\Zed  _ L 1.frd", 40]],
    [["C:\\Fixed\\Case\\X L.txt", 40], ["c:\\fixed\\CASE\\X R.txt", 41], ["C:\\Fixed\\Case\\x l.TXT", 42]],
    [[FIXED + "\\Targets\\Harman L.txt", 40], [FIXED + "\\Targets\\Sub\\Thing.txt", 40],
     [FIXED + "\\Measurements\\Harman IE.txt", 40], [FIXED + "\\Measurements\\Inner\\Diffuse field.txt", 40],
     [FIXED + "\\TARGETS\\Upper.txt", 40], [FIXED + "\\Targets2\\Beside.txt", 40]],
    [["C:\\Fixed\\x\\TARGETS\\a\\b\\T.txt", 40], ["C:\\Fixed\\x\\Target\\a\\b\\c\\U.txt", 40],
     ["C:\\Fixed\\targetſ\\V.txt", 40], ["C:\\Fixed\\x\\Targetz\\W.txt", 40], ["C:\\Fixed\\x\\Harman\\X.txt", 40],
     ["C:\\Fixed\\x\\My tgt.txt", 40], ["C:\\Fixed\\x\\ISO 11904.txt", 40], ["C:\\Fixed\\x\\JM-1 L.txt", 40],
     ["C:\\Fixed\\x\\DF.txt", 40], ["C:\\Fixed\\x\\dfx.txt", 40], ["C:\\Fixed\\x\\İSE.txt", 40]],
    [["C:\\Fixed\\Ünï\\Ölçü L.txt", 40], ["C:\\Fixed\\İ\\İ L.txt", 40], ["C:\\Fixed\\ẞ\\ß.txt", 40],
     ["C:\\Fixed\\Σ\\ΑΣ.txt", 40], ["C:\\Fixed\\Ⅻ\\ⅻ R.txt", 40], ["C:\\Fixed\\𝔸\\😀 L.txt", 40]],
    [["C:\\Fixed\\one\\Same.txt", 40], ["C:\\Fixed\\two\\Same.txt", 40], ["C:\\Fixed\\One\\same R.txt", 40],
     ["C:/Fixed/Slash/A L.txt", 40], ["C:/Fixed/Slash/A R.txt", 40], ["C:\\Fixed\\dots\\.\\B.txt", 40],
     ["C:\\Fixed\\up\\..\\C.txt", 40], ["\\\\server\\share\\D L.txt", 40], ["C:\\E.txt", 40]],
]


def record_groups(library):
    """_group of each case with the app's folders at FIXED (paths.TARGET_DIR, MEAS_DIR and IN_APP set for the call)."""
    p, kept = library.paths, (library.paths.TARGET_DIR, library.paths.MEAS_DIR, list(library.IN_APP))
    try:
        p.TARGET_DIR, p.MEAS_DIR = FIXED + "\\Targets", FIXED + "\\Measurements"
        library.IN_APP[:] = [os.path.normcase(p.TARGET_DIR), os.path.normcase(p.MEAS_DIR)]
        out = []
        for case in GROUP_CASES:
            groups = library._group([(path, {"points": n}) for path, n in case])
            kinds = [[path, library.guess_kind(path)] for path, _n in case]
            out.append({"files": case, "groups": groups, "kinds": kinds})
        return out
    finally:
        p.TARGET_DIR, p.MEAS_DIR = kept[0], kept[1]
        library.IN_APP[:] = kept[2]


# ---------------------------------------------------------------- the made folder tree
def tree_spec(app):
    """[[path under the copy's folder, what goes in it]]: {"text"} (UTF-8), {"utf16"} (with its mark), {"sample"} (a
    file of the samples), {"big"} (a head, then a line again and again)."""
    spec = []
    for folder, _dirs, files in os.walk(app.samples):
        for f in files:
            rel = os.path.relpath(os.path.join(folder, f), app.samples)
            spec.append([os.path.join("samples", rel), {"sample": rel}])
    target = os.path.join("targets", "Diffuse field 5128 -1dB per octave (AutoEq).csv")
    spec.append([os.path.join("Targets", os.path.basename(target)), {"sample": target}])
    device = os.path.join(app.samples, "measurements", "Truthear GATe - B&K 5128, 10 seatings")
    for f in sorted(os.listdir(device)):
        spec.append([os.path.join("Measurements", f), {"sample": os.path.relpath(os.path.join(device, f), app.samples)}])
    c = curve()
    made = {
        "mine\\My Own.txt": c, "mine\\GATe Wide L1.txt": c, "mine\\GATe Wide R1.txt": c, "mine\\GATe Wide L2.txt": c,
        "mine\\GATe Wide R2.txt": curve(70), "mine\\Lone L.txt": c, "mine\\HD600_R.csv": curve(sep=","),
        "mine\\HD600_L.csv": curve(sep=","), "mine\\Harman IE 2019.txt": c, "mine\\targets\\Flat.txt": c,
        "mine\\Target\\a\\b\\Deep.txt": c, "mine\\Target\\a\\b\\c\\Deeper.txt": c, "mine\\UPPER.TXT": c,
        "mine\\curve.frd": c, "mine\\curve.tsv": c, "mine\\notes.json": c, "mine\\31 rows.txt": curve(31, step=1.25),
        "mine\\falling.txt": "".join(reversed(c.splitlines(True))), "mine\\A NUL first.txt": "\0" + c,
        "mine\\A NUL later.txt": c + "\0", "mine\\Decimal comma.txt": "".join(
            f"{20 * 1.1 ** i:.2f};{80 + i % 5},5\n".replace(".", ",") for i in range(80)),
        "mine\\node_modules\\x.txt": c, "mine\\.git\\x.txt": c, "mine\\.hidden\\x.txt": c, "mine\\Cache\\x.txt": c,
        "mine\\AppData\\x.txt": c, "mine\\TEMP\\x.txt": c, "mine\\Program Files\\x.txt": c, "mine\\Windows\\x.txt": c,
        "mine\\Another AutoEQ Studio\\downloads\\Site\\Other Copy.txt": c,
        "mine\\Another AutoEQ Studio\\app\\eq\\databases.py": "# the app's databases\n",
        "mine\\Old Local\\Downloads\\Site\\Local Copy.txt": c, "mine\\Old Local\\app\\databases.py": "# AutoEQ Local\n",
        "mine\\Plain\\downloads\\Kept.txt": c, "downloads\\Some site\\Downloaded One.txt": c,
        "Saved EQs\\x.txt": c, "output\\x.txt": c, "runtime\\x.txt": c, "releases\\x.txt": c, "presets\\x.txt": c,
        ".venv\\x.txt": c, "Targets\\More\\Extra.csv": curve(sep=","), "Measurements\\Sub\\Inner L.txt": c,
        "Measurements\\Sub\\Inner R.txt": c,
    }
    deep = "mine\\" + "\\".join(f"d{i}" for i in range(2, 17))
    made[deep + "\\Sixteen deep.txt"] = c
    made[deep + "\\d17\\Seventeen deep.txt"] = c
    for rel, text in made.items():
        spec.append([rel, {"text": text}])
    spec.append(["mine\\UTF-16.txt", {"utf16": c}])
    spec.append(["mine\\Big.txt", {"big": {"head": c, "line": "* a comment line to make the file large\n",
                                           "times": 3_000_000 // 40}}])
    spec.sort(key=lambda e: e[0].lower())
    for k, e in enumerate(spec):
        e.append(FIRST_NS + k * NS_STEP)
    return spec


JUNCTIONS = [["mine\\loop", "mine"], ["mine\\out", "samples"]]


def build_tree(app, spec):
    """The spec's files in the copy's folder, each with its time; then the junctions."""
    import _winapi
    for rel, what, ns in spec:
        path = os.path.join(app.top, rel)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        if "sample" in what:
            src = os.path.join(app.samples, what["sample"])
            if os.path.normcase(src) != os.path.normcase(path):  # (the samples themselves are in place)
                shutil.copyfile(src, path)
        elif "utf16" in what:
            with open(path, "wb") as fh:
                fh.write(what["utf16"].encode("utf-16"))
        else:
            text = what["text"] if "text" in what else what["big"]["head"] + what["big"]["line"] * what["big"]["times"]
            with open(path, "w", encoding="utf-8", newline="") as fh:
                fh.write(text)
        os.utime(path, ns=(ns, ns))
    for link, to in JUNCTIONS:
        _winapi.CreateJunction(os.path.join(app.top, to), os.path.join(app.top, link))


def unbuild_junctions(app):
    for link, _to in JUNCTIONS:
        path = os.path.join(app.top, link)
        if os.path.lexists(path):
            os.rmdir(path)  # (the link only: the folder it points to stays)


def placed(text, top):
    return text.replace(top, "{TOP}")


def record_tree(library, app):
    spec = tree_spec(app)
    build_tree(app, spec)
    try:
        library._state["scanning"] = True
        library._scan([app.top])
        st = library.status(with_items=True)
        with open(library.CACHE_PATH, encoding="utf-8") as fh:
            cache = fh.read()
        low = json.dumps(os.path.normcase(app.top))[1:-1]
        items = [{k: (placed(v, app.top) if k == "folder" else [placed(f, app.top) for f in v] if k == "files" else v)
                  for k, v in g.items() if k != "id"} for g in st["items"]]
        skip = sorted(placed(p, os.path.normcase(app.top)).replace("{TOP}", "{top}") for p in library.SKIP_PATHS)
        return {"spec": spec, "junctions": JUNCTIONS, "seen": st["seen"], "found": st["found"], "cloud": st["cloud"],
                "error": st["error"], "items": items, "cache": cache.replace(low, "{top}"), "skip": skip}
    finally:
        unbuild_junctions(app)


# ---------------------------------------------------------------- Find…'s drawing
def fake_paths(value, real):
    """value with each real place (longest first) made its made-up one."""
    if isinstance(value, str):
        for r, fake in real:
            if value.lower().startswith(r.lower()):
                return fake + value[len(r):]
        return value
    if isinstance(value, list):
        return [fake_paths(v, real) for v in value]
    if isinstance(value, dict):
        return {k: fake_paths(v, real) for k, v in value.items()}
    return value


def find_data(app, library, service, settings, databases, rigs):
    """The page's state for Find…: the files in the app with their rigs, This PC's rows with theirs, the online rows
    with theirs, and the page's meta; every path made a made-up one."""
    from ui.search_combo import natural_key
    targets = os.path.join(app.top, "Targets")
    meas = os.path.join(app.top, "Measurements")
    for d in ("More", "Sub"):  # (the tree's own: not this part's)
        shutil.rmtree(os.path.join(targets, d), ignore_errors=True)
        shutil.rmtree(os.path.join(meas, d), ignore_errors=True)
    for name, text in {"Harman IE 2019.txt": curve(), "My IEM target 2.csv": curve(sep=","),
                       "My IEM target 10.csv": curve(sep=","), "Flat.txt": curve(db=lambda i: 0),
                       "HMS II.3 AutoEq in-ear (AutoEq).csv": curve(sep=",")}.items():
        with open(os.path.join(targets, name), "w", encoding="utf-8") as fh:
            fh.write(text)
    for name in ("Moondrop Aria L.txt", "Moondrop Aria R.txt", "Odd one (Super) L.txt", "Earbud thing.txt"):
        with open(os.path.join(meas, name), "w", encoding="utf-8") as fh:
            fh.write(curve())
    seatings = sorted(n for n in os.listdir(meas) if n.startswith("Truthear"))
    cfg = settings.load()
    cfg["files"]["active_target"] = "Harman IE 2019.txt"
    cfg["files"]["excluded"] = seatings[2:] + ["Moondrop Aria L.txt", "Moondrop Aria R.txt"]
    inputs = service.call("/api/settings", {"settings": cfg})["inputs"]
    # This PC: folders of curves under the home and under the copy
    home = os.path.expanduser("~")
    pc_home = os.path.join(home, "Documents", "Curves")
    pc_top = os.path.join(app.top, "pcset")
    made = {os.path.join(pc_home, "Truthear Gate L.txt"): curve(), os.path.join(pc_home, "Truthear Gate R.txt"): curve(),
            os.path.join(pc_home, "Apple EarPods (5128).txt"): curve(),
            os.path.join(pc_home, "targets", "Harman AE OE 2018.txt"): curve(),
            os.path.join(pc_top, "GATe Wide.txt"): curve(), os.path.join(pc_top, "Earbud One.txt"): curve(),
            os.path.join(pc_top, "My HP target.csv"): curve(sep=","),
            os.path.join(pc_top, "Truthear Gate (Hangout 711) L.txt"): curve()}
    for path, text in made.items():
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as fh:
            fh.write(text)
    library._state["scanning"] = True
    library._scan([pc_home, pc_top])
    lib_items = service.call("/api/library", {"items": True})["items"]
    meta_all = service.call("/api/state", {})
    with open(databases.CACHE_PATH, encoding="utf-8") as fh:
        lists = json.load(fh)
    known = {s["url"]: s for s in databases.SITES}
    databases.refresh_now([known[u] for u in lists if u in known], force=False)
    meta = {k: meta_all[k] for k in ("rigs", "rig_notes", "unit_convs", "database_sites", "downloads_dir", "home")}
    db = service.call("/api/db", {"items": True})["items"]
    real = sorted([(app.top, FAKE_TOP), (home, FAKE_HOME)], key=lambda p: -len(p[0]))
    lib_items, meta = fake_paths(lib_items, real), fake_paths(meta, real)
    for g in lib_items:  # (each id as library._group makes it, of the made-up folder: the same at every recording)
        g["id"] = hashlib.sha1(f"{os.path.normcase(g['folder'])}|{g['name']}|{g['kind']}".encode()).hexdigest()[:12]
    dl = meta["downloads_dir"]
    site = next(s for s in meta["database_sites"] if s["short"] and s["form"])
    # (made-up rows of This PC: 45 for the limit, one in a database's downloads folder, one in a folder whose name only
    # starts as the downloads folder's, a target)
    lib_items += [{"id": f"pc{i}", "kind": "measurement", "name": f"Zz stand-in {i}", "folder": "C:\\Stand-in\\Curves",
                   "files": [f"Zz stand-in {i}.txt"], "rig": "", "in_app": False} for i in range(45)]
    lib_items += [
        {"id": "pcdl", "kind": "measurement", "name": "Downloaded Gate", "folder": dl + "\\" + site["folder"],
         "files": ["a L.txt", "a R.txt"], "rig": "711?", "in_app": False},
        {"id": "pcold", "kind": "target", "name": "Old download target", "folder": dl + "-old\\" + site["folder"],
         "files": ["t.txt"], "rig": "", "in_app": False},
        {"id": "pcin", "kind": "measurement", "name": "In the app already", "folder": FAKE_TOP + "\\Measurements",
         "files": ["x.txt"], "rig": "", "in_app": True},
        {"id": "pcmixed", "kind": "measurement", "name": "Gate mixed", "folder": FAKE_HOME + "\\Music",
         "files": ["m L.txt", "m R.txt"], "rig": "mixed", "in_app": False},
    ]
    # (made-up online rows: 200 for the limits, nameless ones, list-only ones, of databases with their own conversions
    # and rig notes, targets)
    db += [[f"fake{i}", "m", f"Fakeone {i}", "Sub", "Site", None, "" if i % 3 else "5128", "iem" if i % 2 else ""]
           for i in range(200)]
    db += [["noname1", "m", "", "Nobody", "Site", None, "", ""], ["noname2", "m", "  ", "Nobody", "Site", None, "", ""],
           ["link1", "m", "Linked Gate", "Brand", "Site", "https://site.example/?share=Linked_Gate", "711?", "iem"],
           ["tgt1", "t", "Gate target", "Reference", "Site", None, "5128", ""]]
    for n, key in enumerate(list(meta["unit_convs"])[:3] + list(meta["rig_notes"])[:3]):
        site_name, _, sub = key.partition("|")
        rig = ["5128", "711?", "", "43AG", "HMS?", "mixed"][n % 6]
        db.append([f"conv{n}", "m", f"Conv Gate {n}", sub or "Brand", site_name, None, rig, "iem"])
    db = sorted(db, key=lambda it: (not str(it[2]).strip(), natural_key(it[2]), str(it[3]).casefold()))
    return {"inputs": inputs, "library": lib_items, "online": db, "meta": meta, "cfg_files": cfg["files"]}


def page_groups(inputs):
    """The page's measurements as devices (eq_page_files.show_inputs' groups)."""
    from eq import inputs as eq_inputs
    from ui.search_combo import natural_key
    groups = {}
    for m in sorted(inputs["measurements"], key=lambda m: natural_key(m["name"])):
        groups.setdefault(eq_inputs.device_name([m["name"]]), []).append(m)
    return dict(sorted(groups.items(), key=lambda kv: natural_key(kv[0])))


def picker_stub(picker, page, meta, holder):
    """A stand-in of Find…'s window: picker.Picker's own drawing on real widgets that are never shown."""
    from PySide6.QtWidgets import QCheckBox, QLabel, QLineEdit, QPushButton
    from ui.eq_page_parts import NameCombo

    class Stub:
        pass
    for name in ("render", "_render_filters", "app_rows", "pc_rows", "db_rows", "rig_of", "fits", "failed_filters",
                 "passes", "app_rig", "target_rig", "devices", "device_rig", "site_of_folder", "short_path",
                 "want_kind", "_make_more", "finish_list", "_add_note", "_add_row", "_add_file_row", "_add_row_widget",
                 "_more_room", "_rig_tag", "_fill_more", "request_body"):
        setattr(Stub, name, getattr(picker.Picker, name))
    Stub._mark_use = lambda self: None  # (the accent: the page's)
    s = Stub()
    s.page, s.meta = page, meta
    s.q, s.anykind = QLineEdit(holder), QCheckBox("Targets and measurements", holder)
    s.src_by_key = {key: QPushButton(name, holder) for key, name in picker.SOURCES}
    s.filter_lines = types.SimpleNamespace(invalidate=lambda: None)
    s.f_rig, s.f_form, s.f_site = NameCombo(holder), NameCombo(holder), NameCombo(holder)
    s.f_sure, s.f_dl = QCheckBox("Known rig", holder), QCheckBox("Available to download", holder)
    s.f_clear, s.status = QPushButton("Clear filters", holder), QLabel(holder)
    s.list = picker.FoundList(holder)
    s._more = types.SimpleNamespace(stop=lambda: None, start=lambda: None)
    s._pending, s._fails, s._tr, s._more_w = [], {}, "", None
    return s


def read_list(s, picture_wait):
    """Each line of Find…'s list as the window shows it."""
    from PySide6.QtCore import Qt
    from PySide6.QtGui import QFont
    from PySide6.QtWidgets import QCheckBox, QLabel, QPushButton
    from ui.eq_page_parts import Elided
    from ui.picker import MoreButton
    out = []
    for i in range(s.list.count()):
        it = s.list.item(i)
        r = it.data(Qt.UserRole)
        w = s.list.itemWidget(it)
        if r:
            name, sub = w.findChildren(Elided)
            assert name.objectName() == "findRowName"
            assert name.toolTip() == picture_wait.plain_tip(r["name"]) and sub.toolTip() == picture_wait.plain_tip(r["sub"])
            rest = [lab for lab in w.findChildren(QLabel) if not isinstance(lab, Elided)]
            tag = next(lab for lab in rest if lab.property("role") == "chip")
            other = mark = None
            for lab in rest:
                if lab is tag:
                    continue
                if lab.objectName() == "findMark":
                    mark = ["download", lab.toolTip(), lab.accessibleName()]
                elif lab.text() == "trace from website ↗":
                    mark = ["trace", lab.text(), lab.toolTip()]
                else:
                    other = [lab.text(), lab.toolTip()]
            buttons = [b for b in w.findChildren(QPushButton)]
            eye = next(b for b in buttons if b.text() in ("Preview", "Hide"))
            use = next(b for b in buttons if b.objectName() == "findUse")
            more = next((b for b in buttons if isinstance(b, MoreButton)), None)
            out.append(["row", {
                "key": r["key"], "src": r["src"], "id": r.get("id"), "body": s.request_body(r),
                "title": name.text(), "name": r["name"], "sub": sub.text(), "sub_tip": r["sub"],
                "tag": [tag.text(), tag.toolTip()], "other": other, "mark": mark,
                "preview": None if eye.isHidden() else [eye.text(), eye.toolTip()], "use_on": use.isEnabled(),
                "more": None if more is None else [more.accessibleName(), more.toolTip(),
                                                   [a.text() or "|" for a in more.menu().actions()]]}])
        elif w is not None:
            cb = w.findChild(QCheckBox)
            more = w.findChild(MoreButton)
            out.append(["file", {"name": cb.text(), "included": cb.isChecked(), "tip": cb.toolTip(),
                                 "more": [more.accessibleName(), [a.text() or "|" for a in more.menu().actions()]]}])
        else:
            heading = it.font().weight() == QFont.Weight.DemiBold
            out.append(["heading" if heading else "note", it.text()])
    return out


def record_find(app, library, service, settings, databases, rigs, picker, picture_wait):
    from PySide6.QtWidgets import QApplication, QWidget
    data = find_data(app, library, service, settings, databases, rigs)
    qapp = QApplication.instance() or QApplication(["record_library_fixtures"])
    holder = QWidget()  # (never shown: the widgets' parent, so none of them is a window)
    page = types.SimpleNamespace(inputs=data["inputs"], groups=page_groups(data["inputs"]), previews=set(),
                                 S={"files": data["cfg_files"]})
    page.has_preview = lambda key: key in page.previews
    s = picker_stub(picker, page, data["meta"], holder)
    online = {"items": data["online"], "loading": False}
    lib = {"items": json.loads(json.dumps(data["library"])), "scanning": False}  # (the drawing adds to its rows)
    empty_inputs = {"targets": [], "active_target": "", "measurements": [], "device": "", "rigs": {}}
    first_db = next(r for r in data["online"] if r[2].startswith("Truthear"))
    busy_key = f"db:{first_db[4]}|{first_db[2]}|{first_db[3]}"
    device = next(iter(page.groups))
    some_site = next(r[4] for r in data["online"] if r[2].startswith("Truthear"))
    m, t = "measurement", "target"
    cases = [
        {"kind": m}, {"kind": m, "words": "gate"}, {"kind": m, "words": "gate", "tab": "app"},
        {"kind": m, "words": "gate", "tab": "pc"}, {"kind": m, "words": "gate", "tab": "db"},
        {"kind": m, "words": "Truthear  GATE"}, {"kind": m, "filters": {"rig": "5128"}},
        {"kind": m, "filters": {"rig": "fits"}}, {"kind": m, "filters": {"rig": "fits"}, "active": "Flat.txt"},
        {"kind": m, "active": "Flat.txt"}, {"kind": m, "filters": {"rig": "-"}}, {"kind": m, "filters": {"rig": "mixed"}},
        {"kind": m, "filters": {"rig": "43AG"}, "words": "gate"}, {"kind": m, "filters": {"form": "iem"}},
        {"kind": m, "filters": {"form": "-"}}, {"kind": m, "filters": {"form": "earbud"}, "words": "e"},
        {"kind": m, "filters": {"site": some_site}}, {"kind": m, "filters": {"site": some_site}, "tab": "app"},
        {"kind": m, "filters": {"site": some_site}, "tab": "pc"}, {"kind": m, "filters": {"site": some_site}, "tab": "db"},
        {"kind": m, "filters": {"site": "No such database"}}, {"kind": m, "filters": {"sure": True}},
        {"kind": m, "filters": {"dl": True}}, {"kind": m, "filters": {"sure": True, "dl": True}, "words": "gate"},
        {"kind": m, "filters": {"rig": "5128", "form": "hp"}}, {"kind": m, "filters": {"rig": "5128", "site": some_site},
                                                              "words": "gate"},
        {"kind": m, "anykind": True, "words": "harman"}, {"kind": t, "anykind": True, "words": "gate"},
        {"kind": t}, {"kind": t, "words": "harman"}, {"kind": t, "tab": "pc"}, {"kind": t, "tab": "db"},
        {"kind": t, "tab": "app"}, {"kind": t, "filters": {"form": "iem"}}, {"kind": t, "filters": {"rig": "fits"}},
        {"kind": m, "expanded": [device], "previews": ["app:m:" + device, busy_key], "busy": busy_key,
         "words": "truthear"},
        {"kind": m, "words": "zzzz", "loading": True}, {"kind": m, "words": "zzzz"},
        {"kind": m, "loading": True, "scanning": True, "offline": False, "words": "gate"},
        {"kind": m, "empty": True}, {"kind": m, "empty": True, "loading": True},
        {"kind": t, "empty": True, "scanning": True, "offline": False},
        {"kind": m, "words": "fakeone"}, {"kind": m, "words": "fakeone", "tab": "db"},
        {"kind": m, "words": "fakeone 1"}, {"kind": m, "words": "zz stand-in"},
        {"kind": m, "words": "zz stand-in", "tab": "pc"}, {"kind": m, "words": "nobody"},
        {"kind": m, "words": "conv"}, {"kind": m, "words": "conv", "filters": {"rig": "fits"}},
        {"kind": m, "words": "downloaded"}, {"kind": t, "words": "old download", "anykind": True},
        {"kind": m, "words": "gate mixed"}, {"kind": m, "words": "linked"}, {"kind": m, "words": "1 sub"},
        {"kind": m, "words": "ünï"},
    ]
    real_net = picker.net
    out = []
    try:
        for case in cases:
            kind = case["kind"]
            inputs = dict(empty_inputs if case.get("empty") else data["inputs"])
            if case.get("active"):
                inputs["active_target"] = case["active"]
            page.inputs, page.groups = inputs, page_groups(inputs)
            page.previews = set(case.get("previews", []))
            s.kind = kind
            s.src = "" if case.get("tab", "all") == "all" else case["tab"]
            f = dict(picker.ANY, **case.get("filters", {}))
            s.filters = {t: dict(picker.ANY), m: dict(picker.ANY)}
            s.filters[kind] = f
            s.expanded = set(case.get("expanded", []))
            s.busy = case.get("busy")
            s.db = {"items": [] if case.get("empty") else online["items"], "loading": bool(case.get("loading"))}
            s.lib = {"items": [] if case.get("empty") else lib["items"], "scanning": bool(case.get("scanning"))}
            s.q.setText(case.get("words", ""))
            s.anykind.setChecked(bool(case.get("anykind")))
            offline = case.get("offline", True)
            picker.net = types.SimpleNamespace(offline=lambda o=offline: o)
            s._view = None
            s.render()
            s.finish_list()
            boxes = [[[[b.itemText(i), b.itemData(i)] for i in range(b.count())], b.currentIndex()]
                     for b in (s.f_rig, s.f_form, s.f_site)]
            ask = {"kind": kind, "tab": case.get("tab", "all"), "words": case.get("words", ""), "filters": f,
                   "any_kind": bool(case.get("anykind")), "expanded": case.get("expanded", []),
                   "previews": case.get("previews", []), "busy": case.get("busy")}
            out.append({
                "ask": ask, "active": inputs["active_target"], "empty": bool(case.get("empty")),
                "loading": bool(case.get("loading")), "scanning": bool(case.get("scanning")), "offline": offline,
                "lines": read_list(s, picture_wait), "boxes": boxes, "sure": s.f_sure.isChecked(),
                "dl": s.f_dl.isChecked(), "clear": s.f_clear.isEnabled(),
                "tabs": [[key, s.src_by_key[key].text()] for key, _name in picker.SOURCES],
                "status": [s.status.text(), not s.status.isHidden()]})
    finally:
        picker.net = real_net
        holder.deleteLater()
        qapp.processEvents()
    del data["cfg_files"]
    data["cases"] = out
    return data


def main():
    if sys.argv[1:]:
        raise SystemExit(__doc__)
    kept_platform = os.environ.get("QT_QPA_PLATFORM")
    os.environ["QT_QPA_PLATFORM"] = "offscreen"  # (no window on the screen; the widgets are never shown anyway)
    try:
        with app_copy() as app:
            from eq import databases, library, rigs, service, settings
            from ui import picker, picture_wait
            from_copy(app, databases, library, rigs, service, settings, picker, picture_wait)
            # (the caches as JSON's text: Python's json writes NaN and Infinity as words, which a fixture can't hold)
            lib = {
                "sniff": [[name, text, library.sniff_text(text)] for name, text in sniff_cases().items()],
                "good_cache": [[json.dumps(c), json.dumps(library._good_cache(c))] for c in CACHE_FORMS],
                "vars": record_vars(library),
                "groups": record_groups(library),
                "tree": record_tree(library, app),
            }
            found = record_find(app, library, service, settings, databases, rigs, picker, picture_wait)
            write_fixture(LIB_OUT, lib)
            write_fixture(FIND_OUT, found)
    finally:
        if kept_platform is None:
            os.environ.pop("QT_QPA_PLATFORM", None)
        else:
            os.environ["QT_QPA_PLATFORM"] = kept_platform


if __name__ == "__main__":
    main()
