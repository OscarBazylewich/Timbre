"""Records the app's icon (SH-IC-01, SW-148) from python-final as the picture files the new app uses, once (plan 6.2:
1.7.17 draws its icon with Qt; the new app has no drawing of its own for it):

- rust\\app\\icons\\icon.ico: the .ico that 1.7.17's installer makes (tools\\brand_exe.py's write_icon_file: 16 to
  256 px, each a PNG); tauri-build puts it in the exe, Tauri gives it to every window, X1 to the shortcuts and Setup;
- rust\\app\\icons\\blue-<size>.png and grey-<size>.png at the same sizes: icons.app_icon(True) and app_icon(False),
  the tray's icon with an EQ on and off to compare (R17).

    ".venv\\Scripts\\python.exe" -X utf8 rust\\tools\\record_icons.py

It works on a temporary copy of python-final's app (fixtures_common.py: never your files, settings or Equalizer APO)
and draws with the copy's own icons.py and brand_exe.py, Qt off screen (no window). Each file is written to
<name>.tmp, then put in its place, only while nothing of the app came from outside the copy and the guard refused
nothing. The copy goes to the Recycle Bin at the end.
"""
import importlib.util
import os
import shutil
import struct

from fixtures_common import ROOT, Checks, app_copy, faults, from_copy

OUT = os.path.join(ROOT, "rust", "app", "icons")
# (brand_exe.SIZES: the sizes 1.7.17's .ico holds and app_icon draws)
SIZES = (16, 20, 24, 32, 40, 48, 64, 128, 256)


def write(path, data, app):
    """A picture file written whole to <path>.tmp, then put in path's place."""
    found = faults(app)
    if found:
        raise SystemExit(f"{path}: {'; '.join(found)}: nothing recorded")
    with open(path + ".tmp", "wb") as fh:
        fh.write(data)
    os.replace(path + ".tmp", path)


def ico_entries(data):
    """[(width, height, image bytes)] of a .ico file (0 in its header stands for 256)."""
    _, kind, count = struct.unpack_from("<HHH", data, 0)
    if kind != 1:
        raise ValueError("not an icon file")
    out = []
    for i in range(count):
        w, h, _, _, _, _, size, at = struct.unpack_from("<BBBBHHII", data, 6 + 16 * i)
        out.append((w or 256, h or 256, data[at:at + size]))
    return out


def png_size(png):
    """(width, height) of a PNG, from its header."""
    if png[:8] != b"\x89PNG\r\n\x1a\n":
        raise ValueError("not a PNG")
    return struct.unpack(">II", png[16:24])


def main():
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    checks = Checks()
    with app_copy() as app:
        # (the copy holds the app, not its tools: python-final's brand_exe.py is put in it, so that it too is
        # python-final's code from the copy)
        tools = os.path.join(app.top, "app", "tools")
        os.makedirs(tools, exist_ok=True)
        shutil.copyfile(os.path.join(app.source, "app", "tools", "brand_exe.py"), os.path.join(tools, "brand_exe.py"))
        spec = importlib.util.spec_from_file_location("brand_exe_of_copy", os.path.join(tools, "brand_exe.py"))
        brand_exe = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(brand_exe)
        from PySide6.QtCore import QBuffer, QByteArray, QIODevice
        from PySide6.QtGui import QGuiApplication
        _qt = QGuiApplication.instance() or QGuiApplication([])  # (Qt draws only with one)
        from ui import icons
        from_copy(app, icons, brand_exe)
        checks.check("1.7.17's .ico holds the sizes app_icon draws", tuple(brand_exe.SIZES) == SIZES,
                     brand_exe.SIZES)

        def png(on, size):
            data = QByteArray()
            buf = QBuffer(data)
            buf.open(QIODevice.WriteOnly)
            icons.app_icon(on).pixmap(size, size).save(buf, "PNG")
            return bytes(data)

        ico_path = os.path.join(app.base, "icon.ico")
        brand_exe.write_icon_file(ico_path)
        with open(ico_path, "rb") as fh:
            ico = fh.read()
        blue = {s: png(True, s) for s in SIZES}
        grey = {s: png(False, s) for s in SIZES}
        entries = ico_entries(ico)
        checks.check("the .ico holds the blue icon at each size, as PNG", [(w, h) for w, h, _ in entries]
                     == [(s, s) for s in SIZES] and all(p == blue[w] for w, _, p in entries))
        checks.check("each picture is the size it is named for",
                     all(png_size(blue[s]) == (s, s) and png_size(grey[s]) == (s, s) for s in SIZES))
        checks.check("blue and grey differ at each size", all(blue[s] != grey[s] for s in SIZES))
        if checks.failed:
            checks.end("")
        os.makedirs(OUT, exist_ok=True)
        write(os.path.join(OUT, "icon.ico"), ico, app)
        for s in SIZES:
            write(os.path.join(OUT, f"blue-{s}.png"), blue[s], app)
            write(os.path.join(OUT, f"grey-{s}.png"), grey[s], app)
        print(OUT, len(SIZES) * 2 + 1, "files,", sum(map(len, blue.values())) + sum(map(len, grey.values()))
              + len(ico), "bytes")
    checks.end("All the icon's checks passed.")


if __name__ == "__main__":
    main()
