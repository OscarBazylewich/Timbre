"""What every fixture recorder (rust/tools/record_<crate>_fixtures.py) shares: the app it records, a temporary copy of
that app to run in, the form of the numbers and the one way a fixture is written.

    from fixtures_common import app_copy, from_copy, num, nums, write_fixture

    with app_copy() as app:           # this process now works in a copy of python-final's app
        from eq import engines         # the copy's own modules
        from_copy(app, engines)        # stops when one came from anywhere else
        ...
        write_fixture(OUT, data)       # written to OUT.tmp, then put in OUT's place

- The app recorded is always the tag python-final (d8313c9), the last all-Python version, taken from git: its app\\,
  samples\\ and tests\\ (app.source), never this folder's app\\, which may have changed since (inventory 8, TS-D03).
- The copy is app_copy.py's, made from python-final, with the tests' small database lists (tests\\fixtures\\db) in
  place of the lists this PC downloaded, so a fixture never depends on this PC (TS-D02), and the app offline. As the
  tests' session does (tests\\helpers\\session.py), every place of yours and Windows' that the app would use has a
  stand-in inside the copy's folder (stand_ins()): the home with its Documents, Downloads and AppData, TEMP, EQ
  Switcher's settings and Equalizer APO's folders, the config folder holding the tests' stand-in files. Without them
  the copy would use the Equalizer APO folder the registry names, where the switcher's savers write config.txt. A
  guard in the recorder and its worker processes refuses registry writes (guard()); processes the app starts itself
  (its fitting workers) get the stand-ins through their variables, as in the tests. So the copy changes nothing of
  yours (files, settings, Equalizer APO, the registry) and reads none of your folders. What only Windows answers
  (other registry keys, the sound devices) is still read: a recorder that records it gives it a stand-in of its own,
  as the tests do. The copy and python-final's files go to the Recycle Bin at the end.
- A recorder's worker process (multiprocessing) works in the parent's copy through worker_copy().
- A fixture is written only while the copy is in use, and only when no module of the app was imported from anywhere
  but the copy and the guard refused nothing (faults()). Numbers keep 7 places (the Rust checks allow 1e-6); NaN and
  the infinities are written as the words "NaN", "Infinity" and "-Infinity", as JSON has no such numbers (TS-D01).
- Fixed inputs (TS-D02): the samples by name (app.samples), the tests' lists, seeded random numbers
  (random.Random(n) in each recorder) and fixed_clock() for files that store times.
- A recorder's own checks (--self-test) print through Checks; this kit's: fixtures_common.py --self-test.
"""
import ast
import contextlib
import importlib.util
import io
import json
import os
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
TAG, TAG_COMMIT = "python-final", "d8313c9"
PLACES = 7
# (a time the app's own clock can't give by chance: 2026-12-19 12:00:00 UTC)
FIXED_TIME = 1797681600.0
NO_WINDOW = getattr(subprocess, "CREATE_NO_WINDOW", 0)
# (the kit's own programs, git and PowerShell, run with the variables the recorder started with, never the copy's
# stand-ins: git would read its settings from the stand-in home, PowerShell write into the folder it sends away)
STARTED_ENV = dict(os.environ)
# (registry rights that change something: set a value, make a key or a link, delete, change permissions or owner; as
# tests\helpers\guard.py has them)
REG_WRITE = 0x0002 | 0x0004 | 0x0020 | 0x00010000 | 0x00040000 | 0x00080000
REGISTRY_WRITES = {"winreg.CreateKey", "winreg.DeleteKey", "winreg.DeleteValue", "winreg.SetValue", "winreg.SaveKey",
                   "winreg.LoadKey"}


class Copy:
    """The copy in use: base (its temporary folder), top (the copy itself: app, samples, data …), source
    (python-final's app, samples and tests, as git has them). A recorder's worker process gets its own from
    worker_copy(), with tool None."""

    def __init__(self, base, top, source, tool=None):
        self.base, self.top, self.source, self.tool = base, top, source, tool
        self.samples = os.path.join(top, "samples")


_in_use = []  # (the copy while app_copy()'s block runs)
_blocked = []  # (what the guard refused in this process, in plain words)
_guarded = []  # (the guard is on in this process)


def num(x, places=PLACES):
    """A number for a fixture: NaN and the infinities as their words, others rounded to `places` (None: as they are)."""
    if x is None:
        return None
    x = float(x)
    if x != x:
        return "NaN"
    if x in (float("inf"), float("-inf")):
        return "Infinity" if x > 0 else "-Infinity"
    return round(x, places) if places is not None else x


def nums(xs, places=PLACES):
    return [num(x, places) for x in xs]


def _git(*args):
    try:
        return subprocess.run(["git", "-C", ROOT, *args], capture_output=True, check=True, env=STARTED_ENV,
                              creationflags=NO_WINDOW).stdout
    except (OSError, subprocess.CalledProcessError) as e:
        said = getattr(e, "stderr", b"") or b""
        raise SystemExit(f"git {' '.join(args)} failed ({said.decode(errors='replace').strip() or e}): nothing "
                         "recorded") from None


def python_final():
    """A temporary folder holding python-final's app, samples and tests, exactly as git has them (git keeps every
    file as it is: .gitattributes' "* -text"). Stops when the tag isn't the commit the plan names."""
    commit = _git("rev-parse", "--verify", TAG + "^{commit}").decode().strip()
    if not commit.startswith(TAG_COMMIT):
        raise SystemExit(f"the tag {TAG} is {commit}, not {TAG_COMMIT}: nothing recorded")
    files = _git("archive", "--format=tar", TAG, "app", "samples", "tests")
    folder = tempfile.mkdtemp(prefix="aeqstudio-python-final-")
    try:
        with tarfile.open(fileobj=io.BytesIO(files)) as tar:
            tar.extractall(folder, filter="data")
    except BaseException:
        recycle(folder)
        raise
    return folder


def _load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def stand_ins(base):
    """{variable: value} that keep a copy in `base` away from your places and Windows' (None: the variable taken
    away), as tests\\helpers\\session.py sets them for the tests, all inside base: the home (Documents, Downloads,
    AppData), TEMP, EQ Switcher's settings (never there) and Equalizer APO's install and config folders."""
    home, apo, tmp = os.path.join(base, "home"), os.path.join(base, "apo"), os.path.join(base, "tmp")
    return {"USERPROFILE": home, "HOME": home, "APPDATA": os.path.join(home, "AppData", "Roaming"),
            "LOCALAPPDATA": os.path.join(home, "AppData", "Local"), "TEMP": tmp, "TMP": tmp,
            "OneDrive": None, "OneDriveConsumer": None, "OneDriveCommercial": None,  # (the app looks in OneDrive too)
            "AUTOEQSTUDIO_DOCUMENTS": os.path.join(home, "Documents"),
            "AUTOEQSTUDIO_DOWNLOADS": os.path.join(home, "Downloads"),
            "AUTOEQSTUDIO_APO_CONFIG": os.path.join(apo, "config"), "AUTOEQSTUDIO_APO_INSTALL": apo,
            "AUTOEQSTUDIO_OLD_SETTINGS": os.path.join(base, "old", "settings.json")}


def _make_stand_ins(base, source):
    """The stand-in folders in base. Equalizer APO's config folder holds the tests' stand-in files, byte for byte
    (tests\\helpers\\apo.py's fake_apo: config.txt, EarPods.txt and Samson.txt), as the Rust test kit's session does,
    so a recording starts from the files the Rust tests start from."""
    places = stand_ins(base)
    for sub in ("Downloads", "Documents", "Desktop", "Music"):
        os.makedirs(os.path.join(places["USERPROFILE"], sub))
    for name in ("APPDATA", "LOCALAPPDATA", "TEMP"):
        os.makedirs(places[name])
    os.makedirs(os.path.dirname(places["AUTOEQSTUDIO_OLD_SETTINGS"]))
    _load("apo_of_python_final", os.path.join(source, "tests", "helpers", "apo.py")).fake_apo(base)
    return places


def _set_env(values):
    for k, v in values.items():
        if v is None:
            os.environ.pop(k, None)
        else:
            os.environ[k] = v


def _guard_hook(event, args):
    if event in REGISTRY_WRITES or (event == "winreg.OpenKey" and len(args) > 2 and isinstance(args[2], int)
                                    and args[2] & REG_WRITE):
        why = f"a registry write ({event})"
        _blocked.append(why)
        raise PermissionError(f"fixture kit: {why} refused: a recorder never changes the registry")


def guard():
    """The guard, once per process (an audit hook, which stays for the process's life): a registry write (a key made,
    deleted or opened for writing, a value set or deleted) raises PermissionError instead of happening, and is kept,
    so no fixture is written after it even when the app's code caught the error (faults())."""
    if not _guarded:
        sys.addaudithook(_guard_hook)
        _guarded.append(True)


@contextlib.contextmanager
def app_copy():
    """A copy of python-final's app that this process works in (app_copy.py's make_copy and use_copy): the copy's
    modules come first on sys.path, AUTOEQSTUDIO_ROOT and _DATA point into it and every other place the app uses is a
    stand-in inside its folder (stand_ins()). Call it before any of the app's modules is imported. At the end the
    variables are as they were, and the copy and python-final's files go to the Recycle Bin."""
    source = python_final()
    try:
        tool = _load("app_copy_of_python_final", os.path.join(source, "app", "tools", "app_copy.py"))
        base, top = tool.make_copy()
        put_back, temp_dir = {}, tempfile.tempdir
        try:
            cache = os.path.join(top, "data", "eq", "cache")
            for name in ("databases.json", "squigsites.json"):  # (over what make_copy took from this PC, if anything)
                shutil.copyfile(os.path.join(source, "tests", "fixtures", "db", name), os.path.join(cache, name))
            places = _make_stand_ins(base, source)
            put_back = {k: os.environ.get(k) for k in (*places, "AUTOEQSTUDIO_ROOT", "AUTOEQSTUDIO_DATA")}
            _set_env(places)
            tempfile.tempdir = places["TEMP"]  # (this process's own: Python keeps the first TEMP it found)
            guard()
            tool.use_copy(top)
            app = Copy(base, top, source, tool)
            _in_use.append(app)
            import net  # (the copy's: a recorder never goes online)
            from_copy(app, net)
            net.set_offline(True)
            yield app
        finally:
            _in_use.clear()
            _set_env(put_back)
            tempfile.tempdir = temp_dir
            os.chdir(ROOT)
            recycle(base)
    finally:
        recycle(source)


def worker_copy(base, top, source):
    """The parent's copy in a recorder's worker process (as multiprocessing's initializer, given the parent's
    app.base, app.top and app.source): the stand-ins and sys.path came with the process, and are checked here; then
    the guard is turned on and the app taken offline, as app_copy() does. A worker writes no fixture: it hands
    faults(app) back with its results."""
    app = Copy(base, top, source)
    wanted = dict(stand_ins(base), AUTOEQSTUDIO_ROOT=top)
    wrong = sorted(k for k, v in wanted.items() if os.environ.get(k) != v)
    if wrong:
        raise SystemExit(f"a worker process without the copy's places ({', '.join(wrong)}): nothing recorded")
    guard()
    import net
    from_copy(app, net)
    net.set_offline(True)
    return app


def _inside(path, folder):
    return os.path.realpath(path).startswith(os.path.realpath(folder) + os.sep)


def from_copy(app, *modules):
    """Stops the recorder when one of these modules was imported from anywhere but the copy."""
    for m in modules:
        if not _inside(m.__file__, app.top):
            raise SystemExit(f"{m.__name__} was imported from {m.__file__}, not from the copy {app.top}: nothing "
                             "recorded")


def outside_copy(app):
    """The app's modules this process imported from anywhere but the copy (python-final's files or this folder's
    app\\): [file]. app_copy.py itself is a tool, not the app."""
    apps = [os.path.join(app.source, "app"), os.path.join(ROOT, "app")]
    tool = os.path.realpath(app.tool.__file__) if app.tool else None
    return sorted(f for m in list(sys.modules.values()) if (f := getattr(m, "__file__", None))
                  and any(_inside(f, a) for a in apps) and not _inside(f, app.top) and os.path.realpath(f) != tool)


def faults(app):
    """Why no fixture may be written from this process, in plain words ([] when nothing): the app's modules imported
    from anywhere but the copy, and what the guard refused."""
    return [f"{f} imported from outside the copy" for f in outside_copy(app)] + list(_blocked)


def write_fixture(path, data, ensure_ascii=False):
    """The fixture written whole to <path>.tmp, then put in path's place (an interrupted run leaves the old one), as
    compact JSON with no bare NaN (a NaN number stops it before anything is written). Only inside app_copy()'s
    block, and only when faults() has none."""
    if not _in_use:
        raise SystemExit(f"{path}: a fixture is written only from the app's copy (app_copy()): nothing recorded")
    found = faults(_in_use[0])
    if found:
        raise SystemExit(f"{path}: {'; '.join(found)}: nothing recorded")
    text = json.dumps(data, ensure_ascii=ensure_ascii, separators=(",", ":"), allow_nan=False)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path + ".tmp", "w", encoding="utf-8", newline="\n") as fh:
        fh.write(text)
    os.replace(path + ".tmp", path)
    print(path, os.path.getsize(path) // 1024, "KB:",
          {k: len(v) for k, v in data.items() if isinstance(v, (list, dict))})


def recycle(path):
    """A folder sent to the Recycle Bin (so it can be got back), as every deletion on this PC."""
    quoted = path.replace("'", "''")  # (PowerShell's single quotes)
    ps = ("Add-Type -AssemblyName Microsoft.VisualBasic; [Microsoft.VisualBasic.FileIO.FileSystem]::DeleteDirectory("
          f"'{quoted}', 'OnlyErrorDialogs', 'SendToRecycleBin')")
    subprocess.run(["powershell", "-NoProfile", "-Command", ps], capture_output=True, env=STARTED_ENV,
                   creationflags=NO_WINDOW)
    print("went to the Recycle Bin:" if not os.path.exists(path) else "could not go to the Recycle Bin, still at:", path)


@contextlib.contextmanager
def fixed_clock(when=FIXED_TIME):
    """Inside the block the app's clock says `when`: time.time(), and time.localtime(), gmtime() and strftime()
    asked without a time (datetime's own now() is not covered)."""
    real = time.time, time.localtime, time.gmtime, time.strftime
    time.time = lambda: when
    time.localtime = lambda secs=None: real[1](when if secs is None else secs)
    time.gmtime = lambda secs=None: real[2](when if secs is None else secs)
    time.strftime = lambda fmt, t=None: real[3](fmt, real[1](when) if t is None else t)
    try:
        yield when
    finally:
        time.time, time.localtime, time.gmtime, time.strftime = real


class Checks:
    """A recorder's own checks: each printed as "ok" or "FAIL" with its name (and what was wrong); end() prints the
    total and ends the process with exit code 1 when one failed."""

    def __init__(self):
        self.failed = []

    def check(self, name, ok, wrong=None):
        print(("ok    " if ok else "FAIL  ") + name + ("" if ok or wrong is None else f" ({wrong})"), flush=True)
        if not ok:
            self.failed.append(name)

    def end(self, passed):
        print(passed if not self.failed else f"{len(self.failed)} check(s) failed.")
        sys.exit(1 if self.failed else 0)


def stops(fn, *args):
    """Whether fn(*args) stops the recorder (SystemExit)."""
    try:
        fn(*args)
    except SystemExit:
        return True
    return False


def missing_imports(folder=HERE):
    """["<file>: <tool>.<name>"] for each `from <tool> import <name>` in the tools of `folder` (anywhere in the file,
    in a function too) where <tool> is a tool of the folder without that name at its top level."""
    trees = {}
    for f in sorted(os.listdir(folder)):
        if f.endswith(".py"):
            with open(os.path.join(folder, f), encoding="utf-8") as fh:
                trees[f[:-3]] = ast.parse(fh.read(), f)

    def top_names(tree):
        names = set()
        for node in tree.body:
            if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef, ast.ClassDef)):
                names.add(node.name)
            elif isinstance(node, (ast.Assign, ast.AnnAssign)):
                for target in node.targets if isinstance(node, ast.Assign) else [node.target]:
                    names.update(n.id for n in ast.walk(target) if isinstance(n, ast.Name))
            elif isinstance(node, (ast.Import, ast.ImportFrom)):
                names.update((a.asname or a.name).split(".")[0] for a in node.names)
        return names
    return [f"{name}.py: {node.module}.{a.name}" for name, tree in trees.items() for node in ast.walk(tree)
            if isinstance(node, ast.ImportFrom) and not node.level and node.module in trees
            for a in node.names if a.name not in top_names(trees[node.module])]


def _registry_tries():
    """Registry writes that change nothing even if the guard let them through: HKCU\\Software opened for writing and
    closed again, and a value set on no key (handle 0: Windows refuses it)."""
    import winreg

    def open_for_writing():
        winreg.OpenKey(winreg.HKEY_CURRENT_USER, "Software", 0, winreg.KEY_SET_VALUE).Close()

    def set_value():
        winreg.SetValueEx(0, "aeq-fixture-kit-check", 0, winreg.REG_SZ, "x")
    return open_for_writing, set_value


def _refused(fn):
    """Whether the kit's guard refused what fn tried."""
    try:
        fn()
    except PermissionError as e:
        return str(e).startswith("fixture kit:")
    except OSError:
        return False
    return False


def _places_used(base):
    """The places the copy's app uses that aren't inside base: [name = place]."""
    import paths
    import eq.paths as eq_paths
    from eq import library
    install, config = paths.apo_folders()
    used = {"Equalizer APO's install folder": install, "Equalizer APO's config folder": config,
            "the home (~)": os.path.expanduser("~"), "TEMP": tempfile.gettempdir(),
            "APPDATA": os.environ.get("APPDATA"), "LOCALAPPDATA": os.environ.get("LOCALAPPDATA"),
            "Downloads": os.environ.get("AUTOEQSTUDIO_DOWNLOADS"), "AutoEQ Local": paths.old_app("AutoEQ Local"),
            "EQ Switcher": paths.old_app("EQ Switcher")}
    used.update({f"paths.{n}": getattr(paths, n) for n in (
        "DATA", "SETTINGS", "LOG", "DEFAULT_FILES", "ROOT", "TARGETS", "MEASUREMENTS", "SAVED_EQS", "SOURCES", "CACHE",
        "DOWNLOADS", "AUTOEQ_OUTPUT", "EQ_SWITCHER_SETTINGS")})
    used.update({f"eq.paths.{n}": getattr(eq_paths, n) for n in (
        "DATA", "SETTINGS_PATH", "CACHE", "TARGET_DIR", "MEAS_DIR", "OUTPUT_DIR", "SOURCES_PATH", "DOWNLOAD_DIR",
        "ROOT", "STUDIO_DATA")})
    used.update({f"This PC's usual folder {i}": p for i, p in enumerate(library._usual_folders())})
    return [f"{k} = {v}" for k, v in used.items() if not v or not _inside(v, base)]


def _worker_report():
    """In the self-test's worker process: the places it uses outside its copy, and whether a registry write is
    refused."""
    return {"outside": _places_used(os.path.dirname(os.environ["AUTOEQSTUDIO_ROOT"])),
            "refused": all(_refused(fn) for fn in _registry_tries())}


def self_test():
    """The kit's own checks, in a few seconds (exit code 1 when one fails):

        ".venv\\Scripts\\python.exe" rust\\tools\\fixtures_common.py --self-test
    """
    import types
    from concurrent.futures import ProcessPoolExecutor
    t = Checks()
    t.check("numbers: NaN and the infinities as words, 7 places, or as they are",
            [num(float("nan")), num(float("inf")), num(-float("inf")), num(1.23456789), num(1.23456789, None),
             num(None)] == ["NaN", "Infinity", "-Infinity", 1.2345679, 1.23456789, None])
    t.check("a fixture is written only from the app's copy", stops(write_fixture, os.path.join(HERE, "x.json"), {}))
    missing = missing_imports()
    t.check("every name a tool here takes from another tool here is there", not missing, missing)
    names = (*stand_ins(HERE), "AUTOEQSTUDIO_ROOT", "AUTOEQSTUDIO_DATA")
    env_before, temp_before = {k: os.environ.get(k) for k in names}, tempfile.gettempdir()
    with app_copy() as app:
        import net
        from eq import engines
        t.check("the app's modules come from the copy, and it is offline", _inside(engines.__file__, app.top)
                and net.offline() and os.environ["AUTOEQSTUDIO_ROOT"] == app.top)
        with open(engines.__file__, "rb") as fh:
            t.check("the copy is python-final's app", fh.read() == _git("show", f"{TAG}:app/eq/engines.py"))
        lists = []
        for name in ("databases.json", "squigsites.json"):
            with open(os.path.join(app.top, "data", "eq", "cache", name), "rb") as fh:
                lists.append(fh.read() == _git("show", f"{TAG}:tests/fixtures/db/{name}"))
        t.check("the tests' database lists, not this PC's", all(lists))
        outside = _places_used(app.base)
        t.check("every place the copy uses is in its own folder: Equalizer APO's, EQ Switcher's settings, your files, "
                "Documents, Downloads, the home, AppData and TEMP", not outside, outside)
        config = stand_ins(app.base)["AUTOEQSTUDIO_APO_CONFIG"]
        apo = _load("apo_for_the_check", os.path.join(app.source, "tests", "helpers", "apo.py"))
        stand_in_files = {}
        for name in sorted(os.listdir(config)) if os.path.isdir(config) else []:
            with open(os.path.join(config, name), "rb") as fh:
                stand_in_files[name] = fh.read()
        t.check("the stand-in Equalizer APO folder holds the tests' files, byte for byte", stand_in_files
                == {"EarPods.txt": apo.EARPODS, "Samson.txt": apo.SAMSON, "config.txt": apo.CONFIG})
        with ProcessPoolExecutor(1, initializer=worker_copy, initargs=(app.base, app.top, app.source)) as pool:
            got = pool.submit(_worker_report).result()
        t.check("a worker process works in the same places, with the guard on", not got["outside"] and got["refused"],
                got)
        import winreg
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, "Software") as k:
            read = winreg.QueryInfoKey(k)[0] >= 0
        t.check("a registry write is refused before it happens, and reading still works",
                all(_refused(fn) for fn in _registry_tries()) and read)
        out = os.path.join(app.base, "fixtures", "x.json")
        t.check("no fixture is written after a refused registry write, even when the error was caught",
                stops(write_fixture, out, {}) and not os.path.exists(os.path.dirname(out)))
        _blocked.clear()  # (the checks' own tries)
        fake = types.ModuleType("aeq_fake")
        fake.__file__ = os.path.join(ROOT, "app", "eq", "aeq_fake.py")
        sys.modules["aeq_fake"] = fake
        try:
            t.check("a module of the app from anywhere but the copy stops the recorder",
                    stops(from_copy, app, fake) and stops(write_fixture, os.path.join(app.base, "x.json"), {}))
        finally:
            del sys.modules["aeq_fake"]
        write_fixture(out, {"a": [1.5, "NaN"]})
        try:
            write_fixture(out, {"a": float("nan")})
            refused = False
        except ValueError:
            refused = True
        with open(out, encoding="utf-8") as fh:
            t.check("a bare NaN is refused before anything is written; the fixture before stays whole", refused and
                    fh.read() == '{"a":[1.5,"NaN"]}' and os.listdir(os.path.dirname(out)) == ["x.json"])
        with fixed_clock():
            fixed = time.time() == FIXED_TIME and time.strftime("%Y-%m-%d %H:%M", time.gmtime()) == "2026-12-19 12:00"
        t.check("the fixed clock, and the real one after it", fixed and time.time() != FIXED_TIME)
    t.check("the copy and python-final's files went to the Recycle Bin",
            not os.path.exists(app.base) and not os.path.exists(app.source))
    t.check("after the copy, the variables and TEMP are as they were",
            {k: os.environ.get(k) for k in names} == env_before and tempfile.gettempdir() == temp_before)
    t.end("All the kit's checks passed.")


if __name__ == "__main__" and sys.argv[1:] == ["--self-test"]:
    self_test()
