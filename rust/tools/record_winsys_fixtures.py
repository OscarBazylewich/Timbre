"""Records what the app does today with the bits of Windows that rust\\winsys takes over, as the fixtures the Rust
winsys crate is checked against (rust/winsys/tests/fixtures/winsys.json, TS-D17). Run it again after a change to
ui\\winsys.py, start.py's names, ui\\app.py's hotkey words or switcher\\devices.py:

    ".venv\\Scripts\\python.exe" -X utf8 rust\\tools\\record_winsys_fixtures.py

It works on a temporary copy of the app as the tag python-final has it (fixtures_common.py: never your files,
settings, Equalizer APO or registry) and calls the app's own functions:
- hotkeys: Qt's key text (QKeySequence read as the settings keep it, and written back as Qt's PortableText), the
  Windows codes ui\\winsys.py's to_windows gives each text, and the words ui\\app.py's _set_key says when Windows
  refuses one (with a stand-in hotkey that Windows always refuses: nothing is registered); every key name Qt has;
  and what VkKeyScanW answers for each printable character on this PC's keyboard layout (named in the fixture, as
  the punctuation keys depend on it);
- Start with Windows: start_command's text for an installed copy, and which Run values autostart_on counts as this
  copy's (with stand-in places: nothing is read from or written to the registry);
- the one-copy channel and the mutex start.py makes for a copy run from its folder, test copies and the test build,
  each in a Python of its own (start.py works its names out as it loads), for a stand-in user name;
- the registry as the app reads it: Python's str() and truth of each kind of value winreg gives; this PC's devices
  (switcher\\devices.py's endpoints()) and Equalizer APO's folders (paths.apo_folders) read from a stand-in registry
  given to the app's own code in place of winreg (nothing of this PC's registry is read or recorded);
- the words Benchmark's time limit gives (subprocess.TimeoutExpired, as check.run raises it).
The copy goes to the Recycle Bin at the end.
"""
import ctypes
import json
import os
import subprocess
import sys
import types

from fixtures_common import NO_WINDOW, ROOT, app_copy, from_copy, write_fixture

OUT = os.path.join(ROOT, "rust", "winsys", "tests", "fixtures", "winsys.json")

# Key texts as settings.json may hold them: Qt's own (written by 1.7.17's key boxes), hand-edited ones, and odd ones.
HOTKEY_TEXTS = [
    "Ctrl+Alt+E", "Ctrl+Alt+Space", "ctrl+alt+e", "CTRL+ALT+SPACE", "Alt+Ctrl+E", "Meta+Shift+9", "Shift+Meta+9",
    "Shift+Win+9", "Win+E", "Ctrl+Shift+Alt+Meta+F24", "F13", "f13", "F1", "F12", "F24", "F35", "F36", "F0", "F01",
    "F 1", "F1 ", " F1", "F+1", "Ctrl+F", "E", "Shift+E", "Space", "Down", "Ctrl+Space", "Ctrl+Down", "Ctrl+Up",
    "Ctrl+Left", "Ctrl+Right", "Ctrl+Alt+Left", "Ctrl+PgUp", "Ctrl+PgDown", "Ctrl+Home", "Ctrl+End", "Ctrl+Ins",
    "Ctrl+Del", "Ctrl+Insert", "Ctrl+Delete", "Pause", "ScrollLock", "Ctrl+Pause", "Volume Mute", "Volume Up",
    "Volume Down", "Media Next", "Media Previous", "Media Play", "Media Stop", "Media Pause",
    "Toggle Media Play/Pause", "Ctrl+Volume Mute", "volume mute", "Ctrl+Esc", "Esc", "Ctrl+Tab", "Ctrl+Backspace",
    "Ctrl+Return", "Ctrl+Enter", "Ctrl+Print", "Ctrl+Menu", "Ctrl+Help", "CapsLock", "NumLock", "Ctrl+Back",
    "Launch Mail", "Ctrl+Launch Mail", "Home Page", "Ctrl+Alt+,", "Ctrl+Alt+.", "Ctrl+Alt+/", "Ctrl+Alt+;",
    "Ctrl+Alt+[", "Ctrl+Alt+]", "Ctrl+Alt+-", "Ctrl+Alt+=", "Ctrl+Alt+`", "Ctrl+Alt+'", "Ctrl+Alt+\\", ",", "Shift+,",
    "Ctrl++", "Ctrl+Alt++", "+", "Ctrl+Shift+!", "Ctrl+Alt+1", "Ctrl+Alt+0", "Ctrl+Alt+A", "Ctrl+Alt+Z", "Ctrl+Alt+é",
    "Ctrl+Alt+ß", "Ctrl+Alt+€", "Ctrl+Alt+\u0130", "Ctrl+Alt+\U0001f600", "Num+5", "Ctrl+Num+5", "Ctrl+Alt+Num+Ins",
    "Ctrl + Alt + E", "Ctrl+Alt+E ", " Ctrl+Alt+E", "Ctrl+Alt+E, Ctrl+B", "Ctrl+Alt+E,Ctrl+B", "Ctrl+,, Ctrl+B",
    "Ctrl+Alt+E, ", "Ctrl+Alt", "Ctrl+", "Ctrl+Alt+Foo", "Foo", "Hyper+E", "Ctrl+Ctrl+E", "Ctrl+Shift+Shift+E", "",
    "Ctrl+Alt+Shift+F24", "Ctrl+Alt+Shift+F13", "Meta+F13", "Alt+F4", "Ctrl+Alt+Del", "Ctrl+Escape",
    "Ctrl+System Request", "Ctrl+Print Screen", "Ctrl+Page Up", "Ctrl+Page Down", "Caps Lock", "Num Lock", "Number Lock",
    "Scroll Lock", "Ctrl+BackSpace", "Open Url", "Ctrl + ", "Ctrl+ +", "Ctrl+++", "C trl+E", "Ctrl+Alt+ ", "  ", "F\t1",
    "Ctrl+\tE", "\xa0", "Ctrl+Alt+\u3000", "Ctrl+Alt+Volume Mute ", "Vol ume Mute", ", ", ",,", "Ctrl+,,", "a,b",
    "Ctrl+Alt+E, Ctrl+B, Ctrl+C, Ctrl+D, Ctrl+F", "Ctrl+Alt+ǆ", "Ctrl+Alt+ﬀ", "num+num+5", "Ctrl+Alt", "Alt", "Ctrl",
    "Ctrl+X+", "+a", "F-1", "F1.0",
]


def record(app):
    from PySide6.QtCore import Qt
    from PySide6.QtGui import QKeySequence
    from ui import app as ui_app, winsys
    import paths
    from switcher import devices
    from_copy(app, ui_app, winsys, paths, devices)
    return {
        "layout": keyboard_layout(),
        "hotkeys": [hotkey(t, QKeySequence, ui_app, winsys) for t in HOTKEY_TEXTS],
        "mods": {"MOD_ALT": winsys.MOD_ALT, "MOD_CONTROL": winsys.MOD_CONTROL, "MOD_SHIFT": winsys.MOD_SHIFT,
                 "MOD_WIN": winsys.MOD_WIN, "MOD_NOREPEAT": winsys.MOD_NOREPEAT},
        "qt_keys": {m.name: [int(m.value), QKeySequence(m).toString(QKeySequence.PortableText)] for m in Qt.Key},
        "vk_scan": {chr(c): winsys._user32.VkKeyScanW(chr(c)) & 0xFFFF for c in range(0x21, 0x7F)},
        "autostart": autostart(winsys),
        "channels": channels(app),
        "py_values": py_values(),
        "devices": read_devices(devices),
        "apo_folders": apo_folders(paths),
        "timeout_words": timeout_words(),
    }


def keyboard_layout():
    """This thread's keyboard layout, as Windows names it ("00000409": US English)."""
    buf = ctypes.create_unicode_buffer(9)
    ctypes.windll.user32.GetKeyboardLayoutNameW(buf)
    return buf.value


def hotkey(text, QKeySequence, ui_app, winsys):
    seq = QKeySequence(text)
    combo = seq[0] if seq.count() else None
    me = types.SimpleNamespace(win=types.SimpleNamespace(render_settings=lambda: None), hotkey_problem="",
                               onoff_problem="")
    refused = types.SimpleNamespace(set=lambda t: False)  # (Windows refuses every key: nothing is registered)
    ui_app.App._set_key(me, "hotkey", refused, text, False)
    k = winsys.to_windows(text)
    return {"text": text, "count": seq.count(), "portable": seq.toString(QKeySequence.PortableText),
            "key": int(combo.key().value) if combo else None,
            "mods": int(combo.keyboardModifiers().value) if combo else None,
            "windows": list(k) if k else None, "problem": me.hotkey_problem}


def autostart(winsys):
    """start_command's text for an installed copy, and autostart_on's answers, with stand-in places (the copy's own
    start.py and launcher are on this PC: a fixture never holds this PC's folders)."""
    program = r"Q:\Programs\AutoEQ Studio"
    start = program + r"\app\start.py"
    launcher = program + r"\runtime\AutoEQ Studio.exe"
    real = winsys.START, winsys.make_launcher
    winsys.START, winsys.make_launcher = start, lambda folder=None: launcher
    try:
        command = winsys.start_command(make=True)
        values = [command, command.lower(), command.upper(), f'"{program}\\runtime\\pythonw.exe" "{start}" --tray',
                  f'"{launcher}" "{start}"', f'"{launcher}" --tray', f'"Q:\\Other\\runtime\\AutoEQ Studio.exe" '
                  f'"Q:\\Other\\app\\start.py" --tray', f'{launcher} {start} --tray', f'"{launcher}" "{start}" --tray ',
                  f'"{launcher}" "{start.replace(chr(92), "/")}" --tray', "", "AutoEQ Studio"]
        on = [[v, winsys.autostart_on(v)] for v in values]
    finally:
        winsys.START, winsys.make_launcher = real
    return {"program": program, "start": start, "launcher": launcher, "command": command, "on": on,
            "run_key": winsys.RUN_KEY, "run_name": winsys.RUN_NAME, "eq_switcher_run": winsys.EQ_SWITCHER_RUN}


CHANNEL_CASES = [
    ("from its folder", {}),
    ("a test copy's data folder", {"AUTOEQSTUDIO_DATA": r"C:\Users\Tester\AppData\Local\Temp\aeq\data"}),
    ("a data folder in other capitals", {"AUTOEQSTUDIO_DATA": r"c:/users/tester/appdata/local/temp/AEQ/DATA"}),
    ("a test copy's APO folder", {"AUTOEQSTUDIO_APO_CONFIG": r"D:\Stand-in APO\config"}),
    ("both", {"AUTOEQSTUDIO_DATA": r"D:\Ünïcode Tëst\data", "AUTOEQSTUDIO_APO_CONFIG": r"D:\x"}),
]


def channels(app):
    """start.py's SERVER and the mutex it holds (None: a test copy holds none), each case in a Python of its own in the
    copy, for the user "Tester": a copy run from its folder, test copies, and last the test build (its mark stays in
    the copy, which goes to the Recycle Bin)."""
    code = ("import json, sys; sys.path.insert(0, sys.argv[1]); import start; "
            "print(json.dumps([start.SERVER, start.MUTEX if (not start._TEST or start.paths.TEST_BUILD) else None, "
            "start.APP_ID]))")
    folder = os.path.join(app.top, "app")
    out = []

    def run(name, extra):
        env = {k: v for k, v in os.environ.items() if k not in ("AUTOEQSTUDIO_DATA", "AUTOEQSTUDIO_APO_CONFIG")}
        env.update(extra, USERNAME="Tester")
        done = subprocess.run([sys.executable, "-X", "utf8", "-c", code, folder], capture_output=True, text=True,
                              encoding="utf-8", env=env, cwd=app.top, creationflags=NO_WINDOW)
        if done.returncode:
            raise SystemExit(f"start.py's names ({name}): {done.stderr.strip()}: nothing recorded")
        server, mutex, app_id = json.loads(done.stdout)
        out.append({"case": name, "env": extra, "channel": server, "mutex": mutex, "app_id": app_id})
    for name, extra in CHANNEL_CASES:
        run(name, extra)
    with open(os.path.join(folder, "test-build.txt"), "w", encoding="utf-8") as fh:
        fh.write("test build\n")
    run("the test build", {})
    run("the test build with a data folder", {"AUTOEQSTUDIO_DATA": r"C:\T\data"})
    return out


def py_values():
    """What the app makes of each kind of value winreg gives (REG_SZ and REG_EXPAND_SZ: str; REG_DWORD and REG_QWORD:
    int; REG_MULTI_SZ: list; REG_BINARY and others: bytes, or None when empty): str() and truth."""
    values = ["text", "", "it's \"quoted\" \\ é \u2028", 0, 1, 4294967295, 18446744073709551615, b"",
              b"\x00\xff'\"\\ab\t\n\r\x7f ~", b"it's", b"\"'", ["a", "b"], [], ["it's", "", "\u00e9\\"], None]
    # (bytes as hex, numbers as text: a QWORD can be larger than JSON's readers take)
    return [{"kind": type(v).__name__, "value": v.hex() if isinstance(v, bytes) else str(v) if isinstance(v, int)
             else v, "str": str(v), "truth": bool(v)} for v in values]


class FakeKey:
    def __init__(self, tree, path):
        self.tree, self.path = tree, path

    def __enter__(self):
        return self

    def __exit__(self, *a):
        return False

    def Close(self):
        pass


def fake_winreg(tree):
    """A stand-in for winreg over `tree` ({key path: {"values": {name: value}, "keys": [names in order]}}, paths in
    lower case): the calls devices.py and paths.py make, with winreg's errors (OSError for a key or value that isn't
    there)."""
    def find(key, sub):
        path = (key.path + "\\" + sub if key.path else sub).lower() if sub else key.path
        if path not in tree:
            raise FileNotFoundError(2, "The system cannot find the file specified")
        return FakeKey(tree, path)

    def value(key, name):
        if name not in tree[key.path]["values"]:
            raise FileNotFoundError(2, "The system cannot find the file specified")
        return tree[key.path]["values"][name], 1
    root = FakeKey(tree, "")
    return types.SimpleNamespace(
        HKEY_LOCAL_MACHINE=root, HKEY_CURRENT_USER=root,
        OpenKey=lambda key, sub, *a: find(key, sub),
        QueryInfoKey=lambda key: (len(tree[key.path]["keys"]), len(tree[key.path]["values"]), 0),
        EnumKey=lambda key, i: tree[key.path]["keys"][i],
        QueryValueEx=value)


RENDER = r"software\microsoft\windows\currentversion\mmdevices\audio\render"
APO_CHILDREN = r"software\equalizerapo\child apos"
NAME = "{a45c254e-df1c-4efd-8020-67d146a850e0},2"
CONN = "{b3f8fa53-0004-438e-9003-51a46e139bfc},6"
# Endpoints of the stand-in registry: (key name, DeviceState, name, connection, Properties there); each value as
# (registry kind, value), None for a value that isn't there. The kinds are winreg's: what the app's code then sees.
ENDPOINTS = [
    ("{0A1B2C3D-0000-0000-0000-000000000001}", ("dword", 1), ("sz", "Speakers"), ("sz", "Realtek(R) Audio"), True),
    ("{0a1b2c3d-0000-0000-0000-000000000002}", ("dword", 4), ("sz", "Headphones"), ("sz", "Buds"), True),
    ("{0a1b2c3d-0000-0000-0000-000000000003}", ("dword", 4), ("sz", "Headset"), ("sz", "Buds Hands-Free"), True),
    ("{0a1b2c3d-0000-0000-0000-000000000004}", ("dword", 8), ("sz", "Headphones"), ("sz", "EarPods"), True),
    ("{0a1b2c3d-0000-0000-0000-000000000005}", ("dword", 2), ("sz", "Disabled"), ("sz", "x"), True),
    ("{0a1b2c3d-0000-0000-0000-000000000006}", ("dword", 0x10000001), ("sz", "Hidden"), ("sz", "x"), True),
    ("{0a1b2c3d-0000-0000-0000-000000000007}", ("qword", 1), ("sz", "Q state"), ("sz", "x"), True),
    ("{0a1b2c3d-0000-0000-0000-000000000008}", ("qword", 0x100000001), ("sz", "Big state"), ("sz", "x"), True),
    ("{0a1b2c3d-0000-0000-0000-000000000009}", ("sz", "1"), ("sz", "Text state"), ("sz", "x"), True),
    ("{0a1b2c3d-0000-0000-0000-00000000000a}", None, ("sz", "No state"), ("sz", "x"), True),
    ("{0a1b2c3d-0000-0000-0000-00000000000b}", ("dword", 1), ("sz", "No properties"), ("sz", "x"), False),
    ("{0a1b2c3d-0000-0000-0000-00000000000c}", ("dword", 1), None, ("sz", "No name"), True),
    ("{0a1b2c3d-0000-0000-0000-00000000000d}", ("dword", 1), ("sz", ""), ("sz", "Empty name"), True),
    ("{0a1b2c3d-0000-0000-0000-00000000000e}", ("dword", 1), ("dword", 5), ("dword", 0), True),
    ("{0a1b2c3d-0000-0000-0000-00000000000f}", ("dword", 1), ("binary", "6869"), ("binary", "27"), True),
    ("{0a1b2c3d-0000-0000-0000-000000000010}", ("dword", 1), ("multi_sz", ["Line", "Out"]), None, True),
    ("{0a1b2c3d-0000-0000-0000-000000000011}", ("dword", 1), ("sz", "Digital Output"), ("binary", ""), True),
    ("{0a1b2c3d-0000-0000-0000-000000000012}", ("dword", 1), ("expand_sz", "%Out%"), ("sz", "SPDIF"), True),
]
CHILD_APOS = ["{0A1B2C3D-0000-0000-0000-000000000001}", "{0a1b2c3d-0000-0000-0000-000000000002}",
              "{0A1B2C3D-0000-0000-0000-00000000000E}", "{not-an-endpoint}"]


def py_of(value):
    """The Python value winreg gives for a stand-in value."""
    kind, v = value
    return bytes.fromhex(v) or None if kind == "binary" else v


def read_devices(devices):
    """devices.endpoints() and apo_endpoints() over the stand-in registry (the app's code, winreg stood in)."""
    tree = {"": {"values": {}, "keys": []}, RENDER: {"values": {}, "keys": []}, APO_CHILDREN: {"values": {}, "keys": []}}
    for guid, state, name, conn, props in ENDPOINTS:
        tree[RENDER]["keys"].append(guid)
        key = RENDER + "\\" + guid.lower()
        tree[key] = {"values": {"DeviceState": py_of(state)} if state else {}, "keys": ["Properties"] if props else []}
        if props:
            values = {}
            if name:
                values[NAME] = py_of(name)
            if conn:
                values[CONN] = py_of(conn)
            tree[key + "\\properties"] = {"values": values, "keys": []}
    for child in CHILD_APOS:
        tree[APO_CHILDREN]["keys"].append(child)
        tree[APO_CHILDREN + "\\" + child.lower()] = {"values": {}, "keys": []}
    real = devices.winreg
    devices.winreg = fake_winreg(tree)
    try:
        eps = devices.endpoints()
        apo = sorted(devices.apo_endpoints())
    finally:
        devices.winreg = real
    return {"endpoints": [[guid, state, name, conn, props] for guid, state, name, conn, props in ENDPOINTS],
            "child_apos": CHILD_APOS,
            "read": [[e.guid, e.name, e.conn, e.state, e.apo] for e in eps], "apo": apo}


APO_CASES = [
    ("both", {"InstallPath": ("sz", r"C:\Program Files\EqualizerAPO"),
              "ConfigPath": ("sz", r"D:\APO config")}),
    ("no ConfigPath", {"InstallPath": ("sz", r"C:\Program Files\EqualizerAPO")}),
    ("no InstallPath", {"ConfigPath": ("sz", r"D:\APO config")}),
    ("an install folder ending in a backslash", {"InstallPath": ("sz", "C:\\APO\\")}),
    ("expandable texts", {"InstallPath": ("expand_sz", r"%ProgramFiles%\EqualizerAPO")}),
    ("no key", None),
]


def apo_folders(paths):
    """paths.apo_folders() over the stand-in registry, for a copy with no stand-in APO folder (the variable is taken
    away for the call)."""
    out = []
    real, over = paths.winreg, os.environ.pop("AUTOEQSTUDIO_APO_CONFIG", None)
    try:
        for name, values in APO_CASES:
            tree = {"": {"values": {}, "keys": []}}
            if values is not None:
                tree["software\\equalizerapo"] = {"values": {k: py_of(v) for k, v in values.items()}, "keys": []}
            paths.winreg = fake_winreg(tree)
            install, config = paths.apo_folders()
            out.append({"case": name, "values": values, "install": install, "config": config})
    finally:
        paths.winreg = real
        if over is not None:
            os.environ["AUTOEQSTUDIO_APO_CONFIG"] = over
    return out


def timeout_words():
    """check.run's error when Benchmark takes longer than its limit (subprocess.run raises TimeoutExpired with the
    command it was given)."""
    cmd = [r"C:\Program Files\EqualizerAPO\Benchmark.exe", "--guid", "{0a1b2c3d-0000-0000-0000-000000000001}", "-v",
           "--nopause", "-l", "1", "-o", r"C:\Users\Tester\AppData\Local\Temp\aeqstudio-check-ab_12cd\test.wav"]
    return {"cmd": cmd, "timeout": 60, "words": str(subprocess.TimeoutExpired(cmd, 60))}


def main():
    with app_copy() as app:
        write_fixture(OUT, record(app))


if __name__ == "__main__":
    main()
