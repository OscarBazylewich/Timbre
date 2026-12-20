"""Records what the app does today with its settings file, its profiles, the devices and Equalizer APO's files, as
the fixtures the Rust switcher crate is checked against (rust/switcher/tests/fixtures/switcher.json). Run it again
after a change to switcher\\core.py, apo.py or devices.py:

    ".venv\\Scripts\\python.exe" rust\\tools\\record_switcher_fixtures.py

It works on a temporary copy of the app as the tag python-final has it (fixtures_common.py: never your files,
settings, Equalizer APO or registry) and calls the app's own functions, each case in a folder of its own inside the
copy's folder, with a stand-in Equalizer APO folder (the tests' three files, byte for byte):
- settings: settings.json files that 1.7.17 may find (each kind of value of each key, damaged ones, one another
  program holds, each encoding) read by a Switcher: its problem words, read-only and hold, the file after the start,
  the file it saves, switcher.txt as each start writes it, and the first start's Features;
- config: config.txt files (encodings, line ends, AutoEQ Studio's line in any spelling, lines on and off, includes)
  through Set up (twice), Set up that turns nothing off, and Remove: config.txt's bytes, the copy kept, the lines
  turned off, the lines on, the files offered;
- texts: switcher.txt's text of odd sections, device_id_ok and plain_profile_file of odd texts, the file names of odd
  profile names, the checked record of odd profiles;
- devices: endpoints grouped (made at random, seeded), the order of devices in the lists, and Windows' registry and
  audio service answers made endpoints and the playing device (a stand-in registry, never this PC's);
- scenarios: steps on one Switcher (EQ files imported, devices plugged in and playing, profiles put on and taken off,
  EQs switched, Next EQ, both Match loudness settings, a profile's file changed), hand-made and made at random
  (seeded): after each step its answer, what the listeners were told, the state the screens read, switcher.txt's
  text and settings.json's bytes.
The case's own folder is written "{TOP}" in what is recorded ("{TOP_JSON}" inside JSON text, "{TOP_REPR}" inside
Python's repr), so the Rust checks compare with their own folder. Profile ids are counted ("0000000001"…) and the
clock fixed (fixtures_common.fixed_clock), so the Rust checks can ask for the same bytes. What raised an error in
1.7.17 is recorded as {"raises": its type}. The copy goes to the Recycle Bin at the end.
"""
import ctypes
import itertools
import json
import os
import random
import time
import types

from fixtures_common import ROOT, app_copy, fixed_clock, from_copy, num, write_fixture

OUT = os.path.join(ROOT, "rust", "switcher", "tests", "fixtures", "switcher.json")
EP, BUDS, SPEAKERS = "Headset|EarPods", "Headphones|Buds", "Speakers|Realtek"


# ---------------------------------------------------------------- recording helpers

def mask(text, top):
    """Text with the case's folder as "{TOP_JSON}", "{TOP_REPR}" and "{TOP}"."""
    if not isinstance(text, str):
        return text
    for form, word in ((json.dumps(top)[1:-1], "{TOP_JSON}"), (repr(top)[1:-1], "{TOP_REPR}"), (top, "{TOP}")):
        text = text.replace(form, word)
    return text


def masked(value, top):
    if isinstance(value, str):
        return mask(value, top)
    if isinstance(value, (list, tuple)):
        return [masked(v, top) for v in value]
    if isinstance(value, dict):
        return {k: masked(v, top) for k, v in value.items()}
    return value


def data_blob(data, top=None):
    """Bytes: {"text": …} when they are UTF-8 (the case's folder masked), else {"hex": …}."""
    try:
        text = data.decode("utf-8")
    except UnicodeDecodeError:
        return {"hex": data.hex()}
    return {"text": mask(text, top) if top else text}


def blob(path, top):
    """A file's bytes as data_blob gives them; None when the file isn't there."""
    try:
        with open(path, "rb") as fh:
            return data_blob(fh.read(), top)
    except OSError:
        return None


def text_of(path):
    try:
        with open(path, "rb") as fh:
            return fh.read().decode("utf-8")
    except OSError:
        return None


def raised(e):
    return {"raises": type(e).__name__}


def attempt(fn, *args):
    """fn(*args)'s answer, or {"raises": the error's type} when it raises."""
    try:
        return fn(*args)
    except Exception as e:  # noqa: BLE001 - (every error is recorded, by its type)
        return raised(e)


def saved(sw):
    sw.save()
    return "saved"


def others(a):
    return a.others_on(a.read_config())


def removed(a):
    a.remove_line()
    return "done"


class Ids:
    """uuid.uuid4 for the app while recording: counted ids, "0000000001" and on, from 1 again for each case."""

    def __init__(self):
        self.count = itertools.count(1)

    def __call__(self):
        return types.SimpleNamespace(hex=f"{next(self.count):010x}" + "0" * 22)


class Hold:
    """settings.json held open by another program while a Switcher starts (CreateFileW with no sharing)."""

    def __init__(self, path):
        k32 = ctypes.WinDLL("kernel32", use_last_error=True)
        k32.CreateFileW.restype = ctypes.c_void_p
        k32.CreateFileW.argtypes = [ctypes.c_wchar_p, ctypes.c_uint32, ctypes.c_uint32, ctypes.c_void_p,
                                    ctypes.c_uint32, ctypes.c_uint32, ctypes.c_void_p]
        k32.CloseHandle.argtypes = [ctypes.c_void_p]
        self.k32 = k32
        self.handle = k32.CreateFileW(path, 0x80000000 | 0x40000000, 0, None, 3, 0x80, None)
        if self.handle in (None, ctypes.c_void_p(-1).value):
            raise SystemExit(f"couldn't hold {path} open: nothing recorded")

    def close(self):
        self.k32.CloseHandle(self.handle)


# ---------------------------------------------------------------- the app's modules and the case folders

class Rec:
    """The copy's modules, the tests' stand-in APO files, and a new folder for each case."""

    def __init__(self, app):
        import textfile
        from switcher import apo, core, devices
        from ui import features
        from_copy(app, textfile, apo, core, devices, features)
        self.textfile, self.apo, self.core, self.devices, self.features = textfile, apo, core, devices, features
        helpers = {}
        with open(os.path.join(app.source, "tests", "helpers", "apo.py"), encoding="utf-8") as fh:
            exec(compile(fh.read(), "apo.py", "exec"), helpers)  # (the tests' stand-in files, byte for byte)
        self.fake_apo = helpers["fake_apo"]
        self.cases = os.path.join(app.base, "cases")
        self.n = 0
        self.ids = Ids()
        core.uuid.uuid4 = lambda: self.ids()

    def top(self):
        self.n += 1
        top = os.path.join(self.cases, f"{self.n:04}")
        os.makedirs(top)
        self.ids.count = itertools.count(1)
        self.textfile.take_set_aside()
        return top

    def switcher(self, path, conf, eps, now):
        return self.core.Switcher(path, self.apo.Apo(conf), endpoints=lambda: [self.endpoint(e) for e in eps],
                                  playing=lambda: now["playing"])

    def endpoint(self, e):
        return self.devices.Endpoint(*e)


# ---------------------------------------------------------------- settings files

def profile(name, file, **more):
    return {"name": name, "file": file, **more}


REAL = {  # (a settings.json as 1.7.17 leaves it, other parts' keys among the switcher's)
    "profiles": {
        "a1b2c3d4e5": profile("EarPods", "EarPods.txt", filters=2, preamp=-26.7, graphic=False,
                              source="C:\\Users\\Me\\Documents\\EarPods.txt", added="2026-11-02 10:15"),
        "f6e5d4c3b2": profile("Samson", "Samson.txt", filters=1, preamp=-3.3, graphic=False, added="2026-11-03 09:00",
                              changed="2026-12-01 18:30"),
        "0123456789": profile("Graphic é", "Graphic e.txt", filters=0, preamp=-1.25, graphic=True,
                              added="2026-11-04 08:00", extra={"from": "EQ Switcher"}),
    },
    "devices": {
        EP: {"label": "Headset (EarPods)", "guids": ["{d3bfcd09-14ce-41c7-b4f5-e83278716021}"],
             "profiles": ["a1b2c3d4e5", "f6e5d4c3b2"], "active": "a1b2c3d4e5"},
        BUDS: {"label": "Headphones (Buds)", "nickname": "My buds", "guids": ["{1}", "{2}"],
               "profiles": ["f6e5d4c3b2"], "active": None, "last": "f6e5d4c3b2"},
        SPEAKERS: {"label": "Speakers (Realtek)", "guids": ["{4}", "{3}"], "profiles": ["0123456789"],
                   "active": "0123456789"},
    },
    "hidden_devices": ["Old|Gone"],
    "notify": True, "hotkey": "Ctrl+Alt+E", "autostart": False, "told_tray": True, "offline": False,
    "page": "devices", "onoff_hotkey": "Ctrl+Alt+Space", "onoff_matched": True, "profiles_matched": True,
    "graph": {"view": "rel", "y": "40", "channels": False, "hidden": ["target", "mine"]},
    "listen": {"src": "pink", "vol": -30, "lm": True, "tone": 0.25, "tone_from": 20, "tone_to": 20000},
    "picker": {"target": {"rig": "", "form": "", "site": "", "sure": False, "dl": False}},
    "features": {"mode": "custom", "on": ["adjust", "history"], "defaults": True},
    "features_kept": {"eq graph": {"view": "abs"}},
    "live_graph": True, "live_graph_place": [10, 20, 300, 200], "make_way": "hand",
    "files_folder": "D:\\Mes fichiers\\AutoEQ Studio",
}

ODD_LABELS = [0, False, None, "", True, 5, 1.5, -0.0, float("nan"), float("inf"), 12345678901234567890123,
              [1, "a", None, True, 1.5, {"k": "v"}], {"a": [1]}, "Tab\there", "it's", 'say "hi"', "both ' and \"",
              "line\nbreak", "sep\u2028arator", "\x7fdel", "emoji \U0001f3a7", "nbsp\u00a0and\u200bzero width"]


def odd_devices():
    devs = {}
    for i, label in enumerate(ODD_LABELS):
        devs[f"Label {i}|x"] = {"label": label, "guids": [f"{{{i}}}"], "profiles": ["p"], "active": "p"}
    devs.update({
        "Not a dict|x": [1, 2],
        "Ids|x": {"label": "Ids", "guids": ["{5}", "{5}", "{5}\r\nInclude: x", "-o x", "", "{" + "a" * 101 + "}",
                                            "{" + "a" * 102 + "}", "{a", "a}", "{{a}}", "{\u0665}", 5, None, "{A-b.C}"]},
        "Ids not a list|x": {"label": "Ids", "guids": "{5}", "profiles": "p", "active": "p"},
        "Profiles|x": {"label": "P", "guids": ["{6}"], "profiles": ["p", "gone", "p", 5, None, "q", True],
                       "active": "gone", "last": "q"},
        "Active|x": {"label": "A", "guids": ["{7}"], "profiles": ["p", "q"], "active": 5, "last": None},
        "Last|x": {"label": "L", "guids": ["{8}"], "profiles": ["p"], "active": None, "last": "gone"},
        "Nicknames 1|x": {"label": "N", "nickname": "   ", "guids": []},
        "Nicknames 2|x": {"label": "N", "nickname": "  " + "n" * 70 + "  ", "guids": []},
        "Nicknames 3|x": {"label": "N", "nickname": 5, "guids": []},
        "Nicknames 4|x": {"label": "N", "nickname": "\u2003Mine\u2003", "guids": [], "other": "kept?"},
        "Empty|x": {},
    })
    return devs


ODD_PROFILES = {
    "p": profile("P", "P.txt"),
    "q": profile("Q", "Q.txt", preamp=-2, filters=3, graphic=True, source="C:\\x.txt"),
    "abs": profile("Abs", "C:\\Users\\Me\\thesis.docx"), "up": profile("Up", "..\\..\\thesis.docx"),
    "ads": profile("Ads", "a.txt:hidden"), "dir": profile("Dir", "sub\\a.txt"), "con": profile("Con", "CON.txt"),
    "con2": profile("Con2", "con .txt"), "com": profile("Com", "COM\u00b9.txt"), "lpt": profile("Lpt", "lpt1.x.txt"),
    "dots": profile("Dots", " . .txt"), "notxt": profile("No", "a.doc"), "upper": profile("Upper", "UP.TXT"),
    "ctrl": profile("Ctrl", "a\x01.txt"), "sep": profile("Sep", "a\u2028.txt"), "nl": profile("Nl", "a\nb.txt"),
    "noname": {"file": "n.txt"}, "numname": {"name": 5, "file": "n.txt"}, "nofile": {"name": "F"},
    "list": [1], "str": "x", "none": None,
    "pre1": profile("Pre1", "1.txt", preamp=None, filters="x", source=5),
    "pre2": profile("Pre2", "2.txt", preamp=True, filters=True, source=None),
    "pre3": profile("Pre3", "3.txt", preamp="-3", filters=-1, source=["x"]),
    "pre4": profile("Pre4", "4.txt", preamp=float("nan"), filters=2.0),
    "pre5": profile("Pre5", "5.txt", preamp=float("-inf"), filters=12345678901234567890123),
    "pre6": profile("Pre6", "6.txt", preamp=12345678901234567890123, filters=-12345678901234567890123),
    "pre7": profile("Pre7", "7.txt", preamp=7, filters=0),
    "order": {"added": "2026-01-01 00:00", "file": "o.txt", "zeta": 1, "name": "Order", "alpha": [1, 2]},
}


def settings_cases():
    """(name, settings.json's bytes or None, {endpoints, playing, aside, lock, first}) of each case."""
    dumps = lambda d, **k: json.dumps(d, **k).encode()
    cases = [
        ("junk", b'{"profiles": {"x": 5}, "devices": {"k": {"profiles": "no", "active": "x"}}, "notify": "yes"}', {}),
        ("1.7.17's file", dumps(REAL, indent=1), {}),
        ("1.7.17's file, its devices plugged in", dumps(REAL, indent=1), {
            "endpoints": [("{d3bfcd09-14ce-41c7-b4f5-e83278716021}", "Headset", "EarPods", 1, True),
                          ("{1}", "Headphones", "Buds", 4, True), ("{9}", "Headset", "Buds Hands-Free", 4, False),
                          ("{4}", "Speakers", "Realtek(R) Audio", 1, False), ("{5}", "Line out", "", 8, True)],
            "playing": "{4}"}),
        ("1.7.17's file, a hidden device seen again not connected", dumps(REAL, indent=1), {
            "endpoints": [("{77}", "Old", "Gone", 4, True)]}),
        ("1.7.17's file, a hidden device connected again", dumps(REAL, indent=1), {
            "endpoints": [("{77}", "Old", "Gone", 1, True)], "playing": "{77}"}),
        ("keys in another order", dumps({"zzz": 1, "notify": False, "graph": {"b": 1, "a": 2}, "profiles": {},
                                         "hidden_devices": [], "aaa": [1, 2], "devices": {}, "listen": None}), {}),
        ("every setting of the wrong type", dumps({"profiles": [], "devices": "x", "notify": 1, "hotkey": None,
                                                   "autostart": "no", "told_tray": 0, "offline": [],
                                                   "page": 5, "onoff_hotkey": False, "onoff_matched": 1.0,
                                                   "profiles_matched": "yes"}), {}),
        ("odd profiles", dumps({"profiles": ODD_PROFILES}), {}),
        ("odd devices", dumps({"profiles": ODD_PROFILES, "devices": odd_devices()}), {}),
        ("hidden devices", dumps({"hidden_devices": ["A|B", "C|D"]}), {
            "endpoints": [("{1}", "A", "B", 4, True), ("{2}", "C", "D", 1, True)]}),
        ("hidden devices not texts", dumps({"hidden_devices": ["A|B", 5]}), {}),
        ("hidden devices not a list", dumps({"hidden_devices": "A|B"}), {}),
        ("match loudness put aside", dumps({"onoff_matched": True, "profiles_matched": False, "features_kept": {
            "eq adjust": {"x": 1}, "match loudness": {"onoff_matched": False, "profiles_matched": True},
            "other": 5}}), {}),
        ("match loudness put aside as other values", dumps({"features_kept": {
            "match loudness": {"onoff_matched": 0, "profiles_matched": "x"}}}), {}),
        ("match loudness put aside not as a dict", dumps({"features_kept": {"match loudness": 5, "z": 1}}), {}),
        ("features_kept not a dict", dumps({"features_kept": ["match loudness"]}), {}),
        ("a key given twice", b'{"notify": false, "profiles": {}, "notify": true, "profiles": {"a": '
                              b'{"name": "A", "file": "a.txt"}}}', {}),
        ("NaN words", b'{"notify": NaN, "profiles": {"a": {"name": "A", "file": "a.txt", "preamp": NaN, '
                      b'"filters": Infinity}, "b": {"name": "B", "file": "b.txt", "preamp": -Infinity}}}', {}),
        ("a number too large for a float", b'{"profiles": {"a": {"name": "A", "file": "a.txt", "preamp": 1e400, '
                                           b'"filters": 1e2}}}', {}),
        ("an integer too large for a float as a pre-amp", b'{"profiles": {"a": {"name": "A", "file": "a.txt", '
                                                          b'"preamp": 1' + b"0" * 400 + b'}}}', {}),
        ("a list among a device's profiles", b'{"profiles": {"a": {"name": "A", "file": "a.txt"}}, "devices": '
                                             b'{"k": {"label": "K", "guids": ["{5}"], "profiles": [["a"], "a"]}}}', {}),
        ("a lone surrogate in a name", b'{"devices": {"k": {"label": "x\\ud800y", "guids": ["{5}"], "profiles": [], '
                                       b'"active": null}}}', {}),
        ("escapes", b'{"devices": {"k": {"label": "Kopfh\\u00f6rer \\ud83c\\udfa7 \\u2028", "guids": ["{5}"], '
                    b'"profiles": [], "active": null}}, "x\\u00e9": "\\/"}', {}),
    ]
    names = {"devices": {"k": {"label": "Kopfhörer (Gerät) é 🎧", "guids": ["{5}"], "profiles": [], "active": None}},
             "graph": {"x": "ü"}}
    text = json.dumps(names, ensure_ascii=False, indent=1)
    cases += [
        ("UTF-8", text.encode("utf-8"), {}),
        ("UTF-8 with its mark", text.encode("utf-8-sig"), {}),
        ("UTF-16 with its mark", text.encode("utf-16"), {}),
        ("UTF-16 big end first, with its mark", b"\xfe\xff" + text.encode("utf-16-be"), {}),
        ("UTF-16 without its mark", text.encode("utf-16-le"), {}),
        ("Windows-1252", json.dumps({"devices": {"k": {"label": "Lautsprecher für Musik é", "guids": ["{5}"]}}},
                                    ensure_ascii=False).encode("cp1252"), {}),
        ("CRLF", text.replace("\n", "\r\n").encode(), {}),
        ("CRLF, and a tab inside a text", text.replace("\n", "\r\n").replace(" ", "\t").encode(), {}),
        ("damaged: cut off", b'{"profiles": {"a": {"name": "Mine", "file": "x.txt"}}, "dev', {}),
        ("damaged: a list", b"[1, 2]", {}),
        ("damaged: a number", b"5", {}),
        ("damaged: null", b"null", {}),
        ("damaged: an empty file", b"", {}),
        ("damaged: binary", b"\x00\xff" * 50, {}),
        ("damaged: nested too deep", b"[" * 3000, {}),
        ("damaged: two values", b"{} {}", {}),
        ("damaged, and another part's file set aside before", b"{", {"aside": True}),
        ("another part's file set aside before", dumps({"notify": False}), {"aside": True}),
        ("no settings file: the first start", None, {"first": True, "endpoints": [("{5}", "Headset", "EarPods", 1,
                                                                                   True)], "playing": "{5}"}),
        ("a first start with features chosen", dumps({"features": {"mode": "advanced"}}), {"first": True}),
        ("held by another program", dumps({"notify": False}), {"lock": True}),
        ("held by another program, another part's file set aside before", dumps({}), {"lock": True, "aside": True}),
    ]
    return cases


def record_settings(r):
    out = []
    for name, data, opts in settings_cases():
        top = r.top()
        conf = r.fake_apo(top)
        path = os.path.join(top, "data", "settings.json")
        os.makedirs(os.path.dirname(path))
        if data is not None:
            with open(path, "wb") as fh:
                fh.write(data)
        if opts.get("aside"):
            history = os.path.join(top, "data", "history.json")
            with open(history, "w", encoding="utf-8") as fh:
                fh.write("{ damaged")
            r.textfile.read_json_kept(history, list)
        hold = Hold(path) if opts.get("lock") else None
        case = {"name": name, "input": None if data is None else data_blob(data), "endpoints": opts.get("endpoints", []),
                "playing": opts.get("playing"), "aside": bool(opts.get("aside")), "lock": bool(opts.get("lock")),
                "first": bool(opts.get("first"))}
        try:
            sw = r.switcher(path, conf, opts.get("endpoints", []), {"playing": opts.get("playing")})
        except Exception as e:  # noqa: BLE001 - (1.7.17's start stopped there: recorded)
            case["raises"] = type(e).__name__
            out.append(case)
            continue
        finally:
            if hold:
                hold.close()
        case.update(problem=mask(sw.problem, top), read_only=sw.read_only, hold=sw.hold,
                    after_start=blob(path, top), listed=sw.listed(), playing_key=sw.playing_key)
        case["start"] = attempt(sw.apply) if not sw.problem else None
        case["switcher"] = text_of(os.path.join(sw.apo.own, "switcher.txt"))
        if opts.get("first"):
            r.features.first_start(sw.s)
        case["save"] = attempt(saved, sw)
        case["saved"] = blob(path, top)
        case["files"] = sorted(os.listdir(os.path.dirname(path)))
        out.append(case)
        r.textfile.take_set_aside()
    return out


# ---------------------------------------------------------------- config.txt

CONFIGS = [
    ("the tests' stand-in", None),
    ("LF, no mark", b"# Include: Samson.txt\nInclude: EarPods.txt\nPreamp: -3 dB\n"),
    ("UTF-16 with its mark", "# Include: Samson.txt\r\nInclude: EarPods.txt\r\n".encode("utf-16")),
    ("UTF-16 big end first", b"\xfe\xff" + "Include: EarPods.txt\r\nDevice: Speakers\r\n".encode("utf-16-be")),
    ("UTF-16 without its mark", "Include: EarPods.txt\r\nChannel: L\r\n".encode("utf-16-le")),
    ("ANSI", "Include: Samson.txt\r\n# Lautsprecher (Realtek) für Musik é\r\n".encode("cp1252")),
    ("ANSI with a byte Windows-1252 has no letter for", b"Include: Samson.txt\r\n# caf\x81\r\n"),
    ("empty", b""),
    ("blank lines only", b"\r\n  \r\n\t\r\n"),
    ("AutoEQ Studio's line in other spellings", b"include : autoeq studio/SWITCHER.TXT  \r\n  Include:AutoEQ Studio"
                                                b"\\switcher.txt\r\nINCLUDE: AUTOEQ STUDIO\\switcher.txt\t\r\n"
                                                + "\u0130nclude: AutoEQ Studio\\switcher.txt\r\nInclude: AutoEQ "
                                                  "Studio\\switcher.txt.bak\r\n".encode()),
    ("lines turned off, indented, and comments",
     b"# (AutoEQ Studio) Include: Samson.txt\r\n  # (AutoEQ Studio) Include: x.txt\r\n# a note\r\n"
     b"#(AutoEQ Studio) Preamp: -1 dB\r\n    \r\nDevice: Speakers\r\nStage: pre-mix\r\nGraphicEQ: 20 0; 20000 0\r\n"
     b"Include: AutoEQ Studio\\switcher.txt\r\n\r\n\r\n"),
    ("CR line ends", b"Include: EarPods.txt\rPreamp: -2 dB\r"),
    ("mixed line ends", b"Include: EarPods.txt\r\nPreamp: -2 dB\nChannel: all\r\n"),
    ("odd line breaks", "Preamp: -1 dB\x1cInclude: EarPods.txt\x85Channel: L\u2028Device: all\x0bx\x0cy\n".encode()),
    ("no line end at the end", b"Include: EarPods.txt"),
    ("includes", None),
]

INCLUDES = (
    "Include: Mine.txt\r\n# Include: Samson.txt\r\n# (EQ Switcher) Include: EarPods.txt\r\n"
    "Include: \"EarPods.txt\"\r\nInclude: earpods.TXT\r\nInclude: sub\\Deep.txt\r\nInclude: sub/Deep.txt\r\n"
    "Include: ..\\Outside.txt\r\nInclude: \\\\attacker.example\\share\\x.txt\r\nInclude: //server/share/x.txt\r\n"
    "Include: {TOP}\\Outside.txt\r\nInclude: c:Rel.txt\r\nInclude: Gone.txt\r\nInclude: Big.txt\r\n"
    "Include: NotEq.txt\r\nInclude: AutoEQ Studio\\switcher.txt\r\n# Include:\r\nInclude:    \r\n"
    "  #  (Other app)  Include  :  Spaced.txt  \r\n# (AutoEQ Studio) Include: Samson.txt\r\nInclude: Device.txt\r\n"
    "Include: EQ Switcher\\switcher.txt\r\n# Include: \x00\xff\r\n"
)
# (the files the includes name, made in the config folder: {name: text}, "Big.txt" 3 MB of zeros)
INCLUDED = {"Mine.txt": "Preamp: -2 dB\n", "sub\\Deep.txt": "Filter 1: ON PK Fc 100 Hz Gain 1 dB Q 1\n",
            "NotEq.txt": "hello\n", "Device.txt": "Device: Speakers\nPreamp: -1 dB\n", "Spaced.txt": "Preamp: -4 dB\n",
            "EQ Switcher\\switcher.txt": "Device: {5}\nInclude: profiles\\EarPods.txt\n"}
OUTSIDE = {"..\\Outside.txt": "Preamp: -1 dB\n", "..\\..\\Outside.txt": "Preamp: -1 dB\n"}


def put_files(conf, files):
    for name, text in files.items():
        path = os.path.normpath(os.path.join(conf, name))
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "wb") as fh:  # (the text's own line ends, as the Rust checks write it)
            fh.write(text.encode("utf-8"))


def record_config(r):
    out = []
    for name, data in CONFIGS:
        case = {"name": name}
        for way in ("install", "keep"):
            top = r.top()
            conf = r.fake_apo(top)
            if name == "includes":
                data = INCLUDES.replace("{TOP}", top).encode("utf-8")
                put_files(conf, {**INCLUDED, **OUTSIDE})
                with open(os.path.join(conf, "Big.txt"), "wb") as fh:
                    fh.write(b"\0" * 3_000_000)
            a = r.apo.Apo(conf)
            if data is not None:
                with open(a.config_txt, "wb") as fh:
                    fh.write(data)
            got = {}
            if way == "install":
                case["input"] = blob(a.config_txt, top)
                got["found"] = a.found
                got["includes"] = attempt(a.includes_studio)
                got["others"] = attempt(others, a)
                got["referenced"] = attempt(a.referenced_files)
                got["off"] = attempt(a.install_line, True)
                got["after"] = blob(a.config_txt, top)
                got["backup"] = blob(os.path.join(conf, r.apo.BACKUP), top)
                got["again"] = attempt(a.install_line, True)
                got["after again"] = blob(a.config_txt, top)
                got["removed"] = attempt(removed, a)
                got["after remove"] = blob(a.config_txt, top)
            else:
                got["off"] = attempt(a.install_line, False)
                got["after"] = blob(a.config_txt, top)
            case[way] = masked(got, top)
        out.append(case)
    # (APO's folder with no config.txt in it: not found; Set up and Remove on it)
    top = r.top()
    conf = os.path.join(top, "apo", "config")
    os.makedirs(conf)
    a = r.apo.Apo(conf)
    out.append({"name": "no config.txt", "input": None, "install": masked({
        "found": a.found, "includes": attempt(a.includes_studio), "referenced": attempt(a.referenced_files),
        "off": attempt(a.install_line, True), "after": blob(a.config_txt, top),
        "removed": attempt(removed, a), "after remove": blob(a.config_txt, top)}, top)})
    return out


# ---------------------------------------------------------------- texts

def record_texts(r):
    apo, core = r.apo, r.core
    sections = [
        [("Headset (EarPods)", ["{5}"], "EarPods.txt"), ("Buds", ["{1}", "{2}"], None), ("Never seen", [], "x.txt")],
        [("A", ["{d3bfcd09-14ce-41c7-b4f5-e83278716021}"], None)],
        [("Headphones (x\r\nVSTPlugin: Library C:\\x\\evil.dll\r\n#)", ["{5}"], "Ok.txt"),
         ("Buds", ["{1}\r\nInclude: C:\\x.txt", "-o x", "{2}"], "a.txt\r\nVSTPlugin: x.txt"),
         ("Plain", ["{d3bfcd09-14ce-41c7-b4f5-e83278716021}"], None)],
        [("Tabs\tand\x00\x1f\x7f\u2028\u2029 \U0001f3a7 é", ["5", "{6}", "{{7}}", "8}"], "X.TXT", -3.25)],
        [("P", ["{1}"], "a.b.txt", p) for p in (0.0, 0.04, 0.0499999, 0.05, -0.05, -0.25, 0.25, 0.35, -12.35, 2.675,
                                               -3.2, 1e-9, -40.0, 300.0, float("nan"), float("inf"),
                                               float("-inf"), -0.0)],
        [("Off", ["{1}"], None, -2.1), ("Bad file", ["{2}"], "CON.txt", -1.0), ("Bad file 2", ["{3}"], "a/b.txt"),
         ("Empty file", ["{4}"], ""), ("Dots", ["{5}"], ".txt")],
        [],
    ]
    ids = ["{5}", "5", "{d3bfcd09-14ce-41c7-b4f5-e83278716021}", "{" + "a" * 101 + "}", "{" + "a" * 102 + "}", "",
           "{}", "{-a}", "-o x", "{a", "a}", "{{a}}", "{\u0665}", "{a b}", "{a_b}", "{a.b-c}", "{5}\n", " {5}",
           "{\u212a}", "{0.0.0.00000000}.{abc}"]
    plain = ["a.txt", "A.TXT", "a.Txt", ".txt", " .txt", "..txt", "a..txt", "a .txt", "a. txt", "CON.txt", "con.txt",
             "con .txt", "CON.x.txt", "COM1.txt", "COM\u00b9.txt", "lpt\u00b3.txt", "NUL .txt", " nul.txt",
             "\u2003con.txt", "CONIN$.txt", "a:b.txt", "a/b.txt", "a\\b.txt", "a*b.txt", "a?.txt", 'a".txt',
             "a<.txt", "a>.txt", "a|.txt", "a\x00.txt", "a\x1f.txt", "a\x7f.txt", "a\u2028.txt", "a\u2029.txt",
             "a\x85.txt", "\u0130.txt", "a.txt ", "a.txt.", "C:a.txt", "a", "txt", "a.TXT\u0130", "é.txt",
             "\U0001f3a7.txt", "a" * 300 + ".txt"]
    long = "Truthear GATe (Wide Bore Tips) (L800 IEM) to Diffuse field 5128 -1dB per octave"
    names = [("EarPods", ""), ("EarPods", " 2"), ("Evening / walk", ""), ("_trying", ""), ("_Compare", ""),
             ("_compare", " 2"), ("_TRYING", ""), ("_trying ", ""), ("..\\..\\evil", ""), ("C:\\x", ""), ("a:b", ""),
             ("CON", ""), ("x\r\nInclude: y", ""), ("<b>x</b>", ""), ("", ""), ("   ", ""), ("...", ""), ("(((", ""),
             ("- - -", ""), ("y" * 100 + " HD 600 Mk.II", ""), ("z" * 90, ""), ("z" * 90 + " (12)", ""),
             ("W" * 77 + "A (2)", ""), ("W" * 77 + "A (2)", " 2"), (long[:77], ""), (long[:77] + " (2)", " 3"),
             ("a" * 79 + " (\u0661\u0662)", ""), ("a" * 70 + "\t(2)", " 9"), ("a (2) (3)" + "b" * 80, ""),
             ("x" * 85 + " (2) (3)", ""), ("CON (2)", ""), ("CON" + " " * 80 + "(2)", ""),
             ("x (" + "9" * 76 + ")", ""), ("x (" + "9" * 77 + ")", ""), ("x (" + "9" * 78 + ")", " 2"),
             ("x (" + "9" * 90 + ")", " 2"), ("(" * 79 + " (2)", " 2"), ("con" + " " * 75 + " (2)", " 2"),
             ("\u202egnp.exe", ""), ("Sennheiser HD 600 v2.1 - best fit", ""), ("A" * 80, " 10"),
             ("\U0001f3a7" * 85, ""), ("é" * 81 + " (2)", "")]
    rnd = random.Random(2041)
    pieces = ["a", "B", " ", "  ", ".", "-", ",", "(", ")", "[", "]", "_", "\u00e9", "\U0001f3a7", "\t", "/", ":",
              "CON", "com1", "2", "(2)", " (3)", " (12)", "\u0661", "Mk.II", "\u202e", "\x01"]
    for _ in range(150):
        name = "".join(rnd.choice(pieces) for _ in range(rnd.randint(1, 60)))
        names.append((name, rnd.choice(["", "", " 2", " 3", " 10"])))
    return {
        "sections": [[[list(s[:3]) + ([num(s[3], None)] if len(s) > 3 else []) for s in group],
                      apo.Apo.switcher_text(group)] for group in sections],
        "ids": [[i, apo.device_id_ok(i)] for i in ids],
        "plain": [[p, apo.plain_profile_file(p)] for p in plain],
        "file names": [[n, s, attempt(lambda n=n, s=s: core._file_name(n, s))] for n, s in names],
        # (as JSON text: a record holds NaN and the infinities, which a fixture's numbers can't)
        "checked profiles": [[k, json.dumps(p), json.dumps(core._checked_profile(p), indent=1)]
                             for k, p in ODD_PROFILES.items() if isinstance(p, dict)],
        "defaults": [[k, v] for k, v in core.DEFAULTS.items()],
    }


# ---------------------------------------------------------------- devices

class FakeKey:
    def __init__(self, node):
        self.node = node

    def __enter__(self):
        return self

    def __exit__(self, *a):
        return False

    def Close(self):
        pass


class FakeReg:
    """winreg for devices.py while recording: a tree of {key: {"keys": {}, "values": {}}}, no real registry."""
    HKEY_LOCAL_MACHINE = "HKLM"

    def __init__(self, tree):
        self.tree = tree

    def OpenKey(self, root, path):
        node = self.tree if isinstance(root, str) else root.node
        for part in path.split("\\"):
            node = node.get("keys", {}).get(part)
            if node is None:
                raise FileNotFoundError(2, "The system cannot find the file specified")
        return FakeKey(node)

    def QueryInfoKey(self, key):
        return len(key.node.get("keys", {})), len(key.node.get("values", {})), 0

    def EnumKey(self, key, i):
        return list(key.node.get("keys", {}))[i]

    def QueryValueEx(self, key, name):
        values = key.node.get("values", {})
        if name not in values:
            raise FileNotFoundError(2, "The system cannot find the file specified")
        return values[name], 4


def registry_tree(render, children):
    """The two lists devices.py reads: Render's keys (id: (DeviceState, name, connection)), Child APOs' keys."""
    keys = {}
    for guid, (state, name, conn) in render.items():
        props = {}
        if name is not None:
            props[r"{a45c254e-df1c-4efd-8020-67d146a850e0},2"] = name
        if conn is not None:
            props[r"{b3f8fa53-0004-438e-9003-51a46e139bfc},6"] = conn
        values = {} if state is None else {"DeviceState": state}
        keys[guid] = {"values": values, "keys": {"Properties": {"values": props}}}
    sw = {"keys": {"Microsoft": {"keys": {"Windows": {"keys": {"CurrentVersion": {"keys": {"MMDevices": {"keys": {
        "Audio": {"keys": {"Render": {"keys": keys}}}}}}}}}}}}}
    if children is not None:
        sw["keys"]["EqualizerAPO"] = {"keys": {"Child APOs": {"keys": {c: {} for c in children}}}}
    return {"keys": {"SOFTWARE": sw}}


def record_devices(r):
    devices, core = r.devices, r.core
    rnd = random.Random(2042)
    names = ["Headphones", "Speakers", "Headset", "Line out", "headphones", "Kopfhörer", ""]
    conns = ["Buds", "Realtek(R) Audio", "EarPods", "Buds Hands-Free", "Hands-Free", " Hands-Free", "",
             "USB 2", "USB 10", "Buds Hands-Free Hands-Free", "buds"]
    groups = []
    for _ in range(80):
        eps = [(f"{{{i}}}", rnd.choice(names), rnd.choice(conns), rnd.choice([1, 4, 8]), rnd.random() < 0.6)
               for i in range(rnd.randint(0, 7))]
        got = devices.group([r.endpoint(e) for e in eps])
        groups.append([eps, [[d.key, d.label, d.guids, d.connected, d.apo] for d in got]])
    hand = [("{1}", "Headphones", "Buds", 4, True), ("{2}", "Headset", "Buds Hands-Free", 4, False),
            ("{3}", "Speakers", "Realtek", 4, False), ("{4}", "Speakers", "Realtek", 1, True),
            ("{5}", "Headset", "EarPods", 1, False)]
    got = devices.group([r.endpoint(e) for e in hand])
    groups.insert(0, [hand, [[d.key, d.label, d.guids, d.connected, d.apo] for d in got]])
    orders = []
    labels = ["Headphones (Dongle 9)", "Headphones (Dongle 10)", "Speakers (Realtek)", "headphones  (dongle 2)",
              "Zz amp", "Ärger", "Strasse", "STRASSE", "Straße", "IEM 2", "IEM 10", "IEM 2.5", "IEM \u0661\u0660",
              "iem 9", "", "a", "A", "  spaced   out  ", "x" * 5, "1", "01", "001", "1 0"]
    for _ in range(40):
        entries = []
        for i in range(rnd.randint(1, 8)):
            key = f"k{i}|{rnd.choice(['x', 'y'])}"
            rec = None if rnd.random() < 0.1 else {"label": rnd.choice(labels)}
            if rec and rnd.random() < 0.3:
                rec["nickname"] = rnd.choice(labels + ["Mine"])
            entries.append([key, rec, rnd.random() < 0.5])
        fake = types.SimpleNamespace(
            device=lambda k, e=entries: next((types.SimpleNamespace(connected=c) for kk, _r, c in e if kk == k), None),
            record=lambda k, e=entries: next((rec for kk, rec, _c in e if kk == k), None))
        keys = [k for k, _r, _c in entries]
        orders.append([entries, sorted(keys, key=lambda k: core.Switcher.device_sort_key(fake, k))])
    registry = []
    cases = [
        ({"{AAA-1}": (1, "Headphones", "Buds"), "{BBB-2}": (2, "Speakers", "Realtek"), "{CCC-3}": (4, "Headset", None),
          "{DDD-4}": (8, "Line", ""), "{EEE-5}": (5, "Hidden", "x"), "{FFF-6}": (None, "No state", "x"),
          "{GGG-7}": (1, None, "No name"), "{HHH-8}": (1, "", "Empty name"), "{III-9}": (0x10000001, "Flags", "x"),
          "{Mixed-Case}": (1, "Mixed", "Case")}, ["{aaa-1}", "{CCC-3}", "{mixed-case}", "{unknown}"]),
        ({"{1}": (1, "A", "B")}, None),
        ({}, []),
    ]
    real = devices.winreg
    try:
        for render, children in cases:
            devices.winreg = FakeReg(registry_tree(render, children))
            got = devices.endpoints()
            registry.append([[[k, *v] for k, v in render.items()], children,
                             [[e.guid, e.name, e.conn, e.state, e.apo] for e in got]])
    finally:
        devices.winreg = real
    playing = []
    real_enum = devices._device_enumerator
    try:
        for given in ["{0.0.0.00000000}.{D3BFCD09-14CE-41C7-B4F5-E83278716021}", "{abc}", "no dot", "", "a.b.",
                      "x.{\u0130}"]:
            dev = types.SimpleNamespace(GetId=lambda g=given: g)
            devices._device_enumerator = lambda d=dev: types.SimpleNamespace(GetDefaultAudioEndpoint=lambda f, r: d)
            playing.append([given, devices.playing_guid()])
    finally:
        devices._device_enumerator = real_enum
    return {"groups": groups, "orders": orders, "registry": registry, "playing": playing}


# ---------------------------------------------------------------- scenarios

EQ_TEXTS = {
    "quiet": "Preamp: -6 dB\nFilter 1: ON PK Fc 100 Hz Gain 6 dB Q 0.7\n",
    "loud": "Preamp: -1 dB\nFilter 1: ON PK Fc 3000 Hz Gain -2 dB Q 2\n",
    "louder than none": "Filter 1: ON PK Fc 1000 Hz Gain 6 dB Q 0.7\n",
    "graphic": "Preamp: -3,3 dB\nGraphicEQ: 20 -1; 1000 0; 20000 2\n",
    "convolution": "Preamp: -2 dB\nConvolution: C:\\IRs\\room.wav\n",
    "channels": "Channel: L\nFilter 1: ON PK Fc 1000 Hz Gain 10 dB Q 1\nChannel: all\nPreamp: -1 dB\n",
    "refused": "Device: Speakers\nPreamp: 1 dB\n",
    "not an EQ": "hello\n",
    "big preamp": "Preamp: -5000 dB\n",
    "crlf": "Preamp: -2 dB\r\nFilter 1: ON LS Fc 105 Hz Gain 5 dB Q 0.7\r\n# a note\r\n",
}
FILE_NAMES = ["Mine.txt", "Truthear GATe to Harman - Best fit - filters.txt", "Samson SR950 ParametricEQ.txt",
              "EQ.txt", "_compare.txt", "_trying.txt", "CON.txt", "a" * 100 + ".txt", "x (2).txt", "é ü.txt"]
GIVEN_NAMES = [None, None, None, "Mine", "_Compare", "  spaced  ", "", "W" * 77 + "A (2)",
               "Truthear GATe (Wide Bore Tips) (L800 IEM) to Diffuse field 5128 -1dB per octave", "x\r\ny"]
ENDPOINTS = [("{5}", "Headset", "EarPods", 1, True), ("{1}", "Headphones", "Buds", 4, True),
             ("{2}", "Headset", "Buds Hands-Free", 4, False), ("{4}", "Speakers", "Realtek", 1, False),
             ("{3}", "Speakers", "Realtek", 4, True), ("{9}", "Line", "", 8, True), ("{7}", "Zz", "Dongle 10", 1, True)]


def hand_scenarios():
    """Scenarios that follow the Python tests' own steps."""
    imp = lambda f, text, name=None: {"do": "import", "file": f, "text": EQ_TEXTS[text], "as": name}
    return [
        ("profiles on devices, Next EQ, a device starts to play", ENDPOINTS[:2], "{5}", [
            {"do": "import", "file": "EarPods.txt", "stand-in": "EarPods.txt", "as": None},
            {"do": "import", "file": "Samson.txt", "stand-in": "Samson.txt", "as": None},
            {"do": "import", "file": "EarPods.txt", "stand-in": "EarPods.txt", "as": None},
            {"do": "add", "key": EP, "pid": "0000000001", "on": True, "at": None, "last": False},
            {"do": "add", "key": EP, "pid": "0000000002", "on": False, "at": None, "last": False},
            {"do": "add", "key": BUDS, "pid": "0000000002", "on": True, "at": None, "last": False},
            {"do": "cycle", "key": None}, {"do": "cycle", "key": None}, {"do": "cycle", "key": None},
            {"do": "set_active", "key": EP, "pid": "0000000003"},
            {"do": "endpoints", "list": ENDPOINTS[:3]}, {"do": "playing", "guid": "{1}"},
            {"do": "state", "index": 1, "field": 3, "value": 1}, {"do": "refresh"}, {"do": "refresh"},
            {"do": "nickname", "key": EP, "name": "  Zed  "}, {"do": "nickname", "key": EP, "name": "Headset (EarPods)"},
            {"do": "nickname", "key": BUDS, "name": "x" * 70}, {"do": "nickname", "key": "nope", "name": "x"},
        ]),
        ("matched profiles and off", ENDPOINTS[:1], "{5}", [
            imp("Quiet.txt", "quiet", "Quiet"), imp("Loud.txt", "loud", "Loud"),
            {"do": "add", "key": EP, "pid": "0000000002", "on": True, "at": None, "last": False},
            {"do": "profiles_matched", "on": True},
            {"do": "add", "key": EP, "pid": "0000000001", "on": False, "at": None, "last": False},
            {"do": "set_active", "key": EP, "pid": "0000000001"}, {"do": "set_active", "key": EP, "pid": "0000000002"},
            {"do": "rewrite", "pid": "0000000001", "text": EQ_TEXTS["quiet"].replace("-6 dB", "-9.5 dB")},
            {"do": "set_active", "key": EP, "pid": None}, {"do": "onoff_matched", "on": False},
            {"do": "onoff_matched", "on": True}, {"do": "profiles_matched", "on": False},
            {"do": "take_off", "key": EP, "pid": "0000000002"}, {"do": "set_active", "key": EP, "pid": None},
        ]),
        ("off follows the EQ as it played", ENDPOINTS[:1], "{5}", [
            imp("Mine.txt", "loud", "Mine"), {"do": "add", "key": EP, "pid": "0000000001", "on": True, "at": None,
                                              "last": False},
            imp("Quiet.txt", "big preamp", "Quiet"), imp("Loud.txt", "louder than none", "Loud"),
            {"do": "add", "key": EP, "pid": "0000000003", "on": True, "at": None, "last": False},
            {"do": "set_active", "key": EP, "pid": None},
            {"do": "add", "key": EP, "pid": "0000000002", "on": False, "at": None, "last": False},
            {"do": "profiles_matched", "on": True}, {"do": "set_active", "key": EP, "pid": "0000000001"},
            {"do": "set_active", "key": EP, "pid": None}, {"do": "set_active", "key": EP, "pid": "0000000003"},
            {"do": "take_off", "key": EP, "pid": "0000000003"},
        ]),
        ("put back in its place", ENDPOINTS[:1], "{5}", [
            imp("A.txt", "quiet", "A"), imp("B.txt", "loud", "B"), imp("C.txt", "graphic", "C"),
            {"do": "add", "key": EP, "pid": "0000000001", "on": False, "at": None, "last": False},
            {"do": "add", "key": EP, "pid": "0000000002", "on": True, "at": None, "last": False},
            {"do": "add", "key": EP, "pid": "0000000003", "on": False, "at": None, "last": False},
            {"do": "take_off", "key": EP, "pid": "0000000002"},
            {"do": "add", "key": EP, "pid": "0000000002", "on": True, "at": 1, "last": False},
            {"do": "set_active", "key": EP, "pid": None},
            {"do": "take_off", "key": EP, "pid": "0000000002"},
            {"do": "add", "key": EP, "pid": "0000000002", "on": False, "at": 1, "last": True},
            {"do": "add", "key": EP, "pid": "0000000002", "on": False, "at": -5, "last": False},
            {"do": "take_off", "key": EP, "pid": "0000000001"},
            {"do": "add", "key": EP, "pid": "0000000001", "on": False, "at": 99, "last": False},
        ]),
        ("imports of odd files and names", ENDPOINTS[:1], "{5}",
         [imp(f, t, n) for f, t, n in [
             ("Truthear GATe to Harman - Best fit - filters.txt", "crlf", None), ("EQ.txt", "graphic", None),
             ("_compare.txt", "loud", None), ("_trying.txt", "loud", None), ("CON.txt", "loud", None),
             ("x (2).txt", "loud", None), ("é ü.txt", "channels", None), ("Bad.txt", "refused", None),
             ("Hello.txt", "not an EQ", None), ("Mine.txt", "convolution", "  spaced  "), ("Mine.txt", "loud", ""),
             ("Mine.txt", "loud", "W" * 77 + "A (2)"), ("Mine.txt", "loud", "W" * 77 + "A (2)"),
             ("Mine.txt", "loud", "x\r\ny"), ("Mine.txt", "loud", "mine")]]
         + [{"do": "import", "file": "Gone.txt", "missing": True, "as": None},
            {"do": "import", "file": "Big.txt", "zeros": 2_000_001, "as": None}]),
        ("devices plugged in and out", ENDPOINTS[:1], None, [
            {"do": "refresh"}, {"do": "playing", "guid": "{5}"}, {"do": "refresh"},
            {"do": "endpoints", "list": ENDPOINTS}, {"do": "refresh"}, {"do": "playing", "guid": "{3}"},
            {"do": "refresh"}, {"do": "endpoints", "list": [ENDPOINTS[0], ("{5}", "Headset", "EarPods (renamed)", 1,
                                                                            True)]},
            {"do": "refresh"}, {"do": "endpoints", "list": []}, {"do": "refresh"}, {"do": "playing", "guid": None},
            {"do": "refresh"},
        ]),
        ("without APO", ENDPOINTS[:1], "{5}", [
            imp("Mine.txt", "loud", "Mine"), {"do": "cycle", "key": None}, {"do": "refresh"},
        ], False),
    ]


def some_pid(rnd, made):
    """The id of one of the `made` profiles so far (counted ids), or of none, now and then."""
    return f"{rnd.randint(1, max(made, 1)):010x}" if rnd.random() < 0.9 else "nope"


def random_scenarios(n, seed):
    """Scenarios of steps chosen at random from what the screens, the tray and the hotkeys do."""
    rnd = random.Random(seed)
    out = []
    for s in range(n):
        eps = rnd.sample(ENDPOINTS, rnd.randint(1, 5))
        steps, pids, rewrites = [], 0, 0
        for _ in range(rnd.randint(12, 20)):
            pid = some_pid(rnd, pids)
            key = rnd.choice([EP, BUDS, SPEAKERS, "Line|", "Zz|Dongle 10", "nope|x"])
            kind = rnd.choices(["import", "add", "take_off", "set_active", "cycle", "profiles_matched",
                                "onoff_matched", "nickname", "endpoints", "playing", "refresh", "rewrite"],
                               [5, 6, 2, 5, 3, 1, 1, 1, 1, 1, 2, 1])[0]
            if kind == "import":
                text = rnd.choice(list(EQ_TEXTS))
                steps.append({"do": "import", "file": rnd.choice(FILE_NAMES), "text": EQ_TEXTS[text],
                              "as": rnd.choice(GIVEN_NAMES)})
                pids += text not in ("refused", "not an EQ")
            elif kind == "add":
                steps.append({"do": "add", "key": key, "pid": pid, "on": rnd.random() < 0.5,
                              "at": rnd.choice([None, None, None, 0, 1, 5]), "last": rnd.random() < 0.2})
            elif kind == "take_off":
                steps.append({"do": "take_off", "key": key, "pid": pid})
            elif kind == "set_active":
                steps.append({"do": "set_active", "key": key, "pid": pid if rnd.random() < 0.7 else None})
            elif kind == "cycle":
                steps.append({"do": "cycle", "key": rnd.choice([None, key])})
            elif kind in ("profiles_matched", "onoff_matched"):
                steps.append({"do": kind, "on": rnd.random() < 0.5})
            elif kind == "nickname":
                steps.append({"do": "nickname", "key": key, "name": rnd.choice(["", "Mine", " x ", "Zed"])})
            elif kind == "endpoints":
                steps.append({"do": "endpoints", "list": rnd.sample(ENDPOINTS, rnd.randint(0, len(ENDPOINTS)))})
            elif kind == "playing":
                steps.append({"do": "playing", "guid": rnd.choice([None, "{5}", "{1}", "{4}", "{7}", "{9}"])})
            elif kind == "refresh":
                steps.append({"do": "refresh"})
            else:
                # (each rewrite of its own size, so the file is measured again however fast it came: the loudness is
                # kept by its file's time and size)
                rewrites += 1
                eq = rnd.choice(list(EQ_TEXTS.values())) * 2
                steps.append({"do": "rewrite", "pid": pid, "text": eq + "#" * (1000 * rewrites - len(eq)) + "\n"})
        out.append((f"random {s}", eps, rnd.choice([None, "{5}", "{1}", "{4}"]), steps))
    return out


def tuple_list(eps):
    return [list(e) for e in eps]


def run_scenario(r, name, eps, playing, steps, apo=True):
    """The steps on one Switcher. After each: its answer, what the listeners were told, the state the screens read,
    and switcher.txt and settings.json when they changed (None: as after the step before)."""
    top = r.top()
    conf = r.fake_apo(top)
    src = os.path.join(top, "src")
    os.makedirs(src)
    path = os.path.join(top, "data", "settings.json")
    now = {"playing": playing, "eps": list(eps)}
    sw = r.core.Switcher(path, r.apo.Apo(conf if apo else os.path.join(top, "nowhere")),
                         endpoints=lambda: [r.endpoint(e) for e in now["eps"]], playing=lambda: now["playing"])
    told = []
    sw.listeners.append(lambda what, info: told.append([what, dict(info)]))
    stand_ins = {"EarPods.txt": os.path.join(conf, "EarPods.txt"), "Samson.txt": os.path.join(conf, "Samson.txt")}
    own = os.path.join(sw.apo.own, "switcher.txt")
    files = {"switcher": blob(own, top), "settings": blob(path, top)}
    start = dict(files)
    done = []
    for step in steps:
        told.clear()
        do = step["do"]
        if do == "import":
            if "stand-in" in step:
                file = stand_ins[step["stand-in"]]
            else:
                file = os.path.join(src, step["file"])
                if step.get("missing"):
                    pass
                elif "zeros" in step:
                    with open(file, "wb") as fh:
                        fh.write(b"\0" * step["zeros"])
                else:
                    with open(file, "wb") as fh:  # (the text's own line ends, as the Rust checks write it)
                        fh.write(step["text"].encode("utf-8"))
            try:
                answer = sw.import_profile(file, step["as"])
            except (OSError, ValueError) as e:
                answer = {"error": mask(str(e), top)}
        elif do == "add":
            answer = attempt(sw.add_to_device, step["key"], step["pid"], step["on"], step["at"], step["last"])
        elif do == "take_off":
            answer = attempt(sw.remove_from_device, step["key"], step["pid"])
        elif do == "set_active":
            answer = attempt(sw.set_active, step["key"], step["pid"])
        elif do == "cycle":
            answer = attempt(sw.cycle, step["key"])
            answer = list(answer) if isinstance(answer, tuple) else answer
        elif do == "profiles_matched":
            answer = attempt(sw.set_profiles_matched, step["on"])
        elif do == "onoff_matched":
            answer = attempt(sw.set_onoff_matched, step["on"])
        elif do == "nickname":
            answer = attempt(sw.set_nickname, step["key"], step["name"])
        elif do == "endpoints":
            now["eps"] = list(step["list"])
            answer = None
        elif do == "state":
            e = list(now["eps"][step["index"]])
            e[step["field"]] = step["value"]
            now["eps"][step["index"]] = tuple(e)
            answer = None
        elif do == "playing":
            now["playing"] = step["guid"]
            answer = None
        elif do == "refresh":
            answer = attempt(lambda: sw.refresh())
        elif do == "rewrite":
            p = sw.s["profiles"].get(step["pid"])
            if p:
                with open(os.path.join(sw.apo.profiles, p["file"]), "wb") as fh:
                    fh.write(step["text"].encode("utf-8"))
            answer = None
        else:
            raise SystemExit(f"unknown step {do}: nothing recorded")
        keys = list(sw.s["devices"])
        state = {
            "listed": sw.listed(), "playing": sw.playing_key,
            "devices": [[d.key, d.connected, d.apo] for d in sw.devices],
            "off": {k: sw.off_level(k) for k in keys}, "cut": {k: sw.profile_cut(k) for k in keys},
            "files": {k: sw.eq_file(k) and os.path.basename(sw.eq_file(k)) for k in keys},
            "names": {k: sw.eq_name(k) for k in keys},
            "profiles": {i: [sw.profile_missing(i), sw.used_by(i), sw.on_for(i)] for i in sw.s["profiles"]},
        }
        record = {"step": {**step, "list": tuple_list(step["list"])} if "list" in step else step,
                  "answer": answer, "told": told, "state": state}
        for which, now_blob in (("switcher", blob(own, top)), ("settings", blob(path, top))):
            record[which] = None if now_blob == files[which] else now_blob
            files[which] = now_blob
        done.append(masked(record, top))
    return {"name": name, "endpoints": tuple_list(eps), "playing": playing, "apo": apo, "start": start,
            "steps": done}


def record_scenarios(r):
    return [run_scenario(r, *s) for s in hand_scenarios() + random_scenarios(10, 2043)]


# ---------------------------------------------------------------- the start of a Switcher

def record_starts(r):
    """The trial file of versions before 1.7.16 at a start, and a profile that has its name."""
    out = []
    for name, mine in (("an older version's trial file", False), ("a profile named as the trial file", True)):
        top = r.top()
        conf = r.fake_apo(top)
        path = os.path.join(top, "settings.json")
        eps = [("{5}", "Headset", "EarPods", 1, True)]
        sw = r.switcher(path, conf, eps, {"playing": "{5}"})
        pid = sw.import_profile(os.path.join(conf, "EarPods.txt"), "_trying" if mine else None)
        sw.add_to_device(EP, pid, True)
        old = os.path.join(sw.apo.profiles, r.apo.OLD_TRIAL_FILE)
        own = os.path.join(sw.apo.own, "switcher.txt")
        if mine:
            os.replace(os.path.join(sw.apo.profiles, sw.s["profiles"][pid]["file"]), old)
            sw.s["profiles"][pid]["file"] = r.apo.OLD_TRIAL_FILE
            sw.save()
        else:
            with open(old, "w", encoding="utf-8") as fh:
                fh.write("Preamp: -1 dB\n")
            with open(own, encoding="utf-8") as fh:
                text = fh.read()
            with open(own, "w", encoding="utf-8") as fh:
                fh.write(text.replace(sw.s["profiles"][pid]["file"], r.apo.OLD_TRIAL_FILE))
        before = text_of(own)
        r.switcher(path, conf, eps, {"playing": "{5}"})
        out.append(masked({"name": name, "before": before, "after": text_of(own), "trial file": os.path.isfile(old),
                           "profiles": sorted(os.listdir(sw.apo.profiles))}, top))
    return out


def record(app):
    r = Rec(app)
    with fixed_clock():
        stamp = time.strftime("%Y-%m-%d %H:%M")
        return {"stamp": stamp, "settings": record_settings(r), "config": record_config(r), "texts": record_texts(r),
                "devices": record_devices(r), "scenarios": record_scenarios(r), "starts": record_starts(r)}


def main():
    with app_copy() as app:
        write_fixture(OUT, record(app))


if __name__ == "__main__":
    main()
