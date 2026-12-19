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
- The copy is app_copy.py's, made from python-final (never your files, settings, Equalizer APO or registry), with
  the tests' small database lists (tests\\fixtures\\db) in place of the lists this PC downloaded, so a fixture never
  depends on this PC (TS-D02), and the app offline. The copy and python-final's files go to the Recycle Bin at the end.
- A fixture is written only while the copy is in use, and only when no module of the app was imported from anywhere
  but the copy. Numbers keep 7 places (the Rust checks allow 1e-6); NaN and the infinities are written as the words
  "NaN", "Infinity" and "-Infinity", as JSON has no such numbers (TS-D01).
- Fixed inputs (TS-D02): the samples by name (app.samples), the tests' lists, seeded random numbers
  (random.Random(n) in each recorder) and fixed_clock() for files that store times.
"""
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


class Copy:
    """The copy in use: base (its temporary folder), top (the copy itself: app, samples, data …), source
    (python-final's app, samples and tests, as git has them). A worker process of a recorder makes its own with
    tool None, from the parent's base, top and source."""

    def __init__(self, base, top, source, tool=None):
        self.base, self.top, self.source, self.tool = base, top, source, tool
        self.samples = os.path.join(top, "samples")


_in_use = []  # (the copy while app_copy()'s block runs)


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
        return subprocess.run(["git", "-C", ROOT, *args], capture_output=True, check=True,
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


@contextlib.contextmanager
def app_copy():
    """A copy of python-final's app that this process works in (app_copy.py's make_copy and use_copy): the copy's
    modules come first on sys.path and AUTOEQSTUDIO_ROOT and _DATA point into it. Call it before any of the app's
    modules is imported. At the end the copy and python-final's files go to the Recycle Bin."""
    source = python_final()
    try:
        tool = _load("app_copy_of_python_final", os.path.join(source, "app", "tools", "app_copy.py"))
        base, top = tool.make_copy()
        try:
            cache = os.path.join(top, "data", "eq", "cache")
            for name in ("databases.json", "squigsites.json"):  # (over what make_copy took from this PC, if anything)
                shutil.copyfile(os.path.join(source, "tests", "fixtures", "db", name), os.path.join(cache, name))
            tool.use_copy(top)
            app = Copy(base, top, source, tool)
            _in_use.append(app)
            import net  # (the copy's: a recorder never goes online)
            from_copy(app, net)
            net.set_offline(True)
            yield app
        finally:
            _in_use.clear()
            os.chdir(ROOT)
            recycle(base)
    finally:
        recycle(source)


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


def write_fixture(path, data, ensure_ascii=False):
    """The fixture written whole to <path>.tmp, then put in path's place (an interrupted run leaves the old one), as
    compact JSON with no bare NaN (a NaN number stops it before anything is written). Only inside app_copy()'s
    block, and only when every module of the app came from the copy."""
    if not _in_use:
        raise SystemExit(f"{path}: a fixture is written only from the app's copy (app_copy()): nothing recorded")
    elsewhere = outside_copy(_in_use[0])
    if elsewhere:
        raise SystemExit(f"modules of the app imported from outside the copy: {elsewhere}: nothing recorded")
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
    subprocess.run(["powershell", "-NoProfile", "-Command", ps], capture_output=True, creationflags=NO_WINDOW)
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


def self_test():
    """The kit's own checks, in a few seconds (exit code 1 when one fails):

        ".venv\\Scripts\\python.exe" rust\\tools\\fixtures_common.py --self-test
    """
    import types
    failed = []

    def check(name, ok):
        print(("ok    " if ok else "FAIL  ") + name, flush=True)
        if not ok:
            failed.append(name)

    def stops(fn):
        try:
            fn()
        except SystemExit:
            return True
        return False
    check("numbers: NaN and the infinities as words, 7 places, or as they are",
          [num(float("nan")), num(float("inf")), num(-float("inf")), num(1.23456789), num(1.23456789, None), num(None)]
          == ["NaN", "Infinity", "-Infinity", 1.2345679, 1.23456789, None])
    check("a fixture is written only from the app's copy", stops(lambda: write_fixture(os.path.join(HERE, "x.json"), {})))
    with app_copy() as app:
        import net
        from eq import engines
        check("the app's modules come from the copy, and it is offline", _inside(engines.__file__, app.top)
              and net.offline() and os.environ["AUTOEQSTUDIO_ROOT"] == app.top)
        with open(engines.__file__, "rb") as fh:
            check("the copy is python-final's app", fh.read() == _git("show", f"{TAG}:app/eq/engines.py"))
        lists = []
        for name in ("databases.json", "squigsites.json"):
            with open(os.path.join(app.top, "data", "eq", "cache", name), "rb") as fh:
                lists.append(fh.read() == _git("show", f"{TAG}:tests/fixtures/db/{name}"))
        check("the tests' database lists, not this PC's", all(lists))
        fake = types.ModuleType("aeq_fake")
        fake.__file__ = os.path.join(ROOT, "app", "eq", "aeq_fake.py")
        sys.modules["aeq_fake"] = fake
        try:
            check("a module of the app from anywhere but the copy stops the recorder",
                  stops(lambda: from_copy(app, fake)) and stops(lambda: write_fixture(os.path.join(app.base, "x.json"),
                                                                                       {})))
        finally:
            del sys.modules["aeq_fake"]
        out = os.path.join(app.base, "fixtures", "x.json")
        write_fixture(out, {"a": [1.5, "NaN"]})
        try:
            write_fixture(out, {"a": float("nan")})
            refused = False
        except ValueError:
            refused = True
        with open(out, encoding="utf-8") as fh:
            check("a bare NaN is refused before anything is written; the fixture before stays whole", refused and
                  fh.read() == '{"a":[1.5,"NaN"]}' and os.listdir(os.path.dirname(out)) == ["x.json"])
        with fixed_clock():
            fixed = time.time() == FIXED_TIME and time.strftime("%Y-%m-%d %H:%M", time.gmtime()) == "2026-12-19 12:00"
        check("the fixed clock, and the real one after it", fixed and time.time() != FIXED_TIME)
    check("the copy and python-final's files went to the Recycle Bin",
          not os.path.exists(app.base) and not os.path.exists(app.source))
    print("All the kit's checks passed." if not failed else f"{len(failed)} check(s) failed.")
    sys.exit(1 if failed else 0)


if __name__ == "__main__" and sys.argv[1:] == ["--self-test"]:
    self_test()
