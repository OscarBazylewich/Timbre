"""Records what the app does today with the online entries' files, as the fixture the Rust databases crate's downloads
are checked against (rust/databases/tests/fixtures/downloads.json). Run it again after a change to eq\\databases.py's
downloads:

    ".venv\\Scripts\\python.exe" rust\\tools\\record_downloads_fixtures.py

It works on a temporary copy of the app as the tag python-final has it (fixtures_common.py: never your files, settings,
Equalizer APO or registry) and calls the app's own functions: databases.download, the service's /api/db/entry and the
lists' rows for Find… (databases.status with its items). Nothing is downloaded: databases._get, the one place the app
fetches from, is stood in for by answers made here, which go into the fixture too, so the Rust tests serve the same
answers. Online is stood in for net.offline() only (the copy itself stays offline). Recorded:
- downloads, case by case: the database, its list and its graph tool's settings as the lists file has them, the
  refusal marks, the copies already there, the answers, the length of the downloads folder's path (names are cut to
  it); then each download's files (their names in the downloads folder) or its error, the addresses asked, every file
  and folder in the downloads folder after it (each file's text), the marks file, every entry's link and whether the
  database's line says list only;
- /api/db/entry's answers for entries of the tests' lists (tests\\fixtures\\db) and of made list-only databases;
- Find…'s rows of the tests' lists, without and with a stand-in rig tag, and whether they are made once per list.
An error is kept as {"raises": its kind, "words": the words the service answered with (a KeyError's "Missing …")},
a list-only one with its entry's id. To keep the fixture small, an answer of the cases' curve is {"curve": true}, and
a file holding that curve as the app writes it (each line end "\\r\\n") is null. Times come from fixed_clock(). The
copy goes to the Recycle Bin at the end.
"""
import json
import os
import shutil
import threading
import urllib.error
import urllib.parse

from fixtures_common import FIXED_TIME, ROOT, app_copy, fixed_clock, from_copy, write_fixture

OUT = os.path.join(ROOT, "rust", "databases", "tests", "fixtures", "downloads.json")

URL = "https://fake.squig.link/"
SITE = {"name": "Fake site", "url": URL, "short": "Fake", "group": "iem"}
AUTOEQ = {"group": "all", "name": "AutoEq (GitHub)", "short": "AutoEq", "url": "https://github.com/jaakkopasanen/AutoEq",
          "type": "autoeq"}
RAW = "https://raw.githubusercontent.com/jaakkopasanen/AutoEq/master/"
CURVE = "".join(f"{20 * 1.1 ** i:.2f}\t{80 + i % 5}\n" for i in range(80))
CONF = {"base": URL + "data/", "phone_book": URL + "data/phone_book.json", "samples": 0, "channels": ["L", "R"],
        "targets": [{"type": "Reference", "files": ["Harman IE 2019", "IEF Neutral 2023"]}]}
MEAS = [{"kind": "measurement", "name": "Truthear Gate", "sub": "Truthear", "tag": "Fake", "ref": {"file": "Gate"}},
        {"kind": "measurement", "name": "Moondrop Aria (2023)", "sub": "Moondrop", "tag": "Fake",
         "ref": {"file": "Aria 2023"}}]
TARGET = {"kind": "target", "name": "Harman IE 2019", "sub": "Reference", "tag": "Fake",
          "ref": {"file": "Harman IE 2019 Target"}}
HD600 = {"kind": "measurement", "name": "HD 600", "sub": "oratory1990 \u00b7 over-ear", "tag": "oratory1990",
         "ref": {"url": RAW + "measurements/oratory1990/data/over-ear/HD%20600.csv"}}
PAGE, MISSING, FORBIDDEN = {"text": CURVE}, {"status": 404}, {"status": 403}
# (the curve as the app writes it: Python's text files on Windows write each "\n" as "\r\n")
WRITTEN = CURVE.replace("\n", "\r\n")


def data(file, channel, sample="", sub=""):
    """A file's address in the made site's data folder, as the app makes it."""
    return URL + "data/" + sub + urllib.parse.quote(f"{file} {channel}{sample}") + ".txt"


def count_points(text):
    """The cases' count of a text's points (the Rust tests count the same): its line ends."""
    return text.count("\n")


def download_cases():
    """[case]: each {name, group, folder, site, items, conf, marks, before, answers, otherwise, offline, steps}; a step
    is {"entry": the entry's place in the lists (or an id the lists don't have), "set": changes before it ("answers"
    replaces the answers, "otherwise" what every other address answers, "offline")}. The groups ("files", "failures",
    "refusals", and an edge each: "page beside refusals", "old mark and copies", "whole at 32 points", "old mark, a
    copy and a failure") are the Rust checks' subjects."""
    out = []
    group = ["files"]

    def case(name, steps, folder=84, site=SITE, items=None, conf=CONF, marks=None, before=None, answers=None,
             otherwise=PAGE, offline=False):
        out.append({"name": name, "group": group[0], "folder": folder, "site": site,
                    "items": MEAS + [TARGET] if items is None else items, "conf": conf, "marks": marks,
                    "before": before or {}, "answers": answers or {}, "otherwise": otherwise, "offline": offline,
                    "steps": steps})

    case("a measurement's two channels, then its copies used again; a target", [{"entry": 0}, {"entry": 0}, {"entry": 2}])
    for folder in (100, 140, 170):
        case(f"the same with the downloads folder {folder} characters long", [{"entry": 0}, {"entry": 2}], folder=folder)
    case("numbered samples first, then plain names", [{"entry": 0}, {"entry": 1}], conf=dict(CONF, samples=3),
         answers={**{data("Gate", ch, k): PAGE for ch in "LR" for k in "123"},
                  data("Aria 2023", "L"): PAGE, data("Aria 2023", "R"): PAGE}, otherwise=MISSING)
    case("the measurements/ folder, found once, tried first next time", [{"entry": 0}, {"entry": 1}],
         answers={data(f, ch, sub="measurements/"): PAGE for f in ("Gate", "Aria 2023") for ch in "LR"},
         otherwise=MISSING)
    case("an entry's own numbered samples", [{"entry": 0}],
         items=[{"kind": "measurement", "name": "Own", "sub": "B", "tag": "Fake", "ref": {"file": "Own", "samples": 2}}],
         answers={data("Own", ch, k): PAGE for ch in "LR" for k in "12"}, otherwise=MISSING)
    case("a seating set's files, each with its number", [{"entry": 0}],
         items=[{"kind": "measurement", "name": "R50x", "sub": "B", "tag": "Fake",
                 "ref": {"file": "R Center", "files": ["R Center", "R Front"]}}])
    case("two entries of one name, each with its own files", [{"entry": 0}, {"entry": 1}],
         items=[{"kind": "measurement", "name": "Aria", "sub": "Moondrop", "tag": "Fake", "ref": {"file": "Aria 2021"}},
                {"kind": "measurement", "name": "Aria", "sub": "Moondrop", "tag": "Fake", "ref": {"file": "Aria 2023"}}])
    case("AutoEq's CSV files, two of its entries of one name, and a target", [{"entry": i} for i in range(4)],
         site=AUTOEQ, conf={},
         items=[HD600, {"kind": "measurement", "name": "IE 200", "sub": "crinacle \u00b7 in-ear", "tag": "crinacle",
                        "ref": {"url": RAW + "measurements/crinacle/a/IE%20200.csv"}},
                {"kind": "measurement", "name": "IE 200", "sub": "crinacle \u00b7 in-ear", "tag": "crinacle",
                 "ref": {"url": RAW + "measurements/crinacle/b/IE%20200.csv"}},
                {"kind": "target", "name": "Harman over-ear 2018", "sub": "target", "tag": "AutoEq",
                 "ref": {"url": RAW + "targets/Harman%20over-ear%202018.csv"}}])
    case("a target: modernGraphTool's folder, then targets/, then beside the measurements", [{"entry": 0}, {"entry": 1}],
         items=[TARGET, {"kind": "target", "name": "IEF Neutral 2023", "sub": "Reference", "tag": "Fake",
                         "ref": {"file": "IEF Neutral 2023 Target"}}],
         conf=dict(CONF, targets_base=URL + "data/target/"),
         answers={URL + "data/Harman%20IE%202019%20Target.txt": PAGE,
                  URL + "data/target/IEF%20Neutral%202023%20Target.txt": PAGE}, otherwise=MISSING)
    case("channel names of every kind: made safe, kept inside the database's folder", [{"entry": 0}],
         conf=dict(CONF, channels=["L", "\\..\\..\\..\\escape", 5, None, "a/b", "CON", "x" * 30, "", "."]))
    long_items = [{"kind": "measurement", "name": "N" * 110, "sub": "B", "tag": "T" * 30, "ref": {"file": "N"}},
                  {"kind": "target", "name": "Target " * 20, "sub": "R", "tag": "T" * 30, "ref": {"file": "TT"}}]
    for folder in (100, 140, 170, 182, 190, 193, 194, 200, 240):
        case(f"long names cut to the room left, the downloads folder {folder} characters long",
             [{"entry": 0}, {"entry": 1}], folder=folder, site=dict(SITE, name="S" * 110), items=long_items)
    uni_items = [{"kind": "measurement", "name": "Fl\u00fcgel \u00e9 \U0001f600 " * 8, "sub": "B", "tag": "\u20ac",
                  "ref": {"file": "Fl\u00fcgel \U0001f600"}}]
    for folder in (100, 180):
        case(f"names outside ASCII, counted as Python counts them, the downloads folder {folder} characters long",
             [{"entry": 0}], folder=folder, site=dict(SITE, name="\u00dcn\u00efc\u00f6d\u00e9 \U0001f600 site \u2713"),
             items=uni_items)
    left, right = data("Gate", "L"), data("Gate", "R")
    left_m, right_m = data("Gate", "L", sub="measurements/"), data("Gate", "R", sub="measurements/")
    group[0] = "failures"
    case("failures and their words", [
        {"entry": 0, "set": {"otherwise": MISSING}},
        {"entry": 0, "set": {"answers": {left: MISSING, right: {"status": 500}, left_m: MISSING, right_m: MISSING}}},
        {"entry": 0, "set": {"answers": {}, "otherwise": {"words": "<urlopen error no connection>"}}},
        {"entry": 0, "set": {"answers": {left: {"text": "<html>not a curve</html>"}}, "otherwise": MISSING}},
        {"entry": 0, "set": {"answers": {}, "offline": True}},
        {"entry": 0, "set": {"offline": False, "otherwise": PAGE}},
        {"entry": 0, "set": {"offline": True}},
    ])
    group[0] = "refusals"
    case("a refusal of every address: list only at once, its entries' links, the mark",
         [{"entry": 0}, {"entry": 0}, {"entry": 1}], otherwise=FORBIDDEN)
    case("a refusal with HTTP 401", [{"entry": 0}], otherwise={"status": 401})
    case("a refusal kept beside another process's mark", [{"entry": 0}], otherwise=FORBIDDEN,
         marks={"sites": {"https://other.test": FIXED_TIME - 3600}})
    case("a refusal of some addresses only is no refusal", [{"entry": 0}], answers={left: FORBIDDEN, left_m: FORBIDDEN},
         otherwise=MISSING)
    case("AutoEq's refusal stays an error", [{"entry": 0}], site=AUTOEQ, conf={}, items=[HD600], otherwise=FORBIDDEN)
    case("a mark 8 days old: the lists without links, and a download that works takes the mark away", [{"entry": 0}],
         marks={"sites": {"https://fake.squig.link": FIXED_TIME - 8 * 86400}})
    case("a mark of yesterday: list only, Use opens the website", [{"entry": 0}],
         marks={"sites": {"https://fake.squig.link": FIXED_TIME - 86400, "https://other.test": FIXED_TIME - 3600}})
    case("a database the app marks list only", [{"entry": 0}, {"entry": 2}, {"entry": 3}], site=dict(SITE, browse=True))
    group[0] = "failures"
    case("an entry the lists don't have", [{"entry": "abcdef123456"}])
    case("a database with no settings of its graph tool", [{"entry": 0}, {"entry": 2}], conf=None)
    case("a database whose settings are empty", [{"entry": 0}], conf={})
    case("parts missing in a damaged lists file", [{"entry": i} for i in range(5)],
         items=[{"kind": "measurement", "name": "No ref"}, {"kind": "measurement", "name": "Twice"},
                {"kind": "measurement", "name": "Twice"}, {"kind": "target", "name": "No file", "ref": {}},
                {"kind": "measurement", "name": "No file either", "ref": {}}])
    for name, conf in (("no address", {"channels": ["L"], "samples": 0}), ("no channels", {"base": URL + "data/"}),
                       ("channels a number", dict(CONF, channels=5)), ("channels an object", dict(CONF, channels={"a": 1})),
                       ("channels a text", dict(CONF, channels="LRX")), ("no channel at all", dict(CONF, channels=[])),
                       ("no channel and no address", {"channels": [], "samples": 0}),
                       ("an address that is a number", dict(CONF, base=5)),
                       ("an address that is a list", dict(CONF, base=["x"])),
                       ("an address that is null", dict(CONF, base=None)),
                       ("modernGraphTool's folder a number", dict(CONF, targets_base=7)),
                       ("modernGraphTool's folder empty", dict(CONF, targets_base="")),
                       ("samples true", dict(CONF, samples=True)), ("samples past 20", dict(CONF, samples=10 ** 30)),
                       ("samples a fraction", dict(CONF, samples=2.5)), ("samples negative", dict(CONF, samples=-3))):
        case(f"the settings of a damaged lists file: {name}", [{"entry": 0}, {"entry": 2}], conf=conf)
    group[0] = "files"
    case("a cut-off copy fetched again, a whole one used", [{"entry": 0}],
         before={"Fake site\\Truthear Gate (Fake) L.txt": "20 1\n30 2\n", "Fake site\\Truthear Gate (Fake) R.txt": CURVE})
    case("line ends: each \\n written as \\r\\n, as Python writes text on Windows", [{"entry": 0}],
         answers={left: {"text": CURVE.replace("\n", "\r\n")}})
    # (edges, each its own group and Rust check: a page that is no curve is an answer all the same; the site's answer,
    # not the copies on this PC, takes a mark away; 32 points is the line between a whole curve and a cut-off one)
    group[0] = "page beside refusals"
    case("a page that is not a curve from one address, HTTP 403 from the others: no refusal", [{"entry": 0}],
         answers={left: {"text": "<html>not a curve</html>"}}, otherwise=FORBIDDEN)
    group[0] = "old mark and copies"
    case("a mark 8 days old stays when the download uses only the copies on this PC", [{"entry": 0}],
         marks={"sites": {"https://fake.squig.link": FIXED_TIME - 8 * 86400}},
         before={"Fake site\\Truthear Gate (Fake) L.txt": CURVE, "Fake site\\Truthear Gate (Fake) R.txt": CURVE})
    group[0] = "whole at 32 points"
    points = CURVE.splitlines(keepends=True)
    p32, p31 = "".join(points[:32]), "".join(points[:31])
    case("copies of 32 and 31 points, then pages of 32 and 31 points", [
        {"entry": 0},
        {"entry": 1, "set": {"answers": {data("Aria 2023", "L"): {"text": p32}, data("Aria 2023", "R"): {"text": p31}},
                             "otherwise": MISSING}},
    ], before={"Fake site\\Truthear Gate (Fake) L.txt": p32, "Fake site\\Truthear Gate (Fake) R.txt": p31})
    # (last, so the cases before it keep their numbered folders)
    group[0] = "old mark, a copy and a failure"
    case("a mark 8 days old stays when one channel comes from a whole copy on this PC and the site answers HTTP 404 "
         "for the other", [{"entry": 0}], marks={"sites": {"https://fake.squig.link": FIXED_TIME - 8 * 86400}},
         before={"Fake site\\Truthear Gate (Fake) L.txt": CURVE}, otherwise=MISSING)
    return out


class Recording:
    """The copy's databases module with its stand-in for the internet, and a folder of its own for each case."""

    def __init__(self, app):
        from eq import databases, service
        import net
        from_copy(app, databases, service, net)
        self.app, self.db, self.service, self.net = app, databases, service, net
        self.answers, self.otherwise, self.offline, self.asked = {}, PAGE, False, []
        self.lock = threading.Lock()
        self.cases = 0
        databases._get = self.stand_in
        net.offline = lambda: self.offline  # (online stood in for, as the tests do; nothing can go out: _get is ours)

    def stand_in(self, url, timeout=20, limit=20_000_000, total=90):
        if self.offline:  # (as net.check() before any connection)
            raise self.net.Offline("Offline. Untick Offline in Settings to download.")
        with self.lock:
            self.asked.append(url)
        a = self.answers.get(url, self.otherwise)
        if "text" in a:
            return a["text"], url
        if "status" in a:
            raise urllib.error.HTTPError(url, a["status"], "made in the recorder", None, None)
        raise OSError(a["words"])

    def fresh(self, folder_len=None, squigsites=False):
        """A folder of the next case's own: the module's memory as at a start, the lists files in it, and the
        downloads folder of exactly folder_len characters inside it."""
        db = self.db
        self.cases += 1
        parent = os.path.join(self.app.base, f"c{self.cases:03d}")
        os.makedirs(parent)
        db.CACHE_PATH = os.path.join(parent, "databases.json")
        db.DIRECTORY_PATH = os.path.join(parent, "squigsites.json")
        db.LIST_ONLY_PATH = os.path.join(parent, "list_only.json")
        if squigsites:
            shutil.copyfile(os.path.join(self.app.source, "tests", "fixtures", "db", "squigsites.json"),
                            db.DIRECTORY_PATH)
        if folder_len is not None:
            pad = folder_len - len(parent) - 1
            if pad < 1:
                raise SystemExit(f"the copy's folder is too long for a downloads folder of {folder_len} characters")
            db.DOWNLOAD_DIR = os.path.join(parent, "d" * pad)
            assert len(db.DOWNLOAD_DIR) == folder_len
        db._state.clear()
        db._state.update(loading=False, sites=[], items=[], updated=None, changes=0)
        db._by_id.clear()
        db._confs.clear()
        db._extra_sites.clear()
        db._found_in.clear()
        db._dir_failed["at"] = 0.0
        db._dir_sites.clear()
        db._dir_sites.update(mtime=None, sites=[], by_url={})
        db._marks.update(path=None, sites={})
        db._rows_made.clear()
        self.answers, self.otherwise, self.offline = {}, PAGE, False

    def error(self, e):
        """An error as the fixture keeps it: its kind and the service's words for it."""
        db = self.db
        if isinstance(e, db.ListOnly):
            return {"raises": "ListOnly", "words": str(e), "id": e.entry_id}
        if isinstance(e, self.net.Offline):
            return {"raises": "Offline", "words": str(e)}
        if isinstance(e, KeyError):
            return {"raises": "KeyError", "words": f"Missing {e.args[0] if e.args else 'field'}"}
        return {"raises": type(e).__name__, "words": str(e) or type(e).__name__}

    def tree(self):
        """(every file under the downloads folder with its text, every folder there), by their paths in it."""
        files, folders = {}, []
        top = self.db.DOWNLOAD_DIR
        for where, dirs, names in os.walk(top):
            folders += [os.path.relpath(os.path.join(where, d), top) for d in dirs]
            for n in names:
                with open(os.path.join(where, n), "rb") as fh:
                    files[os.path.relpath(os.path.join(where, n), top)] = fh.read().decode("utf-8")
        return files, sorted(folders)

    def read(self, path):
        if not os.path.exists(path):
            return None
        with open(path, "rb") as fh:
            return fh.read().decode("utf-8")

    def load(self, site, items, conf, time=FIXED_TIME):
        """The database's list on this PC (the lists file, as the Rust tests write it), loaded."""
        with open(self.db.CACHE_PATH, "w", encoding="utf-8") as fh:
            json.dump({site["url"]: {"time": time, "items": items, "conf": conf, "v": self.db.LIST_VERSION}}, fh)
        self.db.refresh_now([site], force=False)

    def downloads(self):
        db = self.db
        out = []
        for case in download_cases():
            self.fresh(case["folder"])
            if case["marks"] is not None:
                with open(db.LIST_ONLY_PATH, "w", encoding="utf-8") as fh:
                    json.dump(case["marks"], fh)
            for rel, text in case["before"].items():
                path = os.path.join(db.DOWNLOAD_DIR, rel)
                os.makedirs(os.path.dirname(path), exist_ok=True)
                with open(path, "wb") as fh:
                    fh.write(text.encode("utf-8"))
            self.load(case["site"], case["items"], case["conf"])
            self.answers, self.otherwise, self.offline = dict(case["answers"]), case["otherwise"], case["offline"]
            ids = [it["id"] for it in db.items()]
            steps = []
            for step in case["steps"]:
                change = step.get("set", {})
                if "answers" in change:
                    self.answers = dict(change["answers"])
                if "otherwise" in change:
                    self.otherwise = change["otherwise"]
                if "offline" in change:
                    self.offline = change["offline"]
                self.asked.clear()
                entry = step["entry"]
                item_id = ids[entry] if isinstance(entry, int) else entry
                try:
                    paths, _it = db.download(item_id, count_points)
                    got = {"files": [os.path.relpath(p, db.DOWNLOAD_DIR) for p in paths]}
                except Exception as e:  # noqa: BLE001 - (every error is recorded, by its kind and words)
                    got = {"error": self.error(e)}
                files, folders = self.tree()
                steps.append({"entry": entry, "set": change, "id": item_id, "got": got, "asked": sorted(self.asked),
                              "files": files, "folders": folders, "marks": self.read(db.LIST_ONLY_PATH),
                              "links": [[it["kind"], it["name"], it.get("link")] for it in db.items()],
                              "list only": [s["list_only"] for s in db.status()["sites"]]})
            out.append(dict(case, ids=ids, steps=steps))
        return out

    def tests_lists(self, time=FIXED_TIME - 3600):
        """The tests' lists (tests\\fixtures\\db, their time an hour before the fixed clock's) loaded, with the
        databases the app knows for them."""
        db = self.db
        with open(os.path.join(self.app.source, "tests", "fixtures", "db", "databases.json"), encoding="utf-8") as fh:
            lists = json.load(fh)
        for c in lists.values():
            c["time"] = time
        with open(db.CACHE_PATH, "w", encoding="utf-8") as fh:
            json.dump(lists, fh)
        known = {s["url"]: s for s in db.SITES}
        db.refresh_now([known[u] for u in lists], force=False)

    def entries(self):
        """/api/db/entry's answers: entries of the tests' lists (a list-only database's among them), an id the lists
        don't have, and made list-only databases (modernGraphTool, a name with a comma)."""
        db, service = self.db, self.service
        out = []
        self.fresh(squigsites=True)
        self.tests_lists()
        items = db.items()
        chosen = items[:3] + [it for it in items if it.get("link")][:4] + [it for it in items if it["kind"] == "target"][:2]
        out.append({"name": "the tests' lists", "ids": [it["id"] for it in chosen] + ["abcdef123456"],
                    "answers": [service.call("/api/db/entry", {"id": it["id"]}) for it in chosen]
                    + [service.call("/api/db/entry", {"id": "abcdef123456"})]})
        browse = dict(SITE, browse=True)
        for name, conf in (("modernGraphTool: the database's page", dict(CONF, targets_base=URL + "data/target/")),
                           ("a name with a comma", dict(CONF, targets=[{"type": "Reference", "files": ["Harman, 2019"]}]))):
            self.fresh()
            self.load(browse, MEAS, conf)
            ids = [it["id"] for it in db.items()]
            out.append({"name": name, "site": browse, "items": MEAS, "conf": conf, "ids": ids,
                        "answers": [service.call("/api/db/entry", {"id": i}) for i in ids]})
        return out

    def rows(self):
        """Find…'s rows of the tests' lists: without a rig tag, with a stand-in one (the first 2 letters of the tag
        and "?"), each asked twice; and of a list whose entry's kind is empty text."""
        db = self.db
        self.fresh(squigsites=True)
        self.tests_lists()
        plain = db.status(with_items=True)["items"]
        plain_again = db.status(with_items=True)["items"]

        def rig(it):
            return (it.get("tag") or "")[:2] + "?"
        tagged = db.status(with_items=True, rig=rig)["items"]
        tagged_again = db.status(with_items=True, rig=rig)["items"]
        out = {"plain": plain, "plain again is the same": plain_again is plain, "with rig": tagged,
               "with rig again is the same": tagged_again is tagged}
        self.fresh()
        empty = MEAS + [{"kind": "", "name": "No kind", "sub": "B", "tag": "Fake", "ref": {"file": "X"}}]
        self.load(SITE, empty, CONF)
        try:
            out["empty kind"] = {"items": empty, "rows": db.status(with_items=True)["items"]}
        except Exception as e:  # noqa: BLE001 - (recorded: 1.7.17's rows stop at such an entry)
            out["empty kind"] = {"items": empty, "error": self.error(e)}
        return out


def compact(cases):
    """The download cases with each answer of the curve as {"curve": true} and each file of the curve as written as
    null."""
    def answer(a):
        return {"curve": True} if a == PAGE else a

    def changes(c):
        out = dict(c)
        if "answers" in out:
            out["answers"] = {u: answer(a) for u, a in out["answers"].items()}
        if "otherwise" in out:
            out["otherwise"] = answer(out["otherwise"])
        return out
    for case in cases:
        case.update(changes(case))
        for step in case["steps"]:
            step["set"] = changes(step["set"])
            step["files"] = {p: None if t == WRITTEN else t for p, t in step["files"].items()}
    return cases


def main():
    with app_copy() as app:
        r = Recording(app)
        with fixed_clock():
            data_out = {"time": FIXED_TIME, "curve": CURVE, "written": WRITTEN, "downloads": compact(r.downloads()),
                        "entries": r.entries(), "rows": r.rows()}
        # (escaped: the emoji of the names outside ASCII, as the other fixtures keep them)
        write_fixture(OUT, data_out, ensure_ascii=True)


if __name__ == "__main__":
    main()
