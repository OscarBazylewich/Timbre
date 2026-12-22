"""Records the files that AutoEQ Studio 1.7.17 leaves on a PC, made by its own savers on a made-up setup, as the fixture
of the take-over's tests (web/tests/e2e/takeover/left-by-1.7.17.json). Run it again after a change to it:

    ".venv\\Scripts\\python.exe" -X utf8 -B rust\\tools\\record_takeover_fixtures.py

It works on a temporary copy of the app as the tag python-final has it (fixtures_common.py: never your files, settings,
Equalizer APO or registry), in a folder laid out as an e2e test's session: studio\\ (your files, data\\, downloads\\),
home\\, apo\\config\\. Everything in it is made up; names have accents, an emoji and quotes. Three parts:

- "full": a setup with everything 1.7.17 can leave: the settings with every key it writes and one it doesn't know,
  profiles and devices with their order, names of yours, an EQ that is off, a removed device; Make an EQ's settings;
  History (NaN, older methods); EQs to compare; where your files came from; the online lists, squig.link's list, a
  database marked list-only, a downloaded curve, This PC's search, the run times; Saved EQs of every text format;
  switcher.txt, _compare.txt and config.txt with its backup; damaged files set aside (.bad); a backup; the log.
- "older": settings of older versions, as 1.7.17 finds them (each old form named where it is made below).
- "configs": config.txt in other encodings and line ends: as it was, with AutoEQ Studio added and taken out again.

Each of "full" and "older" also has "holds": what 1.7.17 shows of these files, read by its own readers.
A file is kept as its text, or as its bytes gzipped (base64). The folder's own path in a text is {SESSION} ({SESSION/}
in JSON's escapes, {session/} in small letters too, as library.json's keys have it), so no path of this PC is kept; the
recorder stops when one is left. Files dated now by their reader's rules (list_only.json, listen.json's "used") hold
FIXED_TIME, which the test replaces.
"""
import base64
import gzip
import json
import os
import sys
import tempfile

import fixtures_common as kit
from fixtures_common import FIXED_TIME, ROOT, app_copy, fixed_clock, from_copy, write_fixture

OUT = os.path.join(ROOT, "web", "tests", "e2e", "takeover", "left-by-1.7.17.json")
# (your files' time: whole seconds, which a .zip and library.json keep exactly)
MTIME = 1795000000
EMOJI = "\U0001f3a7"


def guid(n):
    return "{%08x-aaaa-4bbb-8ccc-dddddddddddd}" % n


def curve(height, at=3000.0, points=48, sep="\t", comma=False):
    """A measurement as a file has it: a bell of `height` dB at `at` Hz on 70 dB."""
    import math
    out = []
    for i in range(points):
        hz = 20 * 1000 ** (i / (points - 1))
        db = 70 + height * math.exp(-(math.log2(hz / at) / 0.7) ** 2)
        line = f"{hz:.2f}{sep}{db:.2f}"
        out.append(line.replace(".", ",") if comma else line)
    return "\n".join(out) + "\n"


def peak(freq, gain, q=1.0, kind="PK", **more):
    return dict({"type": kind, "freq": freq, "gain": gain, "q": q, "enabled": True}, **more)


def put(path, raw):
    """A file of yours, or a damaged one: 1.7.17 doesn't write these itself."""
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as fh:
        fh.write(raw.encode("utf-8") if isinstance(raw, str) else raw)
    return path


# ---------------------------------------------------------------- the session's folders
def places(session):
    j = lambda *p: os.path.join(session, *p)
    return {"AUTOEQSTUDIO_ROOT": j("studio"), "AUTOEQSTUDIO_DATA": j("studio", "data"), "USERPROFILE": j("home"),
            "HOME": j("home"), "APPDATA": j("home", "AppData", "Roaming"), "LOCALAPPDATA": j("home", "AppData", "Local"),
            "AUTOEQSTUDIO_DOCUMENTS": j("home", "Documents"), "AUTOEQSTUDIO_DOWNLOADS": j("home", "Downloads"),
            "AUTOEQSTUDIO_APO_CONFIG": j("apo", "config"), "AUTOEQSTUDIO_APO_INSTALL": j("apo"),
            "AUTOEQSTUDIO_OLD_SETTINGS": j("old", "settings.json")}


def make_folders(session):
    for folder in (places(session)[k] for k in ("AUTOEQSTUDIO_DATA", "APPDATA", "LOCALAPPDATA",
                                                "AUTOEQSTUDIO_DOCUMENTS", "AUTOEQSTUDIO_DOWNLOADS",
                                                "AUTOEQSTUDIO_APO_CONFIG")):
        os.makedirs(folder, exist_ok=True)


def without_paths(text, session):
    """The session's own path in a text as its marks."""
    slashed = lambda p: json.dumps(p)[1:-1]
    for real, mark in ((slashed(session), "{SESSION/}"), (slashed(os.path.normcase(session)), "{session/}"),
                       (session, "{SESSION}")):
        text = text.replace(real, mark)
    return text


def snapshot(session):
    """Every file of the session: [{"path", "text" or "gz", "mtime" (your files' and downloads' only)}]."""
    name = kit.STARTED_ENV.get("USERNAME") or ""
    out = []
    for d, _subs, names in os.walk(session):
        for n in names:
            path = os.path.join(d, n)
            rel = os.path.relpath(path, session)
            with open(path, "rb") as fh:
                raw = fh.read()
            one = {"path": rel}
            try:
                one["text"] = without_paths(raw.decode("utf-8"), session)
                left = one["text"]
            except UnicodeDecodeError:
                one["gz"] = base64.b64encode(gzip.compress(raw, 9, mtime=0)).decode("ascii")
                left = raw.decode("latin-1")
            for private in filter(None, (name, name[:6] + "~", os.path.basename(session))):
                if private.lower() in left.lower():
                    raise SystemExit(f"{rel} has {private!r} in it: nothing recorded")
            if int(os.path.getmtime(path)) == MTIME:
                one["mtime"] = MTIME
            out.append(one)
    return sorted(out, key=lambda f: f["path"])


def dated(folder):
    """Every file of the folder dated MTIME (library.json keeps the times)."""
    for d, _subs, names in os.walk(folder):
        for n in names:
            os.utime(os.path.join(d, n), (MTIME, MTIME))


# ---------------------------------------------------------------- the parts of 1.7.17
class App:
    """The copy's own modules, their folders the session's."""

    def __init__(self, app, session):
        import paths
        paths.locate()
        import backup
        import start
        import textfile
        from eq import autoset, databases, exports, history, inputs, library, listening, rigs, service, settings
        from switcher import core, devices
        from ui import features
        from_copy(app, paths, backup, start, textfile, autoset, databases, history, inputs, library, listening, rigs,
                  settings, exports, service, core, devices, features)
        self.__dict__.update(paths=paths, backup=backup, start=start, textfile=textfile, autoset=autoset,
                             databases=databases, exports=exports, history=history, inputs=inputs, library=library,
                             listening=listening, rigs=rigs, settings=settings, service=service, core=core, devices=devices,
                             features=features, session=session, endpoints=[], playing=None,
                             files_folder="D:\\Meine \u201cDateien\u201d")
        if not history.PATH.startswith(session) or not paths.apo_folders()[1].startswith(session):
            raise SystemExit("the copy's folders are not the session's: nothing recorded")
        self.any_filter = {"rig": "", "form": "", "site": "", "sure": False, "dl": False}  # (ui\picker.py's ANY)
        with open(os.path.join(app.top, "app", "ui", "picker.py"), encoding="utf-8") as fh:
            if f"ANY = {json.dumps(self.any_filter).replace('false', 'False')}" not in fh.read():
                raise SystemExit("ui\\picker.py's ANY isn't the one here: nothing recorded")

    def at(self, *rel):
        return os.path.join(self.session, *rel)

    def switcher(self):
        """A start's switcher over the settings, its devices stand-ins."""
        install, config = self.paths.apo_folders()
        return self.core.Switcher(self.paths.SETTINGS, self.core.Apo(config, install),
                                  endpoints=lambda: list(self.endpoints), playing=lambda: self.playing)


# ---------------------------------------------------------------- the full setup
HEADSET, SPEAKERS = "Headset|EarPods", "Lautsprecher|Realtek(R) Audio"
PHONES = f"Kopfh\u00f6rer|B\u00fcro \u201cXM5\u201d {EMOJI}"
OLD_DAC, GONE = "Headphones|Old DAC", "Headphones|Sold & \"gone\""
CONFIG = ("# K\u00f6pfh\u00f6rer, set by hand\r\nPreamp: -6 dB\r\nInclude: Bass \u201cwarm\u201d.txt\r\n"
          "# Include: Treble.txt\r\nInclude: example.txt\r\n\r\n")
EQ_TEXT = ("Preamp: -3.5 dB\r\nFilter 1: ON PK Fc 105 Hz Gain 3.2 dB Q 0.70\r\n"
           "Filter 2: ON HSC Fc 8000 Hz Gain -2 dB Q 0.707\r\nFilter 3: OFF PK Fc 3000 Hz Gain 1 dB Q 2\r\n")


def make_profiles(a, sw):
    """Profiles of every kind of file that Import takes; each one's "From" is a made-up place."""
    files = {
        "Day \u00e9t\u00e9": EQ_TEXT,
        "Night": "Preamp: -1 dB\nFilter 1: ON PK Fc 60 Hz Gain 1 dB Q 1\n",
        f"\u65e5\u672c\u8a9e {EMOJI}": "\ufeff" + EQ_TEXT.replace("-3.5", "-4"),
        "Deep (UTF-16)": EQ_TEXT.replace("-3.5", "-7,25").replace("3.2 dB", "7,25 dB").encode("utf-16"),
        "Sliders": "GraphicEQ: 20 -1; 100 2.5; 1000 0; 10000 -3\n",
        "Lost file": "Preamp: 0 dB\nFilter 1: ON PK Fc 500 Hz Gain -1 dB Q 1\n",
    }
    ids = {}
    for i, (name, raw) in enumerate(files.items()):
        path = put(a.at("import", name + ".txt"), raw)
        with fixed_clock(FIXED_TIME - 86400 * (20 - i)):
            ids[name] = sw.import_profile(path)
            sw.update_profile(ids[name], path, source=f"D:\\EQs\\{name}.txt")
    with fixed_clock(FIXED_TIME - 86400 * 9):
        path = put(a.at("import", "Night.txt"), files["Night"])
        ids["Night (2)"] = sw.import_profile(path)
        sw.update_profile(ids["Night (2)"], path, source="D:\\EQs\\Night.txt")
    sw.rename_profile(ids["Day \u00e9t\u00e9"], f"Tag \u201c+6\u201d: \u00e9t\u00e9/{EMOJI}")
    os.remove(os.path.join(sw.apo.profiles, sw.profiles()[ids["Lost file"]]["file"]))  # (deleted in Explorer)
    return ids


def make_switcher(a):
    """settings.json, switcher.txt, the profiles and config.txt."""
    e = a.devices.Endpoint
    act, away, gone = a.devices.ACTIVE, a.devices.UNPLUGGED, a.devices.NOT_PRESENT
    put(a.paths.SETTINGS, '{"cut off')  # (a damaged file: 1.7.17 keeps it as settings.json.bad and starts anew)
    put(os.path.join(os.environ["AUTOEQSTUDIO_APO_CONFIG"], "config.txt"), CONFIG.encode("cp1252"))
    sw = a.switcher()
    if not sw.hold or not os.path.isfile(a.paths.SETTINGS + ".bad"):
        raise SystemExit("the damaged settings were not set aside: nothing recorded")
    old_dac = e(guid(4), "Headphones", "Old DAC", away, True)
    sold = e(guid(5), "Headphones", 'Sold & "gone"', gone, False)
    speakers = e(guid(2), "Lautsprecher", "Realtek(R) Audio", act, True)
    phones = [e(guid(3), "Kopfh\u00f6rer", PHONES.split("|")[1], act, True),
              e(guid(33), "Headset", PHONES.split("|")[1] + " Hands-Free", act, False)]
    headset = e(guid(1), "Headset", "EarPods", act, True)
    # (seen one after the other, so their order in the file is no order by name)
    for now in ([old_dac], [old_dac, speakers], [old_dac, speakers, *phones], [old_dac, sold, speakers, *phones, headset]):
        a.endpoints = now
        sw.refresh(quiet=True)
    a.playing = guid(1)
    sw.refresh(quiet=True)
    ids = make_profiles(a, sw)
    day, night, jp, deep = ids["Day \u00e9t\u00e9"], ids["Night"], ids[f"\u65e5\u672c\u8a9e {EMOJI}"], ids["Deep (UTF-16)"]
    for pid in (day, deep, night):
        sw.add_to_device(HEADSET, pid)
    sw.set_active(HEADSET, day)
    sw.add_to_device(PHONES, jp)
    sw.add_to_device(PHONES, ids["Sliders"], switch_on=False)
    sw.add_to_device(OLD_DAC, night)
    sw.add_to_device(OLD_DAC, ids["Lost file"], switch_on=False)
    sw.add_to_device(SPEAKERS, deep)
    sw.set_active(SPEAKERS, None)  # (off: its last EQ is kept, and it plays at that EQ's loudness)
    sw.set_nickname(PHONES, f"  Mein \u201cB\u00fcro\u201d {EMOJI}  ")
    sw.set_nickname(OLD_DAC, "old dongle")
    sw.remove_device(GONE)
    a.endpoints = [e for e in a.endpoints if e.guid != guid(4)]  # (no longer in Windows' list: kept for its profiles)
    sw.refresh(quiet=True)
    sw.set_profiles_matched(True)
    sw.compare_toggle(HEADSET)  # (the on/off hotkey, off and on: _compare.txt)
    sw.compare_toggle(HEADSET)
    sw.add_to_apo()
    for key, value in {
        "notify": False, "hotkey": "Meta+Shift+9", "onoff_hotkey": "Media Next", "autostart": True, "offline": True,
        "told_tray": True, "page": "eq", "files_folder": a.files_folder,
        "graph": {"view": "rel", "y": "40", "channels": True, "hidden": ["target", "pin:Forum \u201cEQ\u201d"]},
        "listen": {"src": "tone", "vol": -33, "lm": False, "tone_from": 100, "tone_to": 9000, "tone": 0.25},
        "picker": {"target": dict(a.any_filter), "measurement": dict(a.any_filter, rig="5128", form="iem", dl=True)},
        "make_way": "hand", "live_graph": False, "live_graph_place": [40, 60, 520, 330],
        "a later version": {"kept": [1, 2.5, None, "\u00e9 \" \\ \u2028"], "on": True},
    }.items():
        sw.set(key, value)
    return sw, ids


def make_features(a, sw):
    """Settings › Features: Custom, with a value put aside for each hidden part (ui\\eq_page_kept.py's own forms)."""
    class Page:  # (Make an EQ as features.py sees it: its values, put aside and given back)
        def adjust(self):
            return {"tilt": -0.5, "bass_gain": 4.0, "bass_freq": 105, "bass_q": 0.707, "halftilt_gain": 0.0,
                    "halftilt_freq": 630, "ear_gain": 0.0, "ear_freq": 3000, "ear_q": 1.0, "treble_gain": 0.0,
                    "treble_freq": 2500, "treble_q": 0.42, "air_gain": 0.0, "air_freq": 10000, "air_q": 0.707}

        def give(self, _mine):
            pass
    page = Page()
    a.features.load(sw.s, sw)
    a.features.keep("eq adjust", "adjust", page.adjust, page.give)
    a.features.choose(sw, "custom", ["history", "manual", "settings", "trace", "graph_views", "compare", "edit_profile",
                                     "all_results", "sources", "other_meas", "update_profile"], True)
    a.features._holders.clear()
    if "eq adjust" not in sw.s.get("features_kept", {}):
        raise SystemExit("the hidden feature's value was not put aside: nothing recorded")


def make_files(a):
    """Your targets and measurements, and where they came from."""
    phone = "T\u00eate \u201cX\u201d 7"
    a.inputs.add_files("target", [("Test target.csv", curve(9, 2000)), ])
    a.inputs.add_files("target", [("Ziel (Komma).txt", "Frequenz;dB\n" + curve(5, 2500, sep=";", comma=True))])
    names = a.inputs.add_files("measurement", [(f"{phone} L.txt", curve(4)), (f"{phone} R.txt", curve(5))])
    other = a.inputs.add_files("measurement", [(f"{phone} L.txt", curve(6)), (f"{phone} R.txt", curve(7))])
    average = a.inputs.add_file("measurement", "Average \u00f8.txt", curve(5.5))
    # (put there in Explorer, as Notepad saves it: UTF-16)
    put(os.path.join(a.inputs.MEAS_DIR, "Notepad.txt"), curve(3).replace("\n", "\r\n").encode("utf-16"))
    db = a.databases
    db.refresh_now([db.find_site("https://graph.hangout.audio/iem/5128/")])
    entry = next(it for it in db.items() if it["name"] == "Truthear Gate")
    a.rigs.record_source(names, entry)
    a.rigs.record_source([average], {"name": average, "site": "average", "rig": "711", "of": [
        f"{phone} L", "Truthear Gate (Hangout 5128)"]})
    a.rigs.record_source(["Ziel (Komma).txt"], {"site": f"{a.rigs.ADJUSTED}Test target", "rig": "5128"})
    dated(a.paths.TARGETS)
    dated(a.paths.MEASUREMENTS)
    return phone, names, other + [average, "Notepad.txt"]


def make_eq_settings(a, excluded):
    put(a.settings.PATH, "[1, 2")  # (a damaged one: kept as settings.json.bad)
    a.settings.load()
    cfg = a.settings.with_auto({
        "eq_app": "apo", "files": {"active_target": "Test target.csv", "excluded": excluded},
        "site": {"sample_rate": 44100},
        "scoring": {"band_hz": [20, 12000], "pick": "lowest", "ear_db": 0.4},
        "best_fit": {"filter_counts": [1, 2, 3], "gain_max": [6.5, 9], "q_max": [2, 4]},
        "export": {"apo": True, "poweramp": True, "uapp": True}, "performance": {"cores": 2},
        "rig_convert": {"enabled": False}, "library": {"folders": ["%USERPROFILE%\\Downloads"]},
        "databases": {"disabled": ["AutoEq (GitHub)", "HBB", "Gone database"],
                      "enabled": ["Super* Review (headphones)"], "extra": ["https://messungen.example/k\u00f6pfe/", "https://off.example/"],
                      "extra_off": ["https://off.example/"]},
        "history": {"keep": "all", "eqd_before": True},
        "auto": {"enabled": True, "manual": ["best_fit.filter_counts", "best_fit.gain_max", "best_fit.q_max",
                                             "scoring.band_hz.1", "scoring.pick", "scoring.ear_db"]},
        "a later version": {"kept": ["\u00e9", 1.5]},
    })
    # (the rest follows the measurement, as Make an EQ has it once it is open: ui\eq_page_graph.py's refresh_auto)
    for _ in range(3):
        analysis = a.service.call("/api/analysis", {"settings": cfg})
        values = a.service.call("/api/auto", {"settings": cfg, "analysis": analysis})["values"]
        for path, value in values.items():
            if path not in cfg["auto"]["manual"]:
                a.settings.set_path(cfg, path, value)
    a.settings.save(cfg)
    if a.settings.load() != cfg:
        raise SystemExit("Make an EQ's settings are not read back as they were saved: nothing recorded")
    return cfg


def make_history(a, phone, names):
    put(a.history.PATH, '[{"key": "cut')  # (kept as history.json.bad)
    a.history.entries()
    nan = float("nan")
    base = {"device": phone, "target": "Test target", "target_file": "Test target.csv", "meas_files": names,
            "adjust": a.settings.DEFAULTS["target_adjust"], "rig_convert": True, "band": [20, 10000]}
    entries = [
        # (methods of older versions: the website's own AutoEQ in its two forms)
        dict(base, key="1-1-site-aaaa1111", base="1-1-site", mode="site_sweep", saved=True, label="4 rows \u00b7 20\u201315000 Hz",
             filters=[peak(105, 3.0, 0.7, "LSQ"), peak(2500, -4.1, 2)], rms=0.62, preamp=-3.1, n_filters=2,
             site={"rows": 4, "freq_low": 20, "freq_high": 15000}, result={"rows": 4, "q_min": 0.5, "q_max": 2}),
        dict(base, key="1-2-site-bbbb2222", base="1-2-site", mode="site_single", saved=False, label="6 rows",
             filters=[peak(300, 2)], rms=nan, preamp=-2.0, n_filters=1, result={"rows": 6, "rms": nan, "note": None}),
        dict(base, key="2-1-hand-cccc3333", base="2-1-hand", mode="manual", saved=True, device="IE 900 \u201cneu\u201d",
             label="your filters \u00b7 2 filters (edited)", target="Ziel (Komma)", target_file="Ziel (Komma).txt",
             meas_files=["Gone L.txt"], filters=[peak(60, 5.5, 0.6), peak(9000, -3, 4, enabled=False)], rms=0.415,
             preamp=-5.5, n_filters=1, result={"source": "Day \u00e9t\u00e9"}),
        dict(base, key="3-1-0-dddd4444", base="3-1-0", mode="best_fit", saved=True,
             label="3 filters, Q \u2264 4, gain \u2264 +6.5 dB", filters=[peak(3000, 4.51, 1.234), peak(120, 2),
                                                                           peak(10000.5, -6.25, 3.75, "HSQ")],
             rms=0.31, preamp=-4.62, n_filters=3, result={"n_filters": 3, "q_max": 4, "gain_max": 6.5, "ear": 0.2}),
        dict(base, key="3-2-g-eeee5555", base="3-2-g", mode="best_fit", saved=False, label="Graphic EQ: 3 bands",
             filters=[peak(100, 1), peak(1000, -1), peak(10000, 2)], rms=1.05, preamp=-2.0, n_filters=3,
             result={"engine": "graphic", "layout": "bands", "n_filters": 3, "gain_min": -12, "gain_max": 12, "step": 1}),
    ]
    for i, e in enumerate(entries):
        with fixed_clock(FIXED_TIME - 86400 * (400 - 90 * i) + 0.25):
            a.history.add(e)


def make_listen(a, phone):
    a.listening.put("IE 900 \u201cneu\u201d", [{"key": "x", "name": f"Nur eins {EMOJI}", "filters": [peak(200, -2)]}])
    a.listening.put(phone, [
        {"key": "h1", "name": "Forum \u201cEQ\u201d", "note": "pasted", "color": 3, "added": FIXED_TIME - 5e5 + 0.5,
         "filters": [peak(100, 3), peak(2000, -2.5, 1.4), peak(5000, 1, 1, enabled=False)], "shown": False},
        {"key": "h2", "name": "Sliders \u00fc", "note": "error 1.05 dB", "engine": "graphic", "color": 1,
         "added": FIXED_TIME - 4e5, "filters": [peak(100, 1), peak(1000, -1)]},
        {"key": "h3", "name": "", "note": "", "color": 2, "added": FIXED_TIME - 3e5, "filters": [peak(400, 2)]}])


def make_caches(a, cfg):
    """The online lists with one of yours, squig.link's list, a refusal's mark, a download, This PC's search and the
    run times."""
    db = a.databases
    mine = "https://messungen.example/k\u00f6pfe/"
    lists = db.load_cache()
    lists[mine] = {"time": 4102444800.0, "v": db.LIST_VERSION, "conf": {"base": mine + "data/", "samples": 0,
                                                                       "channels": ["L", "R"], "targets": []},
                   "items": [{"kind": "measurement", "name": f"T\u00eate {EMOJI} Studio", "sub": "T\u00eate",
                              "tag": "messungen.example", "ref": {"file": "T\u00eate Studio"}}]}
    db._save_cache(lists)
    a.textfile.write_json(db.DIRECTORY_PATH, {"time": 4102444800.0, "items": db.directory()})
    db.refresh_now(db.sites_for(cfg))
    db._keep_refusal("https://precog.squig.link/", True)
    page = curve(8)
    db._get = lambda url, *_a, **_k: (page, url)  # (the website, stood in for: nothing goes online)
    for name in ("Truthear GATe (Wide Bore Tips)", f"T\u00eate {EMOJI} Studio"):
        entry = next(it for it in db.items() if it["name"] == name)
        db.download(entry["id"], lambda text: a.library.sniff_text(text)["points"])
    downloads = os.environ["AUTOEQSTUDIO_DOWNLOADS"]
    for name, height in (("Found \u00e4 L.txt", 2), ("Found \u00e4 R.txt", 3), ("Harman-ish target.csv", 6)):
        put(os.path.join(downloads, "Kurven \u00e9", name), curve(height))
    put(os.path.join(downloads, "letter.txt"), "no curve\n" * 10)
    dated(downloads)
    dated(a.paths.DOWNLOADS)
    a.library._scan([os.path.expandvars("%USERPROFILE%\\Downloads")])
    slow = a.settings.with_auto({"performance": {"cores": 1}})
    a.autoset.learn(slow, "best_fit", 4000)
    if not os.path.isfile(a.autoset.TIMING_PATH):
        raise SystemExit("no run times were kept: nothing recorded")


def make_saved_eqs(a, cfg):
    filters = a.exports.clean_filters([peak(105, 3.5, 0.7, "LSQ"), peak(2500, -4.1, 2), peak(9000, 2.25, 3, "HSQ")])
    a.exports.write(cfg, filters, -3.61, f"T\u00eate \u201cX\u201d 7 \u2192 Test: 3 filters {EMOJI}",
                    ["apo", "graphic", "poweramp", "uapp", "soundsource", "voicemeeter", "rockbox"])


def make_log(a):
    with open(a.paths.LOG, "a", encoding="utf-8", buffering=1) as fh:
        log = a.start._Stamped(fh)
        print(f"AutoEQ Studio {a.paths.VERSION} started (installed; APO config folder: D:\\APO\\config)", file=log)
        print("Couldn't write D:\\APO\\\u00e9\\switcher.txt: [Errno 13]", file=log)


def make_everything(a):
    """The full setup made by 1.7.17's savers; what 1.7.17 then shows of it."""
    # (backup, history's and the log's times all fixed)
    with fixed_clock():
        sw, _ids = make_switcher(a)
        make_features(a, sw)
        phone, names, other = make_files(a)
        cfg = make_eq_settings(a, other)
        make_history(a, phone, names)
        make_listen(a, phone)
        make_caches(a, cfg)
        make_saved_eqs(a, cfg)
        make_log(a)
        # (one more start: the settings' keys in the order of a second start, which then stays)
        a.switcher().set("page", "eq")
        a.backup.make(a.at("home", "Documents", "AutoEQ Studio backup 2026-12-19.zip"), sw.apo.profiles)
        for d, _subs, files in os.walk(a.at("import"), topdown=False):
            for n in files:
                os.remove(os.path.join(d, n))
            os.rmdir(d)
        # (a start and a look at everything change nothing more: what is recorded is what 1.7.17 leaves)
        left = read_all(a)
        holds_now = holds(a)
        if read_all(a) != left:
            changed = [k for k, v in read_all(a).items() if left.get(k) != v]
            raise SystemExit(f"1.7.17's own next start changes {changed}: nothing recorded")
    return holds_now


def full(a):
    holds_now = make_everything(a)
    return {"files": snapshot(a.session), "holds": holds_now, "devices": [
        {"guid": e.guid, "name": e.name, "conn": e.conn, "connected": e.state == a.devices.ACTIVE} for e in a.endpoints],
        "playing": a.playing}


def read_all(a):
    out = {}
    for top in ("studio", "home", "apo"):
        for d, _subs, names in os.walk(a.at(top)):
            for n in names:
                with open(os.path.join(d, n), "rb") as fh:
                    out[os.path.relpath(os.path.join(d, n), a.session)] = fh.read()
    return out


def holds(a):
    """What 1.7.17 shows of the files, by its own readers."""
    sw = a.switcher()
    cfg = a.settings.load()
    a.features.load(sw.s, sw)
    st = a.inputs.state(cfg)
    listen = a.textfile.read_json(a.listening.PATH, {})
    db = a.databases
    return {
        "problem": sw.problem,
        "devices": [{"key": k, "shown": a.core.shown(sw.record(k)), "profiles": [
            sw.profile_name(i) for i in sw.record(k)["profiles"]], "active": sw.profile_name(sw.record(k)["active"]),
            "off_level": sw.off_level(k), "cut": sw.profile_cut(k)} for k in sw.listed()],
        "profiles": [{"name": p["name"], "filters": p["filters"], "preamp": p["preamp"], "graphic": bool(p.get("graphic")),
                      "missing": sw.profile_missing(i), "source": p.get("source"), "used_by": sw.used_by(i)} for i, p in sw.profiles().items()],
        "linked": sw.apo.includes_studio(),
        "features": {"mode": a.features.mode(), "on": sorted(a.features.keys_on()), "defaults": a.features.defaults()},
        "settings": sw.s,
        "eq_settings": cfg,
        "inputs": st,
        "rigs": a.rigs.inputs_rigs(st),
        "history": a.history.entries_words() if hasattr(a.history, "entries_words") else json.loads(
            json.dumps(a.history.entries()).replace("NaN", "null")),
        "listen": {k: a.listening.get(k) for k in listen},
        "list_only": sorted(db.load_refusals()),
        "lists": {url: [it["name"] for it in c["items"]] for url, c in db.load_cache().items()},
        "directory": [d["name"] for d in db.saved_directory()],
        "timing": a.autoset._timing_factors(),
        "estimate": a.autoset.fmt_time(a.autoset.estimate(cfg)),
    }


# ---------------------------------------------------------------- settings of older versions
def older(a):
    """Each file written by 1.7.17's own JSON saver, with the parts older versions wrote. What each part is:
    - "features": {"defaults": {"simple", "custom"}} (a tick of its own for each) and "sliders", a feature that is gone;
    - "features_kept"'s "match loudness" (its two boxes were hidden with a feature once);
    - "graph"'s hidden "mine", a curve that is gone; "notify" and "hotkey" only, none of the newer keys; no "hidden_devices";
    - a device without a label, a profile with no count of filters, a null pre-amp and a number as its source;
    - Make an EQ: no "auto" (from before the automatic settings), or with its "level", off; the website's own methods
      ("site_single", "site_sweep", "panel", "app", "autoeq"); a method that is gone; "tolerance_db"; "apo_folder";
      a device's layout without its app; "databases"' "enabled", with no "extra_off"; History's "keep" of all runs;
    - History entries without most parts, one with words for its error; EQs to compare with no colour and no key."""
    save = a.textfile.write_json
    ids = ["aaaaaaaaaa", "bbbbbbbbbb"]
    apo = os.environ["AUTOEQSTUDIO_APO_CONFIG"]
    put(os.path.join(apo, "config.txt"), "Include: AutoEQ Studio/switcher.txt\n")
    put(os.path.join(apo, "AutoEQ Studio", "profiles", "Old one.txt"), EQ_TEXT)
    put(os.path.join(apo, "AutoEQ Studio", "profiles", "Second \u00e9.txt"), EQ_TEXT.replace("-3.5", "-5"))
    save(a.paths.SETTINGS, {
        "profiles": {ids[0]: {"name": "Old one", "file": "Old one.txt", "filters": 2, "preamp": -3.5, "source": 5},
                     ids[1]: {"name": "Second \u00e9", "file": "Second \u00e9.txt", "preamp": None}},
        "devices": {"Headset|EarPods": {"label": "Headset (EarPods)", "guids": [guid(1)], "profiles": ids, "active": ids[1]},
                    "Speakers|Old card": {"guids": [guid(9)], "profiles": [ids[0]], "active": ids[0]}},
        "notify": True, "hotkey": "F13", "onoff_hotkey": "F14", "autostart": False, "offline": True, "page": "devices",
        "features": {"mode": "custom", "on": ["sliders", "history", "graph_views", "settings", "manual", "adjust"],
                     "defaults": {"simple": True, "custom": False}},
        "features_kept": {"match loudness": {"onoff_matched": False, "profiles_matched": True}},
        "graph": {"view": "abs", "hidden": ["mine", "meas"]},
        "listen": {"src": "file", "vol": -12},
    }, indent=1)
    old_eq = {
        "mode": "site_sweep", "files": {"active_target": "Old target.txt", "excluded": []},
        "site_single": {"rows": 10}, "site_sweep": {"rows": [4, 6]}, "panel": {"open": True}, "app": {"x": 1},
        "autoeq": {"on": True}, "auto": {"enabled": False, "manual": ["best_fit.q_max"], "level": 2},
        "scoring": {"band_hz": [20, 15000], "tolerance_db": 0.3},
        "best_fit": {"build": "fast", "random_starts": 3, "layout": "minidsp_2x4hd", "q_max": [3], "filter_counts": [5, 6]},
        "export": {"apo": True, "apo_folder": "C:\\old", "apo_on_save": True},
        "databases": {"enabled": ["Super* Review (headphones)"], "disabled": []},
    }
    save(os.path.join(a.paths.DATA, "eq", "settings.json"), old_eq, indent=2)
    a.inputs.add_files("target", [("Old target.txt", curve(9, 2000))])
    a.inputs.add_files("measurement", [("Old phone.txt", curve(4))])
    save(a.history.PATH, [
        {"key": "o1", "when": 1700000000, "device": "Old phone", "target": "Old target", "filters": [peak(200, -2)]},
        {"key": "o2", "when": 1710000000.5, "device": "Old phone", "target": "Old target", "mode": "site_single",
         "label": "10 rows", "filters": [peak(900, 1)], "rms": "0.4", "preamp": -1, "saved": True},
        {"key": "o3", "when": 1720000000, "device": "Old phone", "target": "Old target", "mode": "manual",
         "filters": [{"freq": 60, "gain": 2, "q": 1}], "n_filters": 1, "rms": 0.5}])
    save(a.listening.PATH, {"Old phone": {"used": FIXED_TIME, "eqs": [
        {"name": "No colour", "filters": [{"type": "PK", "freq": 100, "gain": 3, "q": 1}]}]}})
    a.endpoints = [a.devices.Endpoint(guid(1), "Headset", "EarPods", a.devices.ACTIVE, True)]
    a.playing = guid(1)
    with fixed_clock():
        # (what a start of 1.7.17 writes itself: switcher.txt)
        a.switcher().apply()
        files = snapshot(a.session)
        held = holds(a)
    return {"files": files, "holds": held, "devices": [{"guid": guid(1), "name": "Headset", "conn": "EarPods",
                                                       "connected": True}], "playing": guid(1)}


# ---------------------------------------------------------------- config.txt
def configs(a):
    """Set up and Remove on config.txt of each encoding and line end."""
    folder = a.at("configs")
    lines = ["# M\u00fcll \u00e9", "Preamp: -6 dB", "", "  Include: Bass.txt  ", "#Include: Treble.txt", "Device: all", ""]
    out = []
    for name, codec, nl in (("UTF-8 with its mark, CRLF", "utf-8-sig", "\r\n"), ("UTF-8, LF", "utf-8", "\n"),
                            ("ANSI, CRLF", "cp1252", "\r\n"), ("UTF-16, CRLF", "utf-16", "\r\n")):
        for more in (lines, lines[:-1]):  # (with a line end at its end, and without)
            top = os.path.join(folder, str(len(out)))
            was = nl.join(more).encode(codec)
            path = put(os.path.join(top, "config.txt"), was)
            apo = a.core.Apo(top, None)
            off = apo.install_line()
            with open(path, "rb") as fh:
                added = fh.read()
            apo.remove_line()
            with open(path, "rb") as fh:
                taken = fh.read()
            out.append({"name": name + ("" if more is lines else ", no line end at its end"), "off": off,
                        **{k: base64.b64encode(v).decode("ascii") for k, v in (("was", was), ("added", added),
                                                                             ("taken", taken))}})
    return out


def main():
    with app_copy() as app:
        session = os.path.join(app.base, "aeq-takeover-session")
        make_folders(session)
        os.environ.update(places(session))
        tempfile.tempdir = os.path.join(app.base, "tmp")
        cache = os.path.join(session, "studio", "data", "eq", "cache")
        for name in ("databases.json", "squigsites.json"):
            with open(os.path.join(app.source, "tests", "fixtures", "db", name), "rb") as fh:
                put(os.path.join(cache, name), fh.read())
        a = App(app, session)
        from ui import eq_page_history  # noqa: F401 (checked with the rest: from the copy)
        data = {"version": a.paths.VERSION, "now": FIXED_TIME, "full": full(a)}
        os.rename(session, session + "-1")
        make_folders(session)
        os.makedirs(cache)
        data["older"] = older(a)
        data["configs"] = configs(a)
        write_fixture(OUT, json.loads(json.dumps(data)), ensure_ascii=True)


if __name__ == "__main__":
    sys.exit(main())
