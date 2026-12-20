"""Records what the app does today with rigs, as the fixtures the Rust rigs crate is checked against
(rust/rigs/tests/fixtures/rigs.json). Run it again after a change to eq\\rigs.py, eq\\rigmap.py, eq\\rigconv.py or
their data (rigdata.json, rigmap.json):

    ".venv\\Scripts\\python.exe" rust\\tools\\record_rigs_fixtures.py

It works on a temporary copy of the app as the tag python-final has it (fixtures_common.py: never your files,
settings, Equalizer APO or registry), with the tests' small database lists loaded as the app loads them (offline),
and calls the app's own functions:
- the databases as rigs sees them: every database the app knows and one added by address, and the lists' entries,
  with a few made-up ones the tests' lists lack (targets of a database of no known rig, a second form of one AutoEq
  source's model);
- eq.rigs: each name's rig as a file, its database (unit), its rig as a target and its target tag, with no records
  and with a set of records of every kind (the samples' sources.json among them), in no folder and in download
  folders; records of other forms (1.7.17 stopped with an error on some of them), and what it gives once only their
  parts that are texts are kept; the tags of the files in the app and of groups found on this PC;
- eq.rigmap: unit keys, lookups of the lists' entries and of an entry of every database in rigmap.json, the notes
  of the rig tags' tooltips;
- eq.rigconv: the shipped conversions kept, find and find_unit for every pair of rigs, the kinds of device, error
  figures, the same-rig spread, expected_rig_error for every case, the search list's marks, the smoothing, curve_of
  for the samples and for odd texts, the conversion by the curve for the samples, status for targets and
  measurements of every case (Rig change on and off), convert_text and on_grid.
Names and texts reach Python as written here. A folder below the copy's downloads folder is kept as "{DL}" and the
rest of it ("{DLUP}": the downloads folder in capitals), so the Rust test puts its own folder there; the files a
status case reads are written into a folder of their own. A file's text is kept as a sample's name (read as a curve
file is read), the label of a made-up text ("texts": each kept once), or the text itself. Numbers keep 7 places; the
conversions given to convert_text keep every digit (its text depends on them); each status' conversion is kept once
("arrays", by its place there). An array the app copies from its data unchanged is kept as its length and three of
its values. The copy goes to the Recycle Bin at the end (about 40 seconds in all).
"""
import json
import math
import os
import random
import sys

import numpy as np

from fixtures_common import ROOT, app_copy, from_copy, num, nums, write_fixture

OUT = os.path.join(ROOT, "rust", "rigs", "tests", "fixtures", "rigs.json")
AUTOEQ = "https://github.com/jaakkopasanen/AutoEq"
RIG_KEYS = ["711", "5128", "43AG", "HMS"]
ADDED = "https://made-up.squig.link/iems/"

# (entries the tests' lists lack: a target name at a database of no known rig before the same name at a 711 one, a
# second target, and a second form of an AutoEq model whose first form the index keeps)
MADE_UP = [
    {"kind": "target", "name": "Neutral Target", "sub": "Neutral", "tag": "aden (Headphones)",
     "site": "aden (Headphones)", "site_url": "https://aden.squig.link/headphones/"},
    {"kind": "target", "name": "Neutral Target", "sub": "Neutral", "tag": "Super", "site": "Super* Review IEMs",
     "site_url": "https://squig.link/"},
    {"kind": "target", "name": "Bright", "sub": "Preference", "tag": "Precog", "site": "Precogvision",
     "site_url": "https://precog.squig.link/"},
    {"kind": "measurement", "name": "Truthear Gate", "sub": "Filk · over-ear", "tag": "Filk", "site": "AutoEq (GitHub)",
     "site_url": AUTOEQ},
]

HANGOUT = {"site_url": "https://graph.hangout.audio/iem/5128/", "site": "Hangout.Audio IEMs (Crinacle, 5128)"}
# (records of every kind, with the samples' own sources.json)
RECORDS = {
    "Truthear GATe (Hangout 5128) (2).txt": dict(HANGOUT, name="Truthear Gate"),
    "My own name.txt": dict(HANGOUT, name="Truthear Gate"),
    "My target.txt": dict(HANGOUT, name="My target"),
    "Mine.csv": {"site": "your adjusted Harman IE 2019", "rig": "711"},
    "Old mine.csv": {"site": "your adjustments of Harman IE 2019", "rig": "711"},
    "My average (average of 3, 711).txt": {"name": "My average", "site": "average", "rig": "711", "of": ["a", "b"]},
    "Odd One (Super) R.txt": {"site_url": "https://squig.link/", "site": "Super* Review IEMs", "name": "Odd One"},
    "Bloom.txt": {"site_url": "https://bloomaudio.squig.link/", "site": "Bloom Audio", "name": "DUNU Glacier"},
    "Bloom other.txt": {"site_url": "https://bloomaudio.squig.link/", "site": "Bloom Audio", "name": "Not Listed"},
    "Empty record.txt": {},
    "Name only.txt": {"name": "Name only"},
    "AutoEq item.csv": {"site_url": AUTOEQ, "site": "AutoEq (GitHub)", "sub": "oratory1990 · over-ear", "name": "X"},
    "AutoEq rtings.csv": {"site_url": AUTOEQ, "site": "AutoEq (GitHub)", "sub": "rtings · in-ear", "name": "X"},
    "AutoEq someone.csv": {"site_url": AUTOEQ, "site": "AutoEq (GitHub)", "sub": "Someone · in-ear", "name": "X"},
    "AutoEq someone else.csv": {"site_url": AUTOEQ, "site": "AutoEq (GitHub)", "sub": "Someone · over-ear",
                                "name": "X"},
    "Stated rig.txt": {"site_url": "https://made-up.example/", "site": "Made up", "rig": "HMS"},
    "Wrong rig.txt": {"site_url": "https://made-up.example/", "site": "Made up", "rig": "XYZ"},
    "Rig as a number.txt": {"site_url": "https://squig.link/", "site": "Super* Review IEMs", "rig": 711},
    "Unknown database.txt": {"site_url": "https://nowhere.example/x/", "site": "Nowhere", "name": "X"},
    "Model H (HypetheSonics).csv": {"site_url": AUTOEQ, "site": "AutoEq (GitHub)", "sub": "HypetheSonics · over-ear",
                                    "name": "Model H"},
    "Model F (Filk).csv": {"site_url": AUTOEQ, "site": "AutoEq (GitHub)", "sub": "Filk · over-ear", "name": "Model F"},
    "Model U (Unheard).txt": {"site_url": "https://sai.squig.link/", "site": "Unheard Lab headphones",
                              "name": "Model U"},
    "Truthear GATe (Wide Bore Tips) (L800 IEM) L1 copy.txt": {"site_url": "https://listener800.github.io/5128iem.html",
                                                             "site": "listener800 5128 IEMs", "sub": "Truthear",
                                                             "name": "Truthear GATe (Wide Bore Tips)"},
}

# (records of other forms: 1.7.17 stopped with an error on some of them)
HOSTILE = ["x", [1], 5, True, {"site_url": 5, "site": "S"}, {"site_url": "https://squig.link/", "name": 5, "site": "S"},
           {"rig": ["711"], "site": "S"}, {"rig": "711"}, {"rig": "711", "site": 5},
           {"sub": 5, "site_url": AUTOEQ, "site": "A"}, {"site_url": "https://squig.link/", "name": ["x"], "site": "S"},
           {"rig": "711", "site": ""}, {"site_url": 0, "rig": 0, "name": 0, "site": "Z"}]

TEST_NAMES = [
    "Harman IE 2019.txt", "Harman OE 2018 Linear.txt", "Crinacle OE.txt", "IEF Neutral 2020.txt",
    "Sony WH-1000XM5 (Unheard).txt", "Some IEM (Super) L.txt", "Odd One (Super) R.txt", "KZ ZS10 Pro_BK5128_raw.txt",
    "Part 15128-2.txt", "Model 7110.txt", "IEM on a 711.txt", "My own name.txt", "Truthear Gate (Hangout 5128) (2).txt",
    "Neutral HMS target.txt", "IEM 5128 DF.txt", "Test IEM (Fake DB) L1.txt", "unknown.txt", "Mine.csv",
]
TARGET_NAMES = [
    "Harman In-Ear 2019.txt", "Harman over-ear 2018.txt", "Harman OE 2018.txt", "harman ie.txt", "harmanie.txt",
    "Harman 2019 IE.txt", "HARMAN IE 2017.csv", "Harman\nIE.txt", "In-Ear 2017.txt", "In-Ear 2019 x.txt",
    "In-Ear 2018.txt", "hcom.txt", "HPDC v2.txt", "IEM - Something.txt", "Headphone - X.txt", "x IEM - y.txt",
    "711.txt", "7110.txt", "a711.txt", "_711.txt", "-711.txt", "crinacle.txt", "Innerfidelity.txt", "HMS.txt",
    "hms-x.txt", "thmsx.txt", "43ag.txt", "overear.txt", "over-ear.txt", "OE.txt", "toe.txt", "oe2.txt", "o.e.txt",
    "IEF.txt", "ief2.txt", "Diffuse field 5128 -1dB per octave (AutoEq).csv", "HMS II.3 AutoEq in-ear (AutoEq).csv",
    "JM-1.txt", "Diffuse Field Target.csv", "SoundGuys target.txt", "LMG 0.6.txt", "PopAvg-DF Hpcom.txt",
    "Neutral.txt", "Neutral Target.txt", "neutral  TARGET.txt", "Bright.txt", "Bright target", "Harman İE 2019.txt",
    "Harman ıe 2019.txt", "My target\n", "x target\n", "x target\n\n", "TARGET.txt", "target", "Plain.txt", "",
    ".txt", "Harman IE 2019 (B&K 5128).txt", "IEF Preference 2025 (B&K 5128).txt", "Ｈarman IE.txt",
    "Harman\u3000IE.txt", "Harman\x1cIE.txt", "harman ie\u0301.txt", "harman ie\u2163.txt",
]
ODD_NAMES = [
    "", ".txt", "(x).txt", "( ).txt", "Model (A (B)).txt", "Model (EA IEM) L1\n", "Model (EA IEM) L\n",
    "Model (EA IEM) L12\n", "Model (EA IEM)\n", "Model (EA IEM)\u3000L1.txt", "Model (EA IEM)\x1cL1.txt",
    "Model (EA IEM) R\u0130ght.txt", "Model (EA IEM) r\u0131ght.txt", "Model (EA IEM) LEFT.txt", "Model (EA IEM) L\u0661",
    "Model (EA IEM) L\uff11.txt", "Model (EA IEM) L123.txt", "Model (EA IEM) LL.txt", "Model (EA IEM)__-L-_3.txt",
    "Model (EA IEM) - Right.csv", "Model (ea iem) L.txt", "Model ( EA IEM ) L.txt", "Model (Super)(EA IEM).txt",
    "Model (EA IEM) (2).txt", "x43AGy.txt", "HMS.txt", "chms.txt", "hms2.txt", "Innerfidelity HD650.txt",
    "\uff28\uff2d\uff33.txt", "5128.txt", "a5128b.txt", "\u0665\u0661\u0662\u0668.txt", "51285128.txt", "15128 5128.txt",
    "711711.txt", "7711 711.txt", "HMSS.txt", "xhms.txt", "Ｈms.txt", "İHMS.txt", "Model.tar.gz", ".hidden",
    "..dots.txt", "dir\\Model (EA IEM) L.txt", "dir/Model (EA IEM) L.txt", "C:Model (EA IEM) L.txt",
    "Model (L800 IEM) R5.txt", "Model (Hangout 5128) (3).txt", "Model (AutoEq).csv", "Model (Unheard) L.txt",
    "Model (made-up).txt", "Truthear Gate (oratory1990).csv",
]
FOLDER_NAMES = ["Some Model L.txt", "Model (Super) L.txt", "Model (Nothing Known) L.txt", "Model 5128.txt",
                "Truthear Gate (Fahryst).csv", "TRUTHEAR GATE (fahryst).csv", "Truthear Gate (Filk).csv",
                "Truthear Gate (Nobody).csv",
                "Truthear Gate.csv", "Apple EarPods (Innerfidelity).csv", "Apple EarPods (Super Review).csv",
                "Bloom.txt"]
FOLDERS = ["{DL}\\Earphones Archive headphones (5128)", "{DL}/Earphones Archive headphones (5128)/",
           "{DL}\\x\\..\\Unheard Lab headphones", "{DLUP}\\UNHEARD LAB HEADPHONES", "{DL}\\.\\Precogvision\\",
           "C:\\Somewhere else\\Unheard Lab headphones", "{DL}", "{DL}\\Unheard Lab headphones\\more", "",
           "{DL}\\AutoEq (GitHub)", "{DL}\\aden (Headphones)", "{DL}\\made-up.squig.link_iems", "{DL}\\Nothing"]
RANDOM_PARTS = list("abcxyzLR ()-_.0123456789") + [
    "5128", "711", "hms", "43AG", "\u0130", "\u0131", "\u3000", "\x1c", "Left", "Right", "(EA IEM)", "(Super)",
    "(AutoEq)", "target", " Target", ".txt", ".csv", "harman ", "IE", "OE", "over-ear", "in-ear", "crinacle",
    "innerfidelity", "(Fahryst)", "Truthear Gate", "JM-1", "\n"]


def rig_of(r):
    return [r[0], r[1]]


def outcome(fn, *args):
    """fn(*args) (a tuple as a list), or {"error": the type of what it raised}."""
    try:
        got = fn(*args)
    except Exception as e:  # (recorded: the Rust check says what this app does instead)
        return {"error": type(e).__name__}
    return list(got) if isinstance(got, tuple) else got


def fingerprint(xs):
    """An array the app copies from its data unchanged: its length and three of its values."""
    xs = [float(x) for x in xs]
    return [len(xs)] + nums([xs[0], xs[len(xs) // 2], xs[-1]]) if xs else [0]


def cleaned(rec, for_target=False):
    """A record as this app reads it: only its parts that are texts (none when it isn't an object); for a target's
    rig, no record when it has no "site" text."""
    if not isinstance(rec, dict):
        return None
    kept = {k: v for k, v in rec.items() if isinstance(v, str)}
    if for_target and "site" not in kept:
        return None
    return kept


def curve_text(grid, values):
    return "".join(f"{f:.3f}\t{v:.3f}\n" for f, v in zip(grid, values, strict=True))


# ---------------------------------------------------------------- the databases as rigs sees them
def record_env(databases, settings, rigs):
    cfg = settings.with_auto({})
    databases.refresh_now(databases.sites_for(cfg))
    databases.added_site(ADDED)
    made = [dict(it, id=f"made-up-{i}", h=f"made-up-{i}") for i, it in enumerate(MADE_UP, 1)]
    databases.set_items(databases.items() + made)

    def site(s):
        return {"name": s["name"], "short": s["short"], "url": s["url"],
                "rig": list(s["rig"]) if s.get("rig") is not None else None}
    entries = [{k: it[k] for k in ("kind", "name", "sub", "site", "site_url")} for it in databases.items()]
    return {"sites": [site(s) for s in databases.all_sites()], "added": [site(s) for s in databases.added_sites()],
            "entries": entries}


def sample_records(app):
    with open(os.path.join(app.source, "app", "tools", "sample_sources.json"), encoding="utf-8") as fh:
        return json.load(fh)


# ---------------------------------------------------------------- eq.rigs
def record_names(rigs, databases, records):
    names = list(dict.fromkeys(TEST_NAMES + TARGET_NAMES + ODD_NAMES + list(records)))
    for s in databases.all_sites() + databases.added_sites():
        names += [f"Model X ({s['short']}) L1.txt", f"Model X ({s['short']})"]
    for it in databases.items():
        if it["site_url"] == AUTOEQ and it["kind"] == "measurement":
            src = it["sub"].partition(" · ")[0]
            names += [f"{it['name']} ({src}).csv", f"{it['name'].upper()} ({src.lower()}).csv"]
    rnd = random.Random(8)
    names += ["".join(rnd.choice(RANDOM_PARTS) for _ in range(rnd.randint(1, 9))) for _ in range(120)]
    names = list(dict.fromkeys(names))
    out = []
    for key, rec in (("none", {}), ("set", records)):
        for n in names:
            out.append([n, key, {"file": rig_of(rigs.file_rig(n, recorded=rec)), "unit": rigs.file_unit(n, recorded=rec),
                                 "target": rig_of(rigs.target_rig(n, rec)), "tag": rigs.target_tag(n, rec)}])
    return out


def expand(folder, databases):
    return folder.replace("{DLUP}", databases.DOWNLOAD_DIR.upper()).replace("{DL}", databases.DOWNLOAD_DIR)


def record_folders(rigs, databases, records):
    folders = FOLDERS + ["{DL}\\" + databases.folder_name(s["name"]) for s in databases.all_sites()]
    out = []
    for key, rec in (("none", {}), ("set", records)):
        for folder in folders:
            for n in FOLDER_NAMES:
                f = expand(folder, databases)
                out.append([n, folder, key, {"file": rig_of(rigs.file_rig(n, f, rec)), "unit": rigs.file_unit(n, f, rec)}])
    return out


def record_hostile(rigs):
    out = []
    for rec in HOSTILE:
        name = "Hostile (Super) L.txt"
        python = {"file": outcome(rigs.file_rig, name, None, {name: rec}),
                  "unit": outcome(rigs.file_unit, name, None, {name: rec}),
                  "target": outcome(rigs.target_rig, name, {name: rec})}
        clean, clean_target = cleaned(rec), cleaned(rec, True)
        given = {name: clean} if clean is not None else {}
        given_target = {name: clean_target} if clean_target is not None else {}
        kept = {"file": outcome(rigs.file_rig, name, None, given), "unit": outcome(rigs.file_unit, name, None, given),
                "target": outcome(rigs.target_rig, name, given_target)}
        out.append([rec, name, python, kept])
    return out


def record_tags(rigs, textfile, records, databases):
    textfile.write_json(rigs.SOURCES_PATH, records, indent=1)
    state = {"targets": ["Harman IE 2019.txt", "My target.txt", "Mine.csv", "Diffuse Field Target.csv", "Same.txt"],
             "active_target": "", "measurements": [{"name": n, "included": True} for n in (
                 "Truthear GATe (Wide Bore Tips) (L800 IEM) L1.txt", "Truthear Gate (oratory1990).csv",
                 "Odd One (Super) R.txt", "Plain L.txt", "Same.txt")], "device": ""}
    inputs = rigs.inputs_rigs(state)
    hp = os.path.join(databases.DOWNLOAD_DIR, databases.folder_name("Earphones Archive headphones (5128)"))
    groups = [{"kind": "target", "name": "Harman IE 2019", "files": ["C:\\x\\Harman IE 2019.txt"], "folder": "C:\\x"},
              {"kind": "target", "name": "JM-1", "files": [], "folder": "C:\\x"},
              {"kind": "measurement", "name": "Some Model", "files": [os.path.join(hp, "Some Model L.txt")],
               "folder": hp},
              {"kind": "measurement", "name": "Odd One", "files": ["C:\\y\\Odd One (Super) R.txt"], "folder": "C:\\y"},
              {"kind": "measurement", "name": "Model 711", "folder": "C:\\y"}]
    tags = [g["rig"] for g in rigs.library_rigs([dict(g) for g in groups])]
    for g in groups:
        g["files"] = [f.replace(databases.DOWNLOAD_DIR, "{DL}") for f in g.get("files", [])]
        g["folder"] = g["folder"].replace(databases.DOWNLOAD_DIR, "{DL}")
    textfile.write_json(rigs.SOURCES_PATH, {}, indent=1)
    return {"inputs": [state, inputs], "library": [groups, tags]}


# ---------------------------------------------------------------- eq.rigmap
def record_rigmap(rigmap, databases):
    items = [{k: it[k] for k in ("site_url", "name", "sub")} for it in databases.items()]
    for key, u in rigmap.data()["units"].items():
        if key.startswith("autoeq|"):
            _, src, form = key.split("|", 2)
            items.append({"site_url": AUTOEQ, "sub": f"{src} · {form}", "name": "X"})
        else:
            items.append({"site_url": key + "/", "name": "X"})
        items += [{"site_url": key + "/", "name": n} for n in (u.get("entries") or {})]
    items += [{}, {"site_url": None}, {"site_url": "  HTTPS://SQUIG.LINK// ", "name": "Odd One"},
              {"site_url": AUTOEQ + "/tree", "sub": "oratory1990 · in-ear"}, {"site_url": AUTOEQ, "sub": "no dot"},
              {"site_url": AUTOEQ.lower(), "sub": "oratory1990 · in-ear"}, {"rig": "5128", "site_url": "https://squig.link"}]
    return {"items": items, "unit_key": [rigmap.unit_key(it) for it in items],
            "lookup": [outcome(rigmap.lookup, it) for it in items], "site_notes": rigmap.site_notes()}


# ---------------------------------------------------------------- eq.rigconv
def conversion(c, copied=False):
    """A conversion as find, find_by_curve and find_unit give it: what it says, the conversion itself (7 places; a
    fingerprint when the app copies it unchanged, `copied`), and the arrays it copies from the data as fingerprints."""
    if c is None:
        return None
    out = {k: c[k] for k in ("device", "from", "to", "models", "bands", "via", "by_curve", "name", "rig") if k in c}
    out["conversion"] = fingerprint(c["conversion"]) if copied else nums(c["conversion"])
    out["uncertainty"] = fingerprint(c["uncertainty"])
    out["mismatch"] = fingerprint(c["mismatch"])
    return out


def sample_files(app, device):
    folder = os.path.join(app.samples, "measurements", device)
    return [(f, {"sample": f"measurements/{device}/{f}"}) for f in sorted(os.listdir(folder))]


def read_sample(app, rel):
    import textfile
    return textfile.read_fr(os.path.join(app.samples, *rel.split("/")))


def made_texts(grid):
    """The made-up curve files (each kept once in the fixture): curves of 60 or 100 points from 20 Hz to 20 kHz."""
    f60 = [20 * 1000 ** (i / 59) for i in range(60)]
    f100 = [20 * 1000 ** (i / 99) for i in range(100)]
    good = curve_text(f60, [round(3 * math.sin(i / 5), 3) for i in range(60)])
    lines = good.splitlines()
    return {
        "good": good,
        "flat": curve_text(f100, [0.0] * 100),
        "bright": curve_text(f100, [6.0 if f > 3000 else 0.0 for f in f100]),
        "tilt": curve_text(f100, [round(-1.5 * math.log2(f / 1000), 3) for f in f100]),
        "short": curve_text([f for f in f100 if f < 8000], [0.0] * sum(f < 8000 for f in f100)),
        "from 50 Hz": curve_text([f for f in f100 if f > 50], [1.0] * sum(f > 50 for f in f100)),
        "too few points": "".join(lines[i] + "\n" for i in range(0, 60, 4)),
        "commas": good.replace("\t", ","),
        "semicolons and a header": "Frequency;dB\n* made up\n" + good.replace("\t", ";"),
        "a number Python can't read": good + "1.2.3\t5\n",
        "digits of another script": good + "1e\u0663\t4\n2e\u0663\t5\n",
        "a unit separator": good.replace("\t", "\x1f"),
        "an infinite value": good + "2000.5\t1e999\n",
        "an infinite frequency": good + "1e999\t3\n",
        "negative and zero frequencies": "-20\t5\n0\t4\n0.0\t3\n" + good,
        "Windows line ends": good.replace("\n", "\r\n"),
        "old Mac line ends": good.replace("\n", "\r"),
        "one line break of each kind": "\x0b".join(lines[:30]) + "\x0c" + "\u2028".join(lines[30:]),
        "exponents": "".join(f"{f:.3e}\t{v:.2E}\n" for f, v in zip(f60, range(60), strict=True)),
    }


def record_rigconv(rigconv, rigs, settings, textfile, databases, app, records):
    d = rigconv.data()
    grid = [float(x) for x in d["grid"]]
    texts = made_texts(grid)
    out = {"kept": {"pairs": len(d["pairs"]), "units": len(d.get("units", [])), "grid": len(grid)}, "texts": texts}
    devices = ["iem", "headphone", "earbud"]
    out["find"] = [[dev, a, b, conversion(rigconv.find(dev, a, b))] for dev in devices for a in RIG_KEYS
                   for b in RIG_KEYS]
    seen, units = set(), []
    for u in d.get("units", []):
        if (u["unit"], u["from"]) not in seen:
            seen.add((u["unit"], u["from"]))
            units.append([u["unit"], u["from"], conversion(rigconv.find_unit(u["unit"], u["from"]), True)])
    units += [[u, f, conversion(rigconv.find_unit(u, f), True)] for u, f in (("https://squig.link", "HMS"),
                                                                              ("nowhere", "711"), ("", "5128"))]
    out["find_unit"] = units
    maybe = [None] + RIG_KEYS
    out["devices_for"] = [[a, b, rigconv.devices_for(a, b)] for a in maybe for b in maybe]
    names = ["Harman IE 2019.txt", "Harman OE 2018.txt", "Neutral.txt", "Diffuse field 5128 (AutoEq).csv",
             "IEM thing.txt", "x headphone.txt", "on-ear.txt", "earphone.txt", "Harman \u0130E.txt"]
    hints = ["", "Super* Review headphones Truthear", "Earphones Archive IEMs (5128)",
             "C:\\downloads\\Earphones Archive headphones (5128)", "In-Ear Fidelity"]
    out["device_kind"] = {"rigs": maybe, "names": names, "hints": hints,
                          "kinds": [rigconv.device_kind(m, t, n, h) for m in maybe for t in maybe for n in names
                                    for h in hints]}
    bands = [p["bands"] for p in d["pairs"]] + [u["bands"] for u in d["units"][:20]] + [
        {}, None, {"1000-3000": [2, 1]}, {"6000-10000": [1.5, 0.5], "20-200": [9, 9]},
        {"3000-6000": [3.0, 1.5], "10000-16000": [5.0, 3.0]}, {"1000-3000": [0.1, 0.3], "3000-6000": [7.25, 1e-3]}]
    out["error_of"] = [[b, num(rigconv.error_of(b)), num(rigconv.error_of(b, after=False))] for b in bands]
    out["spread"] = {dev: num(rigconv.same_rig_spread(dev)) for dev in ("iem", "headphone", "other")}
    expected = []
    for dev in ("iem", "headphone"):
        for t in maybe:
            for m in maybe:
                for unit in (None, "autoeq|HypetheSonics|over-ear", "https://squig.link", "autoeq|Filk|over-ear",
                             "nowhere"):
                    for enabled in (True, False):
                        e = rigconv.expected_rig_error(dev, t, m, unit, enabled)
                        expected.append([dev, t, m, unit, enabled, {k: num(v) if isinstance(v, float) else v
                                                                    for k, v in e.items()}])
    out["expected"] = expected
    out["page_units"] = rigconv.page_units()
    rnd = random.Random(10)
    curve = [rnd.gauss(0, 4) for _ in grid]
    out["smooth"] = {"curve": nums(curve, None), "smoothed": nums(rigconv.smooth(np.array(curve)))}
    out["curve_of"] = record_curve_of(rigconv, app, texts)
    out["by_curve"] = record_by_curve(rigconv, app, d)
    statuses, arrays = record_status(rigconv, rigs, settings, textfile, databases, app, records, texts)
    out["status"], out["arrays"] = statuses, arrays
    out["convert_text"] = record_convert_text(rigconv, app, grid, statuses)
    values = [rnd.gauss(0, 3) for _ in grid]
    f = [5.0, 10.0, 19.99, 20.0, 20.1, 100.0, 999.999, 1000.0, 20000.0, grid[-1], grid[-1] + 0.5, 30000.0, 0.0, -1.0,
         float("nan"), float("inf")] + [grid[i] for i in range(0, len(grid), 37)] + list(np.geomspace(20, 20000, 30))
    with np.errstate(all="ignore"):
        on = rigconv.on_grid(values, f)
    out["on_grid"] = {"values": nums(values, None), "f": nums(f, None), "out": nums(on)}
    return out


def file_text(app, texts, f):
    """A file's text from its description: a sample by name, a made-up text by label, or the text itself."""
    if "sample" in f:
        return read_sample(app, f["sample"])
    if "made" in f:
        return texts[f["made"]] if f["made"] is not None else None
    return f["text"]


def record_curve_of(rigconv, app, texts):
    cases = []
    for device in sorted(os.listdir(os.path.join(app.samples, "measurements"))):
        cases.append([device, [rel for _, rel in sample_files(app, device)]])
    for t in sorted(os.listdir(os.path.join(app.samples, "targets"))):
        cases.append([t, [{"sample": f"targets/{t}"}]])
    cases.append(["two files", [{"sample": "measurements/Truthear GATe - B&K 5128, 10 seatings/"
                                           "Truthear GATe (Wide Bore Tips) (L800 IEM) L1.txt"}, {"made": "good"}]])
    for label in texts:
        cases.append([label, [{"made": label}]])
    cases += [["Windows and old Mac line ends", [{"made": "Windows line ends"}, {"made": "old Mac line ends"}]],
              ["nothing", []], ["a line of nothing but spaces", [{"text": " \t\n"}]]]
    out = []
    for label, files in cases:
        try:
            got = rigconv.curve_of([file_text(app, texts, f) for f in files])
            res = None if got is None else nums(got)
        except ValueError as e:
            res = {"error": type(e).__name__}
        out.append([label, files, res])
    return out


def record_by_curve(rigconv, app, d):
    """[sample device, kind, from, to, unit, conversion, points cut off the curve's end]."""
    out = []
    for device in sorted(os.listdir(os.path.join(app.samples, "measurements"))):
        texts = [read_sample(app, rel["sample"]) for _, rel in sample_files(app, device)]
        curve = rigconv.curve_of(texts)
        gate = device.startswith("Truthear GATe")
        for p in d["pairs"]:
            if not gate and (p["device"], p["from"], p["to"]) != ("iem", "711", "5128"):
                continue
            for frm, to in ((p["from"], p["to"]), (p["to"], p["from"])):
                out.append([device, p["device"], frm, to, None,
                            conversion(rigconv.find_by_curve(p["device"], frm, to, curve)), 0])
        if gate:
            for p in d["pairs"]:
                for side, frm, to in (("to", p["from"], p["to"]), ("from", p["to"], p["from"])):
                    own = list(((p.get("shape") or {}).get(side) or {}).get("own") or {})
                    if own:
                        out.append([device, p["device"], frm, to, own[0],
                                    conversion(rigconv.find_by_curve(p["device"], frm, to, curve, own[0])), 0])
            out.append([device, "earbud", "711", "5128", None,
                        conversion(rigconv.find_by_curve("earbud", "711", "5128", curve)), 0])
            out.append([device, "iem", "711", "5128", None,
                        conversion(rigconv.find_by_curve("iem", "711", "5128", curve[:-1])), 1])
    return out


def record_status(rigconv, rigs, settings, textfile, databases, app, records, texts):
    """Each case's status: its conversion as an index into `arrays` (each conversion kept once)."""
    gate = sample_files(app, "Truthear GATe - B&K 5128, 10 seatings")
    pods = sample_files(app, "Apple EarPods - B&K 5128")
    astro = sample_files(app, "Astro A20X headset - Gadgetry")
    oratory = sample_files(app, "Truthear Gate - 711 coupler (oratory1990)")
    sets = {
        "GATe": gate, "EarPods": pods, "Astro": astro, "Truthear 711": oratory, "GATe and 711": gate[:1] + oratory,
        "GATe and Astro": gate[:1] + astro[:1], "none": [],
        "flat": [("Model flat (Crinacle 5128) L.txt", {"made": "flat"})],
        "bright": [("Model bright (Crinacle 5128) L.txt", {"made": "bright"})],
        "short": [("Model short (Crinacle 5128) L.txt", {"made": "short"})],
        "headphones folder": [("Some Model L.txt", {"dl": "Earphones Archive headphones (5128)", "made": None})],
        "headphones folder, read": [("Some Model L.txt", {"dl": "Earphones Archive headphones (5128)", "made": "tilt"})],
        "HypetheSonics": [("Model H (HypetheSonics).csv", {"made": "tilt"})],
        "Filk": [("Model F (Filk).csv", {"made": "bright"})],
        "Unheard": [("Model U (Unheard).txt", {"made": "tilt"})],
        "a rig named in the name": [("KZ ZS10 Pro_BK5128_raw.txt", {"made": "tilt"})],
        "a guess, then a sure one": [("Model flat (Crinacle 5128) L.txt", {"made": "flat"})] + gate[:1],
        "a record without words, in an IEM database's folder": [("Name only.txt", {"dl": "Earphones Archive IEMs (5128)",
                                                                                   "made": "tilt"})],
    }
    targets = ["Diffuse field 5128 -1dB per octave (AutoEq).csv", "HMS II.3 AutoEq in-ear (AutoEq).csv",
               "Harman IE 2019.txt", "Harman OE 2018.txt", "Neutral HMS target.txt", "Plain.txt", "JM-1.txt",
               "Mine.csv"]
    cases = [(t, s, "set", True) for t in targets for s in ("GATe", "Truthear 711", "GATe and 711", "none")]
    cases += [(t, s, "none", True) for t in targets[:5] for s in ("EarPods", "Astro", "GATe and Astro")]
    cases += [("Harman IE 2019.txt", s, "none", True) for s in ("flat", "bright", "short", "a rig named in the name",
                                                              "a guess, then a sure one")]
    cases += [("Neutral HMS target.txt", s, "none", True) for s in ("headphones folder", "headphones folder, read")]
    cases += [("Neutral HMS target.txt", "a record without words, in an IEM database's folder", "set", True)]
    cases += [(t, s, "set", e) for t in ("Harman OE 2018.txt", "Diffuse field 5128 -1dB per octave (AutoEq).csv",
                                         "Harman IE 2019.txt")
              for s in ("HypetheSonics", "Filk", "Unheard") for e in (True, False)]
    cases += [("Harman IE 2019.txt", "GATe", "none", False), ("JM-1.txt", "EarPods", "set", True),
              ("Mine.csv", "Truthear 711", "none", True)]
    out, arrays = [], []
    for n, (target, set_name, key, enabled) in enumerate(cases):
        textfile.write_json(rigs.SOURCES_PATH, records if key == "set" else {}, indent=1)
        folder = os.path.join(app.base, "cases", str(n))
        paths = []
        for name, where in sets[set_name]:
            at = os.path.join(databases.DOWNLOAD_DIR, where["dl"]) if "dl" in where else folder
            os.makedirs(at, exist_ok=True)
            path = os.path.join(at, name)
            text = file_text(app, texts, where)
            if text is not None:
                with open(path, "w", encoding="utf-8", newline="") as fh:
                    fh.write(text)
            paths.append(path)
        cfg = settings.with_auto({"rig_convert": {"enabled": enabled}})
        st = rigconv.status(cfg, os.path.join(app.top, "Targets", target), paths)
        rec = {k: v for k, v in st.items() if k not in ("conversion", "uncertainty", "mismatch")}
        if "conversion" in st:
            kept = nums(st["conversion"])
            if kept not in arrays:
                arrays.append(kept)
            rec["conversion"] = arrays.index(kept)
            rec["uncertainty"] = fingerprint(st["uncertainty"])
            rec["mismatch"] = fingerprint(st["mismatch"])
        files = [[name, dict(where)] for name, where in sets[set_name]]
        out.append([target, set_name, files, key, enabled, rec, st])
    textfile.write_json(rigs.SOURCES_PATH, {}, indent=1)
    return out, arrays


def record_convert_text(rigconv, app, grid, statuses):
    convs = []
    for _target, _set, _files, _key, _enabled, _rec, st in statuses:
        if st.get("conversion") and len(convs) < 2 and st["conversion"] not in convs:
            convs.append(st["conversion"])
    rnd = random.Random(12)
    made = [rnd.gauss(0, 2) for _ in grid]
    odd = ("Frequency,Raw\n* a comment\n20,1\n20.5\t2\n  100 , 3 , x\n,1000 5\n1000;5\n0 4\n-5 3\nnan 2\ninf 1\n"
           "-inf 0\n1e3 -2\n1E4\t-3\n2_000 1\n\u0661\u0660\u0660 2\n5000 nan\n6000 inf\n7000\n\n8000 1.0005\n"
           "9000 0.0625\n25000 1\r\n10 2\r30 3\x0b40 4\x1c50\x1f5\u2028")
    df = {"sample": "targets/Diffuse field 5128 -1dB per octave (AutoEq).csv"}
    hms = {"sample": "targets/HMS II.3 AutoEq in-ear (AutoEq).csv"}
    zero = [0.0] * len(grid)
    cases = [[df, convs[0]], [hms, convs[-1]], [df, zero], [{"text": odd}, made], [{"text": odd}, convs[0]],
             [{"text": "1000 1\n"}, zero], [{"text": ""}, made]]
    out = []
    for f, conv in cases:
        text = read_sample(app, f["sample"]) if "sample" in f else f["text"]
        out.append([f, nums(conv, None), rigconv.convert_text(text, conv)])
    return out


def main():
    if sys.argv[1:]:
        raise SystemExit(__doc__)
    with app_copy() as app:
        from eq import databases, rigconv, rigmap, rigs, settings
        import textfile
        from_copy(app, databases, rigconv, rigmap, rigs, settings, textfile)
        env = record_env(databases, settings, rigs)
        records = dict(sample_records(app), **RECORDS)
        env["records"] = records
        conv = record_rigconv(rigconv, rigs, settings, textfile, databases, app, records)
        conv["status"] = [s[:6] for s in conv["status"]]
        write_fixture(OUT, {
            "env": env,
            "names": record_names(rigs, databases, records),
            "folders": record_folders(rigs, databases, records),
            "hostile": record_hostile(rigs),
            "tags": record_tags(rigs, textfile, records, databases),
            "rigmap": record_rigmap(rigmap, databases),
            "rigconv": conv,
        })


if __name__ == "__main__":
    main()
