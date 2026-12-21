"""Records what the app does today with the switcher's actions, as the fixtures the Rust switcher crate's actions are
checked against (rust/switcher/tests/fixtures/actions.json). Run it again after a change to switcher\\core.py's
actions, switcher\\check.py, or the words of ui\\app.py's notices and ui\\devices_screen.py's line:

    ".venv\\Scripts\\python.exe" rust\\tools\\record_switcher_actions_fixtures.py

It works on a temporary copy of the app as the tag python-final has it (fixtures_common.py: never your files,
settings, Equalizer APO or registry), with record_switcher_fixtures.py's case folders, stand-in Equalizer APO folder
and counted profile ids, and calls the app's own functions:
- scenarios: steps on one Switcher (record_switcher_fixtures.py's, and the actions: EQ off for now and its end, a
  device removed and its Undo, a profile updated and its Undo, renamed (its file and the file it was made from) and
  deleted, a profile's file changed or gone, EQ Switcher's settings brought over, read-only settings), hand-made and
  made at random (seeded): after each step its answer, what the listeners were told, the state the screens read,
  switcher.txt's text, settings.json's bytes, the compare file, and the files of the profiles folder and of the
  folder the EQ files came from;
- scenarios decided: the scenarios whose steps go otherwise with the owner's decision of 2026-12-21 (a profile switched
  on ends its device's EQ off for now, as choosing an EQ does; 1.7.17 kept it off until the hotkey), run again with
  that one change put into the copy's switcher (decided()) and recorded the same way;
- check: Benchmark's lines read, the answers said plainly (each kind of finding, with and without APO on the device,
  with the card saying so), sentences joined, the device's one-line answer and its look, and the ids refused before
  Benchmark could run (Benchmark itself is never run: check.py's subprocess is a stand-in that refuses);
- words: the on/off hotkey's notices for each kind of answer.
The case's own folder is written "{TOP}" in what is recorded ("{TOP_JSON}" inside JSON text, "{TOP_REPR}" inside
Python's repr). What raised an error is recorded as {"raises": its type, "words": its words}. The copy goes to the
Recycle Bin at the end.
"""
import json
import os
import random
import time
import types

from fixtures_common import ROOT, app_copy, fixed_clock, from_copy, write_fixture
from record_switcher_fixtures import BUDS, EP, EQ_TEXTS, SPEAKERS, Rec, blob, data_blob, mask, masked

OUT = os.path.join(ROOT, "rust", "switcher", "tests", "fixtures", "actions.json")
GONE = "Headset|USB-C to 3.5mm Headphone Jack Adapter"
ENDPOINTS = [("{5}", "Headset", "EarPods", 1, True), ("{1}", "Headphones", "Buds", 4, True),
             ("{2}", "Headset", "Buds Hands-Free", 4, False), ("{4}", "Speakers", "Realtek", 1, False),
             ("{3}", "Speakers", "Realtek", 4, True), ("{7}", "Zz", "Dongle 10", 1, True)]
OLD = "Preamp: -3 dB\r\nFilter 1: ON PK Fc 1000 Hz Gain 3 dB Q 1\r\n# a note\r\n"
NEW = "Preamp: -5 dB\r\nFilter 1: ON PK Fc 1000 Hz Gain 5 dB Q 1\r\nFilter 2: ON PK Fc 3000 Hz Gain -2 dB Q 2\r\n"
TEXTS = dict(EQ_TEXTS, old=OLD, new=NEW, flat="Preamp: 0 dB\r\n", limit="Preamp: 0.05 dB\r\n",
             over="Preamp: 0.06 dB\r\n")


def failed(e, top):
    return {"raises": type(e).__name__, "words": mask(str(e), top)}


def listing(folder):
    """The names in a folder, sorted (None when it isn't there)."""
    return sorted(os.listdir(folder)) if os.path.isdir(folder) else None


class Actions(Rec):
    """record_switcher_fixtures.py's Rec, with the modules of the check and of the words."""

    def __init__(self, app):
        super().__init__(app)
        from switcher import check
        from ui import app as ui_app, devices_screen
        from_copy(app, check, ui_app, devices_screen)
        self.check, self.ui_app, self.devices_screen = check, ui_app, devices_screen

        def never(*args, **kwargs):
            raise SystemExit(f"Benchmark would have run ({args[0] if args else kwargs}): nothing recorded")
        check.subprocess = types.SimpleNamespace(run=never)


# ---------------------------------------------------------------- scenarios

def imp(file, text, name=None, where="src"):
    return {"do": "import", "file": file, "text": TEXTS[text], "as": name, "where": where}


def add(key, pid, on=True, at=None, last=False):
    return {"do": "add", "key": key, "pid": pid, "on": on, "at": at, "last": last}


def pid(n):
    return f"{n:010x}"


def hand_scenarios():
    """(name, endpoints, playing, steps, APO there) of the scenarios that follow the Python tests' own steps."""
    two = ENDPOINTS[:2]
    old_eq_switcher = {
        "profiles": {"p1": {"name": "EarPods", "file": "EarPods.txt", "filters": 2, "preamp": -26.7,
                            "source": "C:\\Users\\Me\\EarPods.txt", "other": [1]},
                     "gone": {"name": "Lost", "file": "lost.txt"}, "bad": {"name": 5, "file": "x.txt"},
                     "path": {"name": "Path", "file": "C:\\x\\y.txt"}, "sam": {"name": "Samson", "file": "Samson.txt"}},
        "devices": {EP: {"label": "Headset (EarPods)", "guids": ["{5}", "{5}", "-x", 5], "profiles": ["p1", "gone", 5],
                         "active": "p1"},
                    "New|One": {"label": "", "guids": ["{8}"], "profiles": ["sam"], "active": "gone"},
                    "List|x": [1], "Labels|y": {"label": 5, "profiles": "sam"}},
        "hotkey": "Ctrl+Alt+Q", "notify": False}
    # (the updates of "update and undo", by their number, a refused one too: 0 Result, 1 Edited, 2 Again, 3 to 6
    # refused, 7 Result, 8 Result over a file that is gone, 9 Result again, 10 Other's, 11 refused while read-only)
    return [
        ("off for now", ENDPOINTS[:1], "{5}", [
            imp("Mine.txt", "loud", "Mine"), add(EP, pid(1)),
            {"do": "compare", "key": EP}, {"do": "compare", "key": EP},
            {"do": "compare", "key": None}, {"do": "set_active", "key": EP, "pid": pid(1)},
            {"do": "onoff_matched", "on": False}, {"do": "compare", "key": EP}, {"do": "compare_end"},
            {"do": "onoff_matched", "on": True},
            imp("Quiet.txt", "quiet", "Quiet"), add(EP, pid(2), on=False), {"do": "profiles_matched", "on": True},
            {"do": "compare", "key": EP}, {"do": "take_off", "key": EP, "pid": pid(1)},
            {"do": "set_active", "key": EP, "pid": None}, {"do": "compare", "key": EP}, {"do": "compare", "key": EP},
            # (an EQ added while off for now: 1.7.17 keeps it off for now until pressed again; the owner's decision of
            # 2026-12-21 ends it, in scenarios decided)
            imp("Loud.txt", "louder than none", "Loud"), add(EP, pid(3)), {"do": "compare", "key": EP},
            {"do": "compare", "key": EP}, {"do": "compare", "key": EP}, {"do": "profiles_matched", "on": False},
            {"do": "compare", "key": EP}, {"do": "compare_end"},
            imp("Limit.txt", "limit", "Limit"), add(EP, pid(4)), {"do": "compare", "key": EP}, {"do": "compare_end"},
            {"do": "remove_profile", "pid": pid(4)},
            imp("Over.txt", "over", "Over"), add(EP, pid(5)), {"do": "compare", "key": EP},
            {"do": "touch_profile", "pid": pid(5), "how": "delete"}, {"do": "compare", "key": EP},
            {"do": "compare", "key": EP}, {"do": "compare", "key": "nope|x"}, {"do": "compare_end"},
            {"do": "read_only"}, {"do": "compare", "key": EP}, {"do": "set_active", "key": EP, "pid": None},
            {"do": "compare", "key": EP},
        ]),
        ("no profiles to switch on", ENDPOINTS[:1], "{5}", [
            {"do": "compare", "key": None}, {"do": "compare", "key": EP}, {"do": "compare_end"},
        ]),
        ("remove and undo", two, "{5}", [
            imp("Old.txt", "flat", "Old"), {"do": "record", "key": GONE, "label": "Headset (USB-C adapter)",
                                            "guid": "{9}"},
            add(GONE, pid(1)), imp("Buds.txt", "quiet", "Buds EQ"), add(BUDS, pid(2)), add(BUDS, pid(1), on=False),
            {"do": "set_active", "key": BUDS, "pid": None}, {"do": "set_active", "key": BUDS, "pid": pid(1)},
            {"do": "nickname", "key": BUDS, "name": "My buds"},
            {"do": "record", "key": SPEAKERS, "label": "Speakers (Realtek)", "guid": "{4}"},
            # (removals, by their number: 0 the headset (connected), 1 a key with no record, 2 the device Windows no
            # longer lists, 3 the earbuds (hidden); then 4 to 10 below)
            {"do": "remove_device", "key": EP}, {"do": "remove_device", "key": "Nothing|There"},
            {"do": "remove_device", "key": GONE}, {"do": "remove_device", "key": BUDS},
            {"do": "restore_device", "index": 3}, {"do": "restore_device", "index": 2},
            {"do": "restore_device", "index": 2}, {"do": "compare", "key": BUDS}, {"do": "remove_device", "key": BUDS},
            {"do": "remove_profile", "pid": pid(1)}, {"do": "restore_device", "index": 4},
            {"do": "remove_device", "key": BUDS}, {"do": "state", "index": 1, "field": 3, "value": 1},
            {"do": "refresh"}, {"do": "restore_device", "index": 5}, {"do": "remove_device", "key": BUDS},
            {"do": "state", "index": 1, "field": 3, "value": 4}, {"do": "remove_device", "key": BUDS},
            {"do": "endpoints", "list": ENDPOINTS[:1]}, {"do": "refresh"}, {"do": "restore_device", "index": 7},
            {"do": "remove_device", "key": SPEAKERS}, {"do": "playing", "guid": "{1}"},
            {"do": "endpoints", "list": two}, {"do": "refresh"}, {"do": "remove_device", "key": BUDS},
            {"do": "read_only"}, {"do": "restore_device", "index": 9}, {"do": "remove_device", "key": GONE},
        ]),
        ("update and undo", ENDPOINTS[:1], "{5}", [
            imp("Mine.txt", "old", "Mine"), add(EP, pid(1)),
            {"do": "update", "pid": pid(1), "file": "Result.txt", "text": NEW, "source": "abs"},
            {"do": "restore_profile", "pid": pid(1), "index": 0},
            {"do": "update", "pid": pid(1), "file": "Edited.txt", "text": TEXTS["graphic"], "source": None},
            {"do": "update", "pid": pid(1), "file": "Again.txt", "text": TEXTS["crlf"], "source": "Again name.txt"},
            {"do": "restore_profile", "pid": pid(1), "index": 1}, {"do": "restore_profile", "pid": pid(1), "index": 2},
            {"do": "restore_profile", "pid": pid(1), "index": 1},
            {"do": "update", "pid": pid(1), "file": "Bad.txt", "text": TEXTS["refused"], "source": None},
            {"do": "update", "pid": pid(1), "file": "Hello.txt", "text": TEXTS["not an EQ"], "source": None},
            {"do": "update", "pid": "nope", "file": "Result.txt", "text": NEW, "source": None},
            {"do": "update", "pid": pid(1), "file": "Missing.txt", "text": None, "source": None},
            {"do": "update", "pid": pid(1), "file": "Result.txt", "text": NEW, "source": None},
            {"do": "touch_profile", "pid": pid(1), "how": "append"}, {"do": "restore_profile", "pid": pid(1), "index": 7},
            {"do": "touch_profile", "pid": pid(1), "how": "delete"},
            {"do": "update", "pid": pid(1), "file": "Result.txt", "text": NEW, "source": None},
            {"do": "restore_profile", "pid": pid(1), "index": 8},
            {"do": "update", "pid": pid(1), "file": "Result.txt", "text": NEW, "source": None},
            imp("Other.txt", "old", "Other"),
            {"do": "update", "pid": pid(2), "file": "Result2.txt", "text": NEW, "source": "abs"},
            {"do": "remove_profile", "pid": pid(2)}, {"do": "restore_profile", "pid": pid(2), "index": 10},
            {"do": "read_only"}, {"do": "update", "pid": pid(1), "file": "Result.txt", "text": NEW, "source": None},
            {"do": "restore_profile", "pid": pid(1), "index": 9},
        ]),
        ("rename", two, "{5}", [
            imp("First name.txt", "quiet"), imp("EarPods.txt", "loud", where="stand-in"),
            imp("In config.txt", "graphic", where="apo"), imp("Second.txt", "not an EQ"),
            {"do": "write", "where": "src", "file": "Second.txt", "text": "another file"},
            {"do": "write", "where": "profiles", "file": "Taken.txt", "text": "Preamp: 0 dB\n"},
            add(EP, pid(1)), add(BUDS, pid(2)),
            {"do": "rename", "pid": pid(1), "name": "Evening / walk"}, {"do": "rename", "pid": pid(1), "name": "evening / walk"},
            {"do": "rename", "pid": pid(1), "name": "Taken"}, {"do": "rename", "pid": pid(1), "name": "Second"},
            {"do": "rename", "pid": pid(2), "name": "Second"}, {"do": "rename", "pid": pid(3), "name": "Elsewhere"},
            {"do": "rename", "pid": pid(1), "name": "   "}, {"do": "rename", "pid": "nope", "name": "x"},
            {"do": "rename", "pid": pid(1), "name": "  " + "x" * 90 + "  "},
            {"do": "rename", "pid": pid(1), "name": "_compare"}, {"do": "rename", "pid": pid(1), "name": "CON"},
            {"do": "delete_source", "pid": pid(1)}, {"do": "rename", "pid": pid(1), "name": "No file now"},
            {"do": "rename", "pid": pid(2), "name": "EarPods (2)"}, {"do": "rename", "pid": pid(2), "name": "No file now"},
            {"do": "read_only"}, {"do": "rename", "pid": pid(3), "name": "Read-only"},
        ]),
        ("delete", two, "{5}", [
            imp("A.txt", "quiet", "A"), imp("B.txt", "loud", "B"), add(EP, pid(1)), add(EP, pid(2), on=False),
            add(BUDS, pid(1)), {"do": "set_active", "key": EP, "pid": None}, {"do": "set_active", "key": EP, "pid": pid(2)},
            {"do": "compare", "key": BUDS}, {"do": "remove_profile", "pid": pid(1)}, {"do": "remove_profile", "pid": pid(1)},
            {"do": "touch_profile", "pid": pid(2), "how": "delete"}, {"do": "remove_profile", "pid": pid(2)},
        ]),
        ("bring over", ENDPOINTS[:1], "{5}", [
            {"do": "has_profiles_from"},
            {"do": "bring_over", "settings": json.dumps(old_eq_switcher),
             "files": {"EarPods.txt": EQ_TEXTS["crlf"], "Samson.txt": EQ_TEXTS["quiet"], "y.txt": "x"}},
            {"do": "has_profiles_from"}, {"do": "bring_over", "settings": json.dumps(old_eq_switcher), "files": {}},
            {"do": "rename", "pid": "p1", "name": "Renamed"},
        ]),
        ("bring over of the wrong shape", ENDPOINTS[:1], "{5}", [
            {"do": "bring_over", "settings": "[1, 2]", "files": {}},
            {"do": "bring_over", "settings": "{ damaged", "files": {}},
            {"do": "bring_over", "settings": None, "files": {}},
            {"do": "bring_over", "settings": json.dumps({"profiles": [1]}), "files": {}},
            {"do": "bring_over", "settings": json.dumps({"profiles": {}, "devices": {EP: {"guids": ["{6}"]}},
                                                         "notify": 1, "hotkey": 5}), "files": {}},
            {"do": "has_profiles_from"},
        ]),
        ("without APO", ENDPOINTS[:1], "{5}", [
            {"do": "compare", "key": EP}, {"do": "remove_device", "key": EP},
            {"do": "update", "pid": "nope", "file": "Result.txt", "text": NEW, "source": None},
            {"do": "bring_over", "settings": json.dumps(old_eq_switcher), "files": {"EarPods.txt": "Preamp: -1 dB\n"}},
        ], False),
    ]


def random_scenarios(n, seed):
    """Scenarios of steps chosen at random from what the screens, the tray and the hotkeys do."""
    rnd = random.Random(seed)
    keys = [EP, BUDS, SPEAKERS, "Zz|Dongle 10", "nope|x"]
    names = ["Mine", "Evening / walk", "evening / walk", "Taken", "_compare", "", "  x  ", "Second", "A" * 85]
    out = []
    for s in range(n):
        eps = rnd.sample(ENDPOINTS, rnd.randint(1, 4))
        steps, made, removals, updates = [], 0, 0, 0
        for _ in range(rnd.randint(14, 24)):
            p = pid(rnd.randint(1, max(made, 1))) if rnd.random() < 0.9 else "nope"
            key = rnd.choice(keys)
            kind = rnd.choices(["import", "add", "take_off", "set_active", "compare", "compare_end", "remove_device",
                                "restore_device", "update", "restore_profile", "rename", "remove_profile",
                                "touch_profile", "onoff_matched", "profiles_matched", "endpoints", "refresh"],
                               [5, 6, 1, 3, 4, 1, 2, 2, 3, 2, 3, 1, 1, 1, 1, 1, 1])[0]
            if kind == "import":
                text = rnd.choice(["quiet", "loud", "louder than none", "graphic", "crlf", "old", "flat", "refused"])
                steps.append(imp(rnd.choice(["Mine.txt", "A.txt", "B (2).txt", "Second.txt"]), text,
                                 rnd.choice([None, "Mine", "Second", "Taken"])))
                made += text != "refused"
            elif kind == "add":
                steps.append(add(key, p, rnd.random() < 0.6, rnd.choice([None, None, 0, 2]), rnd.random() < 0.2))
            elif kind == "take_off":
                steps.append({"do": "take_off", "key": key, "pid": p})
            elif kind == "set_active":
                steps.append({"do": "set_active", "key": key, "pid": p if rnd.random() < 0.7 else None})
            elif kind == "compare":
                steps.append({"do": "compare", "key": rnd.choice([None, key, key])})
            elif kind == "compare_end":
                steps.append({"do": "compare_end"})
            elif kind == "remove_device":
                steps.append({"do": "remove_device", "key": key})
                removals += 1
            elif kind == "restore_device":
                steps.append({"do": "restore_device", "index": rnd.randrange(removals) if removals else 0})
            elif kind == "update":
                text = rnd.choice(["new", "quiet", "graphic", "refused"])
                steps.append({"do": "update", "pid": p, "file": rnd.choice(["Result.txt", "Edited.txt"]),
                              "text": TEXTS[text], "source": rnd.choice([None, "abs", "Named.txt"])})
                updates += 1
            elif kind == "restore_profile":
                steps.append({"do": "restore_profile", "pid": p, "index": rnd.randrange(updates) if updates else 0})
            elif kind == "rename":
                steps.append({"do": "rename", "pid": p, "name": rnd.choice(names)})
            elif kind == "remove_profile":
                steps.append({"do": "remove_profile", "pid": p})
            elif kind == "touch_profile":
                steps.append({"do": "touch_profile", "pid": p, "how": rnd.choice(["append", "delete"])})
            elif kind in ("onoff_matched", "profiles_matched"):
                steps.append({"do": kind, "on": rnd.random() < 0.5})
            elif kind == "endpoints":
                steps.append({"do": "endpoints", "list": rnd.sample(ENDPOINTS, rnd.randint(0, len(ENDPOINTS)))})
            else:
                steps.append({"do": "refresh"})
        out.append((f"random {s}", eps, rnd.choice([None, "{5}", "{1}", "{4}"]), steps))
    return out


def run_scenario(r, name, eps, playing, steps, apo=True):
    """The steps on one Switcher. After each: its answer, what the listeners were told, the state the screens read,
    and the files (None: as after the step before)."""
    top = r.top()
    conf = r.fake_apo(top)
    src = os.path.join(top, "src")
    os.makedirs(src)
    path = os.path.join(top, "data", "settings.json")
    old_settings = os.path.join(top, "eq switcher", "settings.json")
    old_profiles = os.path.join(top, "eq switcher", "profiles")
    now = {"playing": playing, "eps": list(eps)}
    sw = r.core.Switcher(path, r.apo.Apo(conf if apo else os.path.join(top, "nowhere")),
                         endpoints=lambda: [r.endpoint(e) for e in now["eps"]], playing=lambda: now["playing"])
    told = []
    sw.listeners.append(lambda what, info: told.append([what, dict(info)]))
    own = os.path.join(sw.apo.own, "switcher.txt")
    removals, updates = [], []

    def files():
        return {"switcher": blob(own, top), "settings": blob(path, top), "compare": blob(sw.compare_path(), top),
                "profiles": listing(sw.apo.profiles), "src": listing(src)}
    last = files()
    start = dict(last)
    done = []
    for step in steps:
        told.clear()
        do = step["do"]
        try:
            if do == "import":
                file = {"src": os.path.join(src, step["file"]), "apo": os.path.join(conf, step["file"]),
                        "stand-in": os.path.join(conf, step["file"])}[step["where"]]
                if step["where"] != "stand-in":
                    with open(file, "wb") as fh:  # (the text's own line ends, as the Rust checks write it)
                        fh.write(step["text"].encode("utf-8"))
                answer = sw.import_profile(file, step["as"])
            elif do == "add":
                answer = sw.add_to_device(step["key"], step["pid"], step["on"], step["at"], step["last"])
            elif do == "take_off":
                answer = sw.remove_from_device(step["key"], step["pid"])
            elif do == "set_active":
                answer = sw.set_active(step["key"], step["pid"])
            elif do in ("onoff_matched", "profiles_matched"):
                answer = getattr(sw, f"set_{do}")(step["on"])
            elif do == "nickname":
                answer = sw.set_nickname(step["key"], step["name"])
            elif do == "endpoints":
                now["eps"], answer = list(step["list"]), None
            elif do == "state":
                e = list(now["eps"][step["index"]])
                e[step["field"]] = step["value"]
                now["eps"][step["index"]], answer = tuple(e), None
            elif do == "playing":
                now["playing"], answer = step["guid"], None
            elif do == "refresh":
                answer = sw.refresh()
            elif do == "record":
                sw.s["devices"][step["key"]] = {"label": step["label"], "guids": [step["guid"]], "profiles": [],
                                                "active": None}
                answer = None
            elif do == "write":
                folder = {"src": src, "profiles": sw.apo.profiles}[step["where"]]
                os.makedirs(folder, exist_ok=True)
                with open(os.path.join(folder, step["file"]), "wb") as fh:
                    fh.write(step["text"].encode("utf-8"))
                answer = None
            elif do == "compare":
                got = sw.compare_toggle(step["key"])
                answer = list(got) if got else got
            elif do == "compare_end":
                answer = sw.compare_end()
            elif do == "remove_device":
                answer = sw.remove_device(step["key"])
                removals.append(answer)
            elif do == "restore_device":
                before = removals[step["index"]] if step["index"] < len(removals) else None
                answer = sw.restore_device(before) if before else "no removal"
            elif do == "update":
                file = os.path.join(src, step["file"])
                if step["text"] is not None:
                    with open(file, "wb") as fh:
                        fh.write(step["text"].encode("utf-8"))
                elif os.path.exists(file):
                    os.remove(file)
                source = os.path.abspath(file) if step["source"] == "abs" else step["source"]
                got = sw.update_profile(step["pid"], file, source)
                updates.append(got)
                answer = {"raw": None if got["raw"] is None else data_blob(got["raw"], top),
                          "written": data_blob(got["written"], top), "rec": got["rec"]}
            elif do == "restore_profile":
                before = updates[step["index"]] if step["index"] < len(updates) else None
                answer = sw.restore_profile(step["pid"], before) if before else "no update"
            elif do == "rename":
                answer = sw.rename_profile(step["pid"], step["name"])
            elif do == "remove_profile":
                answer = sw.remove_profile(step["pid"])
            elif do == "touch_profile":
                p = sw.s["profiles"].get(step["pid"])
                file = os.path.join(sw.apo.profiles, p["file"]) if p else None
                if file and step["how"] == "append" and os.path.isfile(file):
                    with open(file, "ab") as fh:
                        fh.write(b"Filter 9: ON PK Fc 200 Hz Gain 1 dB Q 1\r\n")
                elif file and step["how"] == "delete" and os.path.isfile(file):
                    os.remove(file)
                answer = None
            elif do == "delete_source":
                p = sw.s["profiles"].get(step["pid"])
                if p and p.get("source") and os.path.isfile(p["source"]):
                    os.remove(p["source"])
                answer = None
            elif do == "bring_over":
                os.makedirs(old_profiles, exist_ok=True)
                if step["settings"] is not None:
                    with open(old_settings, "wb") as fh:
                        fh.write(step["settings"].encode("utf-8"))
                elif os.path.exists(old_settings):
                    os.remove(old_settings)
                for file, text in step["files"].items():
                    with open(os.path.join(old_profiles, file), "wb") as fh:
                        fh.write(text.encode("utf-8"))
                answer = sw.bring_over(old_settings, old_profiles)
            elif do == "has_profiles_from":
                answer = sw.has_profiles_from(old_settings)
            elif do == "read_only":
                sw.read_only, answer = True, None
            else:
                raise SystemExit(f"unknown step {do}: nothing recorded")
        except (OSError, ValueError) as e:
            answer = failed(e, top)
            if do == "update":
                updates.append(None)
            elif do == "remove_device":
                removals.append(None)
        keys = list(sw.s["devices"])
        state = {
            "listed": sw.listed(), "playing": sw.playing_key,
            "devices": [[d.key, d.connected, d.apo] for d in sw.devices],
            "off": {k: sw.off_level(k) for k in keys}, "cut": {k: sw.profile_cut(k) for k in keys},
            "files": {k: sw.eq_file(k) and os.path.basename(sw.eq_file(k)) for k in keys},
            "names": {k: sw.eq_name(k) for k in keys},
            "profiles": {i: [sw.profile_missing(i), sw.used_by(i), sw.on_for(i)] for i in sw.s["profiles"]},
            "compare": sw.compare, "hidden": list(sw.s["hidden_devices"]),
        }
        record = {"step": dict(step, list=[list(e) for e in step["list"]]) if "list" in step else step,
                  "answer": answer, "told": told, "state": state}
        now_files = files()
        for which, value in now_files.items():
            record[which] = None if value == last[which] else value
        last = now_files
        done.append(masked(record, top))
    return {"name": name, "endpoints": [list(e) for e in eps], "playing": playing, "apo": apo, "start": start,
            "steps": done}


def record_scenarios(r):
    return [run_scenario(r, *s) for s in hand_scenarios() + random_scenarios(12, 2051)]


def decided(core):
    """(1.7.17's add_to_device, the same with the owner's decision of 2026-12-21): a profile switched on (by switch_on, or
    as a device's only one with none on: 1.7.17's own rule) ends its device's EQ off for now, quietly, before 1.7.17's
    code saves, writes switcher.txt and tells, as the new app does."""
    plain = core.Switcher.add_to_device

    def add_to_device(self, key, pid, switch_on=True, at=None, last=False):
        d = self.record(key)
        if d and pid in self.s["profiles"]:
            count = len(d["profiles"]) + (pid not in d["profiles"])
            if switch_on or at is None and d["active"] is None and count == 1:
                self._clear_compare(key)
        return plain(self, key, pid, switch_on, at, last)
    return plain, add_to_device


def record_decided(r, recorded):
    """The scenarios again with the owner's decision; those that go otherwise, by name, with their steps."""
    plain, changed = decided(r.core)
    r.core.Switcher.add_to_device = changed
    try:
        again = [run_scenario(r, *s) for s in hand_scenarios() + random_scenarios(12, 2051)]
    finally:
        r.core.Switcher.add_to_device = plain
    return [{"name": a["name"], "steps": a["steps"]} for a, was in zip(again, recorded) if a["steps"] != was["steps"]]


# ---------------------------------------------------------------- the check

def record_check(r):
    check, top = r.check, r.top()
    conf = os.path.join(top, "apo", "config")
    os.makedirs(os.path.join(conf, "AutoEQ Studio", "profiles"))
    apo = r.apo.Apo(conf)
    ours = os.path.join(conf, "AutoEQ Studio", "switcher.txt")
    there = os.path.join(conf, "AutoEQ Studio", "profiles", "There.txt")
    with open(there, "wb") as fh:
        fh.write(b"Preamp: -1 dB\r\n")
    missing = os.path.join(conf, "AutoEQ Studio", "profiles", "Missing (1).txt")
    other, more = os.path.join(conf, "Loudness.txt"), os.path.join(top, "elsewhere", "Room.txt")
    # (AutoEQ Studio's file in other capitals and with "/": the same file to Windows; the case's folder kept as it is,
    # so it is masked)
    shouted, slashed = os.path.join(conf, "AUTOEQ STUDIO", "SWITCHER.TXT"), conf + "/AutoEQ Studio/switcher.txt"
    pieces = [f"Loading configuration from {apo.config_txt}", f"Loading configuration from {ours}",
              f"Loading configuration from {other}  ", f"Loading configuration from {there}\t",
              f"Loading configuration from {missing}", f"Loading configuration from {more}",
              f"Loading configuration from {shouted}", f"Loading configuration from {slashed}",
              'Matching pattern "{5}; {6}" with device Headset', 'Matching pattern "all" with device x',
              'Matching pattern " all " with device x', 'Matching pattern "" with device x',
              'Matching pattern "Speakers" with devicex', "Loading configuration from ", "Loaded", "Matched",
              "\x00\xff junk", "Loading configuration from C:\\x\u2028y.txt", "12:00:00.001 (TRACE) Loading "
              f"configuration from {other}", "Loading configuration from C:\\a.txt\x1f",
              'Matching pattern "a" with device and Matching pattern "b" with device']
    rnd = random.Random(2052)
    outs = [check_join(pieces)]
    for _ in range(40):
        lines = [rnd.choice(pieces) for _ in range(rnd.randint(0, 8))]
        sep = rnd.choice(["\n", "\r\n", "\r", "\x0b", "\u2028"])
        outs.append(sep.join(lines))
    parsed = [masked([o, check.parse(o)], top) for o in outs]
    founds = [{"loaded": [], "matched": []}, {"loaded": [apo.config_txt], "matched": []},
              {"loaded": [apo.config_txt, ours], "matched": []}, {"loaded": [apo.config_txt, ours], "matched": ["{5}"]},
              {"loaded": [apo.config_txt, ours, there], "matched": ["{5}"]},
              {"loaded": [apo.config_txt, other, ours, there, more], "matched": ["{5}", "x"]},
              {"loaded": [apo.config_txt, other, ours, missing], "matched": ["{5}"]},
              {"loaded": [shouted, other, more], "matched": ["{5}"]},
              {"loaded": [slashed, there], "matched": ["{5}"]},
              {"loaded": [apo.config_txt, ours, other], "matched": []}]
    profiles = [(None, None), ("There", there), ("My IEM", missing), ("Other", there), ("", None), ("Name", None)]
    explained = []
    for found in founds:
        for name, file in profiles:
            for on_device in (True, False):
                for said in (False, True):
                    got = check.explain(apo, found, name, file, on_device, said)
                    explained.append(masked([found, name, file, on_device, said, list(got)], top))
    joins = [[], ["a"], ["a", "b"], ["a.", "b"], ["a!", "b?", "c"], ["x", ""], ["", "y"]]
    joined = [[j, check.join(j)] for j in joins]
    texts = [e[5][1] for e in explained] + [
        "Couldn't read Equalizer APO status: Benchmark tool not found. Install Equalizer APO 1.3 or newer.",
        "APO is using “Truthear GATe (Diffuse field)”: device section found and EQ file loaded. x",
        "“A. B (C)” is selected, but APO isn't loading it (file missing from APO folder)", "a (b) (c).", "“x: y”",
        "x (“a”)", "“a” and “b”: c", "no colon here.", "", "a. b: c", "(a)", "x (a (b))", "x ( a )..",
        "“unclosed (x)", "Couldn't read: a: b"]
    # (the texts as recorded, the case's folder masked: the line is made of the words alone)
    lines = []
    for t in dict.fromkeys(texts):
        for ok in (True, False, None):
            lines.append([t, ok, r.devices_screen.check_line(ok, t), list(r.devices_screen.device_line(ok, t)),
                          list(r.devices_screen.device_line(ok, t, (ok is not False, t)))])
    refused = []
    for guid in ["{5}", "-o C:\\x", "{5}\r\nInclude: x", "", "{a b}", "5", "{" + "a" * 101 + "}", "{\u0665}"]:
        try:
            check.run(r.apo.Apo(conf), guid)
            refused.append([guid, "ran"])
        except OSError as e:
            refused.append([guid, str(e)])
    return {"parse": parsed, "explain": explained, "join": joined, "lines": lines, "refused": refused}


def check_join(lines):
    return "\n".join(lines)


# ---------------------------------------------------------------- the words

def record_words(r):
    App = r.ui_app.App
    out = []
    for hotkey in ("Ctrl+Alt+Space", "", None):
        fake = types.SimpleNamespace(sw=types.SimpleNamespace(s={"onoff_hotkey": hotkey}))
        for name in ("Daily", "", None):
            out.append([hotkey, ["on", name], App.compare_text(fake, ("on", name))])
        for matched in (True, False):
            for louder in (False, True):
                for complete in (True, False):
                    for db in (None, 0.0, -0.0, -4.2, -12.25, -0.05, 3.0):
                        c = {"matched": matched, "db": db, "louder": louder, "complete": complete}
                        out.append([hotkey, ["off", c], App.compare_text(fake, ("off", c))])
    return {"notices": out, "no profiles": r.ui_app.NO_PROFILES}


def record(app):
    r = Actions(app)
    with fixed_clock():
        stamp = time.strftime("%Y-%m-%d %H:%M")
        out = {"stamp": stamp, "scenarios": record_scenarios(r), "check": record_check(r), "words": record_words(r)}
        out["scenarios decided"] = record_decided(r, out["scenarios"])
        return out


def main():
    with app_copy() as app:
        write_fixture(OUT, record(app))


if __name__ == "__main__":
    main()
