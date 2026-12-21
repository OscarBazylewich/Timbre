"""What 1.7.17's tray hands Windows, recorded on a desktop of its own: run by tests\\qt.rs, which starts this script
there next to a stand-in taskbar (a window of Explorer's class "Shell_TrayWnd") that keeps every Shell_NotifyIconW
call. So the Rust tray can be checked against 1.7.17's own calls, not against memory.

1.7.17 is never started. In a copy of the tag python-final (rust/tools/fixtures_common.py: stand-in folders, the
registry guard, the copy to the Recycle Bin after), this script makes Qt's tray icon as ui/app.py's App does
(QSystemTrayIcon with icons.app_icon(), a context menu, show), and runs App's own update_tray_icon and tray_message
on it with a stand-in switcher (the playing device of demo J). Then a tooltip and a balloon longer than Windows' room,
then hide. It runs only on a desktop of its own (it ends at once on the person's desktop), with a test
AppUserModelID. Each step prints one JSON line; the stand-in taskbar has the rest.

    ".venv\\Scripts\\python.exe" -X utf8 -B spikes\\S7-tray\\python\\qt_tray.py   (by tests\\qt.rs only)
"""
import ctypes
import json
import os
import sys
import time
import types

HERE = os.path.dirname(os.path.abspath(__file__))
TOOLS = os.path.join(os.path.dirname(os.path.dirname(os.path.dirname(HERE))), "rust", "tools")
sys.path.insert(0, TOOLS)
from fixtures_common import app_copy, from_copy  # noqa: E402

APP_ID = "AutoEQStudio.S7Test.Qt"
DEVICE = "Headphones (FiiO KA17)"
PROFILES = [("p1", "Truthear GATe (Diffuse field)"), ("p2", "Truthear GATe (HMS II.3)")]
# ("AutoEQ Studio\n" is 14 units: 112 more put the emoji's two units at 127 and 128, where Windows cuts)
LONG_DEVICE = ("Headphones with a long name " * 5)[:112] + "\U0001F3A7 and more words after it"
LONG_TITLE = ("A device's name that is longer than a balloon title can hold " * 2)[:62] + "\U0001F3A7 more"
LONG_TEXT = ("EQ: a profile's name that goes on " * 9)[:254] + "\U0001F3A7 more"


def say(step, **more):
    print(json.dumps({"step": step, "t": round(time.perf_counter() * 1000, 1), **more}), flush=True)


def on_own_desktop():
    """Whether this process runs on a desktop that is neither "Default" nor the one that gets the keys."""
    u32 = ctypes.windll.user32
    u32.GetThreadDesktop.restype = ctypes.c_void_p
    u32.OpenInputDesktop.restype = ctypes.c_void_p
    u32.GetUserObjectInformationW.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_void_p, ctypes.c_uint,
                                              ctypes.POINTER(ctypes.c_uint)]
    u32.CloseDesktop.argtypes = [ctypes.c_void_p]

    def name(h):
        buf = ctypes.create_unicode_buffer(256)
        n = ctypes.c_uint(0)
        return buf.value if h and u32.GetUserObjectInformationW(h, 2, buf, 512, ctypes.byref(n)) else ""
    mine = name(u32.GetThreadDesktop(ctypes.windll.kernel32.GetCurrentThreadId()))
    inp = u32.OpenInputDesktop(0, False, 0x0001)
    input_name = name(inp)
    if inp:
        u32.CloseDesktop(inp)
    return bool(mine) and mine.lower() != "default" and mine.lower() != input_name.lower()


class StandInSwitcher:
    """What App.update_tray_icon and App.eq_text read of the switcher: one playing device and its profiles."""

    def __init__(self, label, active="p1"):
        self.rec = {"label": label, "nickname": "", "profiles": [p for p, _ in PROFILES], "active": active}
        self.names = dict(PROFILES)
        self.compare = None
        self.s = {"devices": {"Headphones|USB": self.rec}, "notify": True}

    def playing(self):
        return "Headphones|USB", self.rec

    def record(self, key):
        return self.rec

    def profile_name(self, pid):
        return self.names.get(pid)

    def off_level(self, key):
        return None


def pump(qapp, ms):
    end = time.perf_counter() + ms / 1000
    while time.perf_counter() < end:
        qapp.processEvents()
        time.sleep(0.005)


def main():
    if not on_own_desktop():
        say("refused", why="not on a desktop of its own")
        return 3
    ctypes.windll.shell32.SetCurrentProcessExplicitAppUserModelID(APP_ID)
    with app_copy() as app:
        from PySide6.QtWidgets import QApplication, QMenu, QSystemTrayIcon
        from ui import icons
        from ui.app import App
        from_copy(app, icons, sys.modules["ui.app"])
        qapp = QApplication([sys.argv[0]])
        qapp.setQuitOnLastWindowClosed(False)
        # (as App.__init__: the icon, its menu, shown)
        tray = QSystemTrayIcon(icons.app_icon(), qapp)
        menu = QMenu()
        tray.setContextMenu(menu)
        tray.show()
        say("shown")
        pump(qapp, 150)
        fake = types.SimpleNamespace(tray=tray, sw=StandInSwitcher(DEVICE))
        fake.eq_text = lambda rec: App.eq_text(fake, rec)
        App.update_tray_icon(fake)
        say("tooltip", tip=tray.toolTip())
        pump(qapp, 150)
        App.tray_message(fake, DEVICE, "EQ: Truthear GATe (HMS II.3)")
        say("balloon")
        pump(qapp, 150)
        fake.sw = StandInSwitcher(LONG_DEVICE)
        App.update_tray_icon(fake)
        say("long tooltip", tip=tray.toolTip())
        pump(qapp, 150)
        App.tray_message(fake, LONG_TITLE, LONG_TEXT)
        say("long balloon")
        pump(qapp, 150)
        tray.hide()
        say("hidden")
        pump(qapp, 150)
        menu.deleteLater()
    say("done")
    return 0


if __name__ == "__main__":
    sys.exit(main())
