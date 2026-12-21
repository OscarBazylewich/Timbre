"""Records what the app does today for Other measurements of this model, as the fixture the Rust compare crate is
checked against (rust/compare/tests/fixtures/compare.json). Run it again after a change to eq\\compare.py or what it
reads (the rigs, the downloads, This PC's check of a file, the curves):

    ".venv\\Scripts\\python.exe" -X utf8 rust\\tools\\record_compare_fixtures.py

It works on a temporary copy of the app as the tag python-final has it (fixtures_common.py: never your files,
settings, Equalizer APO or registry) and calls the app's own functions: compare._tokens, matches, clean_query and
score; service.compare_query, compare_run and compare.average. Nothing is downloaded: databases._get, the one place
the app fetches from, is stood in for by curves made here from the sample measurement, served by address (each
address asked and its answer go into the fixture, so the Rust tests serve the same), and online by net.offline() only
(the copy itself stays offline). Each case has a folder of its own in the copy: the tests' small database lists
(tests\\fixtures\\db) loaded, the downloads folder, the record of where files came from, and your files; This PC's rows
are given as the Python tests give them (library.status stood in), and the measurement and target in use too
(inputs.state stood in). Paths are kept with "{case}" for the case's folder, so the Rust test builds the same files
in a folder of its own. Recorded:
- tokens: a text's words as matches() reads them; matches of queries and names; clean_query of device names;
- score: the score and reasons of made-up measurements (their rig, how close it gets to the target's rig as
  rigconv.expected_rig_error gives it, agreement, bass, files, range, points, channels);
- queries: compare_query's model and target's rig for a measurement and a target in use;
- cases: a search each (the model typed or the measurement in use's, the target, the rig chosen, Rig change, the
  search made again with a fuller name, offline, the lists loading) with its whole answer (each measurement ranked
  with its reasons, its curve for the chart, the note, the errors, the links), the addresses its downloads asked
  for, and averages of the measurements it found (the file's name and text, the rig, what it is made of) or their
  refusals.
The copy goes to the Recycle Bin at the end.
"""
import hashlib
import json
import math
import os
import random
import shutil
import urllib.error
import urllib.parse

from fixtures_common import ROOT, app_copy, fixed_clock, from_copy, num, write_fixture

OUT = os.path.join(ROOT, "rust", "compare", "tests", "fixtures", "compare.json")

SAMPLE_TARGET = "Diffuse field 5128 -1dB per octave (AutoEq).csv"
HMS_TARGET = "HMS II.3 AutoEq in-ear (AutoEq).csv"
GATE = os.path.join("measurements", "Truthear GATe - B&K 5128, 10 seatings")
GATE_711 = os.path.join("measurements", "Truthear Gate - 711 coupler (oratory1990)")
EARPODS = os.path.join("measurements", "Apple EarPods - B&K 5128")
SEATINGS = [f"{ch}{k}" for ch in "LR" for k in range(1, 6)]

# (the curves served: the sample measurement's first seating, every 8th row, each changed in a way the ranking reads)
SHAPES = [
    ("as measured", lambda f: 0.0),
    ("treble tilted up", lambda f: 0.8 * math.log2(f / 1000) if f > 1000 else 0.0),
    ("low bass", lambda f: -3.0 if f < 100 else -3.0 * (150 - f) / 50 if f < 150 else 0.0),
    ("a bump at 3 to 6 kHz", lambda f: 2.5 if 3000 <= f <= 6000 else 0.0),
    ("ends at 12 kHz", lambda f: 0.0),
    ("few points", lambda f: 0.0),
    ("bright above 5 kHz", lambda f: 3.0 if f > 5000 else 0.0),
    ("a dip at 1 to 3 kHz", lambda f: -1.5 if 1000 <= f <= 3000 else 0.0),
    ("a little air", lambda f: 0.4 if f > 8000 else 0.0),
    ("more bass", lambda f: 1.5 if f < 200 else 0.0),
]
# (the answer of each address, by a part of it unquoted: the first that matches; others answer HTTP 404)
SERVE = [
    ("/Fahryst/", 1), ("/Filk/", 2), ("/Jaytiss/", {"status": 404}),
    ("/Headphone.com Legacy/", 5), ("/Innerfidelity/", 6), ("/Super Review/", 7),
    ("squig.link/data/Truthear Gate wide", 4), ("squig.link/data/Truthear Gate", {"status": 500}),
    ("data_5128iem/GATe Wide", 8), ("data_5128iem/GATe Narrow", 9),
    ("precog.squig.link/", {"status": 403}),
]
OTHERWISE = {"status": 404}


def make_texts(samples):
    """The curves served, as "<Hz>\\t<dB>" lines."""
    with open(os.path.join(samples, GATE, "Truthear GATe (Wide Bore Tips) (L800 IEM) L1.txt"), encoding="utf-8") as fh:
        rows = []
        for line in fh.read().splitlines():
            parts = line.split("\t")
            try:
                rows.append((float(parts[0]), float(parts[1])))
            except (ValueError, IndexError):
                continue
    base = rows[::8]
    out = []
    for name, shape in SHAPES:
        these = [r for r in base if r[0] <= 12000] if name == "ends at 12 kHz" else base[::3] if name == "few points" \
            else base
        out.append("".join(f"{f:.3f}\t{v + shape(f):.3f}\n" for f, v in these))
    return out


def written(text):
    """A text as the app writes it into a file (Python's text files write each "\\n" as "\\r\\n"), as bytes."""
    return text.replace("\n", "\r\n").encode("utf-8")


class Recording:
    """The copy's modules with the stand-ins for the internet, This PC and the inputs, and a folder for each case."""

    def __init__(self, app):
        from eq import compare, databases, inputs, library, rigconv, rigs, service
        import net
        from_copy(app, compare, databases, inputs, library, rigconv, rigs, service, net)
        self.app, self.compare, self.db, self.inputs, self.library = app, compare, databases, inputs, library
        self.rigconv, self.rigs, self.service, self.net = rigconv, rigs, service, net
        self.texts = make_texts(app.samples)
        self.offline, self.asked, self.served, self.cases, self.whole_text = False, [], {}, 0, None
        databases._get = self.stand_in
        net.offline = lambda: self.offline  # (online stood in for, as the tests do; nothing can go out: _get is ours)

    def answer_of(self, url):
        plain = urllib.parse.unquote(url)
        for part, a in SERVE:
            if part in plain:
                return {"text": a} if isinstance(a, int) else a
        return OTHERWISE

    def stand_in(self, url, timeout=20, limit=20_000_000, total=90):
        if self.offline:  # (as net.check() before any connection)
            raise self.net.Offline("Offline. Untick Offline in Settings to download.")
        a = self.answer_of(url)
        self.asked.append(url)
        self.served[url] = a
        if "text" in a:
            return self.texts[a["text"]], url
        raise urllib.error.HTTPError(url, a["status"], "made in the recorder", None, None)

    def fresh(self):
        """The next case's folder: the module's memory as at a start, the tests' lists in it and loaded, its
        downloads folder and its record of where files came from."""
        db, rigs = self.db, self.rigs
        self.cases += 1
        top = os.path.join(self.app.base, f"c{self.cases:03d}")
        os.makedirs(top)
        db.CACHE_PATH = os.path.join(top, "databases.json")
        db.DIRECTORY_PATH = os.path.join(top, "squigsites.json")
        db.LIST_ONLY_PATH = os.path.join(top, "list_only.json")
        db.DOWNLOAD_DIR = os.path.join(top, "downloads")
        rigs.SOURCES_PATH = os.path.join(top, "sources.json")
        for name in ("databases.json", "squigsites.json"):
            shutil.copyfile(os.path.join(self.app.source, "tests", "fixtures", "db", name), os.path.join(top, name))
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
        rigs._autoeq_index.clear()
        rigs._target_index.clear()
        db.refresh_now(self.sites())
        return top

    def sites(self):
        """The tests' lists' databases, in the lists file's order (as the Rust test loads them)."""
        with open(self.db.CACHE_PATH, encoding="utf-8") as fh:
            lists = json.load(fh)
        known = {s["url"]: s for s in self.db.SITES}
        return [known[u] for u in lists if u in known]

    def place(self, top, files):
        """Your files of a case: [{"path": "{case}\\\\…", "sample": its place in samples\\} or "text": a served curve's
        number}], made as the app would have them."""
        for f in files:
            path = f["path"].replace("{case}", top)
            os.makedirs(os.path.dirname(path), exist_ok=True)
            if "sample" in f:
                shutil.copyfile(os.path.join(self.app.samples, f["sample"]), path)
            else:
                with open(path, "wb") as fh:
                    fh.write(written(self.texts[f["text"]]))

    def case(self, c):
        top = self.fresh()
        self.place(top, c.get("files", []))
        with open(self.rigs.SOURCES_PATH, "w", encoding="utf-8") as fh:
            json.dump(c.get("records", {}), fh)
        groups = [{**g, "folder": g["folder"].replace("{case}", top),
                   "files": [f.replace("{case}", top) for f in g["files"]]} for g in c.get("groups", [])]
        lib_status, state, status = self.library.status, self.inputs.state, self.db.status
        self.library.status = lambda with_items=False: {"items": [dict(g) for g in groups]}
        self.inputs.state = lambda cfg: {"targets": [], "active_target": c["target"], "measurements": [],
                                         "device": c["device"]}
        if c.get("loading"):
            self.db.status = lambda *a, **k: {"loading": True}
        self.offline, self.asked = c.get("offline", False), []
        body = {"query": c["query"], "rig": c.get("rig") or "", "auto": c.get("auto", False),
                "settings": c["settings"]}
        try:
            answer = self.service.compare_run(body)
        except Exception as e:  # noqa: BLE001 - (recorded: the words the window shows)
            answer = {"error": str(e)}
        finally:
            self.library.status, self.inputs.state, self.db.status = lib_status, state, status
        averages = [self.average(keys, name) for keys, name in self.average_asks(answer, c.get("averages", True))]
        self.offline = False
        return {**{k: v for k, v in c.items() if k != "averages"}, "answer": self.kept(answer, top),
                "asked": sorted(set(self.asked)), "averages": [self.kept(a, top) for a in averages]}

    def average_asks(self, answer, wanted):
        """Averages of the answer's measurements: two of a known rig, all of it with a blank name, two of two rigs,
        one, two of no known rig, unknown keys, keys that aren't a list."""
        items = answer.get("items") or []
        if not wanted:
            return []
        by_rig = {}
        for it in items:
            by_rig.setdefault(it["rig"], []).append(it["hash"])
        asks = []
        known = [hs for r, hs in by_rig.items() if r is not None and len(hs) >= 2]
        if known:
            asks += [(known[0][:2], "Truthear Gate: avg?"), (known[0], "   ")]
        rigs_known = [hs[0] for r, hs in by_rig.items() if r is not None]
        if len(rigs_known) >= 2:
            asks.append((rigs_known[:2], "Mixed"))
        if items:
            asks.append(([items[0]["hash"]], "One"))
        if len(by_rig.get(None, [])) >= 2:
            asks.append((by_rig[None][:2], "No rig"))
        asks += [(["nope", "nada"], "Gone"), (None, "Not a list")]
        return asks

    def average(self, keys, name):
        ask = {"keys": keys, "name": name}
        if not isinstance(keys, list):  # (as service.compare_average refuses keys that aren't a list of texts)
            return {**ask, "error": "Select measurements to average"}
        try:
            fname, text, rig, of = self.compare.average(keys, name.strip() or "Average")
        except ValueError as e:
            return {**ask, "error": str(e)}
        # (the first average's whole text; each other's "*" lines and the sha1 of its text, to keep the fixture small)
        got = {"file_name": fname, "rig": rig, "of": of, "sha1": hashlib.sha1(text.encode()).hexdigest(),
               "head": [line for line in text.splitlines() if line.startswith("*")]}
        if not self.whole_text:
            got["text"] = self.whole_text = text
        return {**ask, "got": got}

    def kept(self, v, top):
        """A value for the fixture: the case's folder as "{case}", numbers as fixtures_common keeps them, the page's
        request body of each measurement left out (its src and id are the measurement's own)."""
        if isinstance(v, dict):
            return {k: self.kept(x, top) for k, x in v.items() if k != "body"}
        if isinstance(v, (list, tuple)):
            return [self.kept(x, top) for x in v]
        if isinstance(v, str):
            return v.replace(top, "{case}")
        if isinstance(v, float):
            return num(v)
        return v

    # ---------------------------------------------------------------- words, scores, the model to start from
    def words(self):
        c = self.compare
        texts = ["Truthear GATe (Wide Bore Tips)", "KZ ZS12", "Moondrop Blessing2", "\u0130stanbul Pro",
                 "Stra\u00dfe 2", "\u212aZ x\u017fs", "\uff2b\uff3a 12", "64_Audio-U12t", "a1b2 c3", "", "  ", "\u01c5ab",
                 "HD600 (Super) L1"]
        queries = ["S12", "Blessing 2", "Truthear Gate", "gate", "HD 600", "hd600", "KZ", "Zs12", "", "  ", "64 Audio",
                   "aria 2023", "x", "u12t", "Tips Wide", "istanbul", "\u0130stanbul", "zs 12", "zsx", "Audio U12"]
        names = ["Letshuoer S12", "KZ ZS12", "Moondrop Blessing2", "Moondrop Blessing 2 Dusk", "Tangzu XuanWu Gate",
                 "Truthear GATe (Wide Bore Tips)", "Sennheiser HD600", "HD 600", "64 Audio U12t", "Moondrop Aria (2023)",
                 "\u0130stanbul Pro", "Some Zs-12 Pro", "\u212aZ ZSX"]
        return {"tokens": [[t, c._tokens(t)] for t in texts],
                "matches": [[q, n, c.matches(q, n)] for q in queries for n in names],
                "clean": [[n, c.clean_query(n)] for n in [
                    "Truthear GATe (Wide Bore Tips) (L800 IEM) L1", "Truthear GATe (Wide Bore Tips) (L800 IEM)",
                    "GATe Wide L1", "HD600_R", "X (Left)", "Foo (Bar)", "Foo (Bar)  ", "(Bar)", "L", "R1",
                    "Moondrop Aria (2023)", "A (b) (c)", "Name ((x))", "Sennheiser HD 600 [L]", "x Right", "x r\u0130ght",
                    "Pro R", "  spaced  L2 ", "A (b)\n", "", "  ", "Gate - L", "Gate_Left", "Gate (R)", "Gate L123",
                    "AB (c) L1", "(x) L", "Foo (a(b)c)"]]}

    def scores(self):
        rc = self.rigconv
        rng = random.Random(12)
        units = []
        for u in rc.data().get("units", []):
            if (u["unit"], u["from"]) not in units:
                units.append((u["unit"], u["from"]))
        units = units[:4]
        rigs_ = [None, "5128", "711", "43AG", "HMS"]
        out = []
        for i in range(400):
            target = rng.choice([None, "5128", "711", "43AG"])
            rig = rng.choice(rigs_)
            unit = None
            if i % 5 == 0 and units:
                unit, target = rng.choice(units)  # (a database with its own conversion from the target's rig)
            device = rng.choice(["iem", "headphone"])
            enabled = rng.random() < 0.7
            conv = rc.expected_rig_error(device, target, rig, unit, enabled) if target else None
            dev = rng.choice([None, 0.0, 0.4, 0.99, 1.0, 1.49, 1.5, 1.7, 2.0, 2.04, 2.5, 3.5])
            c = {"rig": rig, "sure": rng.random() < 0.6, "source": rng.choice(["Super", "AutoEq", "in the app"]),
                 "conv": conv, "dev": dev, "peers": rng.choice([1, 1, 2, 3, 5]),
                 "bass": rng.choice([None, 0.3, -0.5, -1.0, -1.5, -1.6, -2.2, -2.25, -6.0]),
                 "n_files": rng.choice([1, 2, 3, 6, 10, 12]),
                 "points": rng.choice([0, 40, 63, 64, 199, 200, 300]),
                 "channels": rng.choice(["", "L", "R", "LR"])}
            c["fmin"], c["fmax"] = rng.choice([(20.0, 20000.0), (25.0, 16000.0), (26.0, 16000.0), (20.0, 15999.0),
                                               (20.0, 12000.0), (20.0, 11999.0), (20.0, 9000.0), (20.0, 12500.0),
                                               (0, 0)])
            facts = {k: v for k, v in c.items()}
            self.compare.score(c, target)
            out.append({"facts": self.kept(facts, "\0"), "target": target, "score": num(c["score"]),
                        "reasons": [list(r) for r in c["reasons"]]})
        return out

    def queries(self):
        out = []
        state = self.inputs.state
        for device, target in [("Truthear GATe (Wide Bore Tips) (L800 IEM)", SAMPLE_TARGET),
                               ("Apple EarPods (EA IEM) L", HMS_TARGET), ("HD 600 (Super)", "Harman over-ear 2018.csv"),
                               ("", ""), ("GATe Wide L1", "My own target.txt")]:
            self.fresh()
            self.inputs.state = lambda cfg, d=device, t=target: {"targets": [], "active_target": t,
                                                                  "measurements": [], "device": d}
            try:
                out.append({"device": device, "target": target, "answer": self.service.compare_query({"settings": {}})})
            finally:
                self.inputs.state = state
        return out


def cases():
    """The searches recorded, each in a folder of its own."""
    app_meas = "{case}\\app\\Measurements"
    pc_gate = "{case}\\pc\\Truthear Gate - 711 coupler (oratory1990)"
    pc_earpods = "{case}\\pc\\Apple EarPods - B&K 5128"
    seatings = [f"{app_meas}\\Truthear GATe (Wide Bore Tips) (L800 IEM) {s}.txt" for s in SEATINGS]
    gate_files = [{"path": p, "sample": os.path.join(GATE, os.path.basename(p))} for p in seatings]
    gate_711 = f"{pc_gate}\\Truthear Gate (oratory1990).csv"
    earpods = [f"{pc_earpods}\\Apple EarPods (EA IEM) {ch}.txt" for ch in "LR"]
    downloaded = "{case}\\downloads\\Super_ Review (IEMs)\\Truthear Gate (Super) L.txt"
    # (a copy on this PC of what AutoEq's Filk entry downloads: the same file, counted once)
    filk = "{case}\\pc\\copies\\Truthear Gate (Filk).csv"
    mine = [
        {"kind": "measurement", "name": "Truthear GATe (Wide Bore Tips) (L800 IEM)", "folder": app_meas,
         "files": seatings, "id": "app-gate", "in_app": True, "points": 0},
        {"kind": "measurement", "name": "Truthear Gate (oratory1990)", "folder": pc_gate, "files": [gate_711],
         "id": "pc-gate", "in_app": False, "points": 0},
        {"kind": "measurement", "name": "Truthear Gate (Super)", "folder": os.path.dirname(downloaded),
         "files": [downloaded], "id": "downloaded-gate", "in_app": False, "points": 0},
        {"kind": "target", "name": "Truthear Gate target", "folder": app_meas, "files": [f"{app_meas}\\x.txt"],
         "id": "a-target", "in_app": True, "points": 0},
        {"kind": "measurement", "name": "Truthear Gate (Filk)", "folder": os.path.dirname(filk), "files": [filk],
         "id": "pc-filk", "in_app": False, "points": 0},
    ]
    files = gate_files + [{"path": gate_711, "sample": os.path.join(GATE_711, os.path.basename(gate_711))},
                          {"path": filk, "text": 2}]
    on = {"rig_convert": {"enabled": True}}
    off = {"rig_convert": {"enabled": False}}
    copies = [f"{app_meas}\\GATe Wide {s}.txt" for s in SEATINGS]
    return [
        {"name": "the model of the sample measurement, for the 5128 target, rig worked out", "query": "Truthear Gate",
         "device": "", "target": SAMPLE_TARGET, "settings": on, "files": files, "groups": mine},
        {"name": "the same, the target's rig chosen as 711, Rig change off", "query": "Truthear Gate", "device": "",
         "target": SAMPLE_TARGET, "rig": "711", "settings": off, "files": files, "groups": mine},
        {"name": "the same for a 43AG target: none matches its rig", "query": "truthear gate", "device": "",
         "target": SAMPLE_TARGET, "rig": "43AG", "settings": on, "files": files, "groups": mine,
         "records": {"Truthear Gate (oratory1990).csv": {"site": "AutoEq (GitHub)", "rig": "711"}}},
        {"name": "the same for a 43AG target, Rig change off: none matches its rig, and no target is adjusted",
         "query": "Truthear Gate", "device": "", "target": SAMPLE_TARGET, "rig": "43AG", "settings": off,
         "files": files, "groups": mine, "averages": False},
        {"name": "earbuds for the 5128 target, Rig change off", "query": "Apple EarPods", "device": "",
         "target": SAMPLE_TARGET, "settings": off, "averages": False},
        {"name": "the measurement in use is a copy of a database's entry: searched again by its fuller name",
         "query": "GATe Wide", "device": "GATe Wide", "target": SAMPLE_TARGET, "auto": True, "settings": on,
         "files": [{"path": p, "text": 8} for p in copies],
         "groups": [{"kind": "measurement", "name": "GATe Wide", "folder": app_meas, "files": copies, "id": "app-wide",
                     "in_app": True, "points": 0}]},
        {"name": "no model typed: the measurement in use's", "query": "  ", "device": "Apple EarPods (EA IEM)",
         "target": HMS_TARGET, "settings": on,
         "files": [{"path": p, "sample": os.path.join(EARPODS, os.path.basename(p))} for p in earpods],
         "groups": [{"kind": "measurement", "name": "Apple EarPods (EA IEM)", "folder": pc_earpods, "files": earpods,
                     "id": "pc-earpods", "in_app": False, "points": 0}]},
        {"name": "offline with nothing downloaded before, the rig ignored", "query": "Apple EarPods", "device": "",
         "target": SAMPLE_TARGET, "rig": "none", "settings": on, "offline": True},
        {"name": "a model no database has", "query": "Zorbex Qa7", "device": "", "target": SAMPLE_TARGET,
         "settings": on},
        {"name": "no model typed and none in use", "query": "", "device": "", "target": "", "settings": on},
        {"name": "while the online lists load", "query": "Truthear Gate", "device": "", "target": SAMPLE_TARGET,
         "settings": on, "loading": True},
    ]


def main():
    with app_copy() as app:
        r = Recording(app)
        with fixed_clock():
            words = r.words()
            scores = r.scores()
            queries = r.queries()
            recorded = [r.case(c) for c in cases()]
            sites = [s["url"] for s in r.sites()]
        data = {**words, "score": scores, "queries": queries, "sites": sites, "texts": r.texts,
                "served": dict(sorted(r.served.items())), "otherwise": OTHERWISE, "cases": recorded}
        # (escaped: the names outside ASCII, as the other fixtures keep them)
        write_fixture(OUT, data, ensure_ascii=True)


if __name__ == "__main__":
    main()
