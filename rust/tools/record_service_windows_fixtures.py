"""Records the answers of Make an EQ's windows that the Rust studio crate's commands of Find, Other measurements,
Listen and the wait for a picture are checked against (rust/studio/tests/fixtures/service_windows.json): eq\\service.py's
routes as tests\\eq\\test_service.py calls them, and ui\\picture_wait.py's words and its looks at the Downloads folder.
Run it again after a change to those files:

    ".venv\\Scripts\\python.exe" -X utf8 rust\\tools\\record_service_windows_fixtures.py

It works on a temporary copy of the app as the tag python-final has it (fixtures_common.py: never your files,
settings, Equalizer APO or registry; the tests' small database lists; offline), in a process with no window (Qt's
offscreen platform), with the clock fixed. What is kept:
- /api/listen with values of the wrong kinds, and an IEM's EQs to compare saved and read back;
- /api/db/entry of the lists' "Truthear Gate" (its link and site) and of an id that isn't there;
- /api/compare/query on the sample device and target; /api/compare/average with keys that aren't a list;
  service.LISTS_NOT_READY;
- picture_wait's words: one_line, short_words and spoken of fixed texts, the steps and the line over the folder; and
  the wait window's name and description for a screen reader, its heading and its first line, whole, for entries of
  each kind (the window is made, never shown);
- picture_wait.new_picture's answers, look by look, for files written into an empty folder of the copy's stand-in
  Downloads (a new picture, half a PNG then the whole, a file that is no picture, a browser's download names, a small
  picture, two new pictures, an old file changed, JPEGs with and without their end mark), with the pictures' bytes
  (made here by Qt), so the Rust checks write the same files.
Paths are written with "{studio}" for the copy's folder. The copy goes to the Recycle Bin at the end.
"""
import json
import os
import sys
import time
from types import SimpleNamespace

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

from fixtures_common import ROOT, app_copy, fixed_clock, from_copy, write_fixture  # noqa: E402

OUT = os.path.join(ROOT, "rust", "studio", "tests", "fixtures", "service_windows.json")
F = [{"type": "PK", "freq": 1000, "gain": -2, "q": 1}, {"type": "PK", "freq": 3000, "gain": 3, "q": 2}]
# (texts from a website's list: line ends, tabs, control characters, format characters, a long name)
TEXTS = ["Truthear Gate", "  Gate\r\n(Wide)\t tips  ", "Ga\u200bte\u202e reversed\u2066x\u2069", "a\x00b\x1fc\x7fd\x85e\x9ff",
         "\ufeffBOM\u00adsoft\u2065", "\u2028line\u2029para\u3000wide", "x" * 79, "y" * 80, "z" * 81,
         ("word " * 30).strip(), "   ", "", "\u00e9\u0301 combined"]
SPOKEN = ["Press Win+Shift+S and drag over the graph\nOr click Screenshot on the site to save it to Downloads",
          "Opened on \u201cSite\u201d. Capture its graph:", "Waiting for \u2026", "One!\n\nTwo?\n  three  ", ""]


# (the wait window's words: each entry, and the Downloads folder it is made with, "" for none)
GATE = {"id": "x", "kind": "measurement", "as": "measurement", "name": "Truthear Gate", "site": "Hangout.Audio 5128",
        "link": "https://graph.hangout.audio/iem/5128/?share=Gate",
        "site_url": "https://graph.hangout.audio/iem/5128/", "site_page": False}
WINDOWS = {"a measurement": (GATE, "C:\\Users\\me\\Downloads"),
           "no folder": (GATE, ""),
           "a target": (dict(GATE, kind="target", name="JM-1"), "C:/Users/me/Downloads/"),
           "the database's page, no site's name": (dict(GATE, site_page=True, site=""), "C:\\Users\\me\\Downloads"),
           "a target of the database's page, long names": (
               dict(GATE, kind="target", site_page=True, name="\u202eGate\r\n" + "word " * 30, site="site " * 30), "")}


def qt_session():
    """Qt with no window (the offscreen platform)."""
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    from PySide6.QtWidgets import QApplication
    return QApplication.instance() or QApplication([])


def pictures():
    """The pictures the looks find, as files' bytes: plain ones of given sizes (PNG) and a striped one (PNG and a JPEG
    of quality 90, so half of it is a different picture)."""
    from PySide6.QtCore import QBuffer, QIODevice
    from PySide6.QtGui import QColor, QImage

    def plain(w, h):
        img = QImage(w, h, QImage.Format_RGB888)
        img.fill(QColor("white"))
        return img

    def striped(w, h):
        img = plain(w, h)
        for y in range(h):
            for x in range(0, w, 7):
                img.setPixelColor(x, y, QColor((x * 3) % 256, (y * 5) % 256, 90))
        return img

    def saved(img, fmt, quality=-1):
        buf = QBuffer()
        buf.open(QIODevice.WriteOnly)
        img.save(buf, fmt, quality)
        return bytes(buf.data())
    graph = striped(400, 300)
    return {"graph.png": saved(graph, "PNG"), "graph.jpg": saved(graph, "JPG", 90),
            "icon.png": saved(plain(299, 400), "PNG"), "first.png": saved(plain(500, 300), "PNG"),
            "second.png": saved(plain(700, 300), "PNG"), "first again.png": saved(plain(640, 360), "PNG")}


def looks(pw, downloads):
    """new_picture's answers, look by look, in empty folders of the stand-in Downloads: each answer None, or the
    picture's width and height and its JPEG mark; with the lists' state after the last look."""
    pics = pictures()
    out = {"pictures": {k: v.hex() for k, v in pics.items()}, "read_tries": pw.READ_TRIES}
    n = [0]

    def folder():
        n[0] += 1
        f = os.path.join(downloads, f"look {n[0]}")
        os.makedirs(f)
        return f

    def write(f, name, data, when=None):
        p = os.path.join(f, name)
        with open(p, "wb") as fh:
            fh.write(data)
        if when is not None:
            os.utime(p, (when, when))

    def look(f, state, times):
        old, pending, tries = state
        said = []
        for _ in range(times):
            img, jpeg = pw.new_picture(f, old, pending, tries)
            said.append(None if img is None else [img.width(), img.height(), jpeg])
        return said

    def lists(state):
        old, pending, tries = state
        return {"old": sorted(old or {}), "pending": sorted(pending), "tries": dict(sorted(tries.items()))}

    cases = {}
    f = folder()
    st = (pw.folder_pictures(f), {}, {})
    write(f, "Screenshot of the graph.png", pics["graph.png"])
    cases["new"] = {"looks": look(f, st, 2), **lists(st)}

    f = folder()
    st = (pw.folder_pictures(f), {}, {})
    whole = pics["graph.png"]
    write(f, "half.png", whole[:len(whole) // 2])
    half = look(f, st, 3)
    write(f, "half.png", whole)
    cases["half then whole"] = {"looks": half + look(f, st, 2), **lists(st)}

    f = folder()
    st = (pw.folder_pictures(f), {}, {})
    write(f, "half.png", whole[:100])
    cases["no picture"] = {"looks": look(f, st, pw.READ_TRIES + 2), **lists(st)}

    f = folder()
    st = (pw.folder_pictures(f), {}, {})
    for name in ("graph.png.crdownload", "graph.png.part"):
        write(f, name, whole)
    cases["download names"] = {"looks": look(f, st, 3), **lists(st)}

    f = folder()
    st = (pw.folder_pictures(f), {}, {})
    write(f, "icon.png", pics["icon.png"])
    cases["small"] = {"looks": look(f, st, 2), **lists(st)}

    f = folder()
    st = (pw.folder_pictures(f), {}, {})
    t = time.time()
    write(f, "first.png", pics["first.png"], t - 60)
    write(f, "second.png", pics["second.png"], t)
    cases["two new"] = {"looks": look(f, st, 2), **lists(st)}
    st = (pw.folder_pictures(f), {}, {})
    write(f, "first.png", pics["first again.png"])
    cases["old changed"] = {"looks": look(f, st, 2), **lists(st)}

    jpeg = pics["graph.jpg"]
    for name, part in (("half.jpg", jpeg[:len(jpeg) // 2]), ("whole.jpg", jpeg), ("most.jpeg", jpeg[:-2])):
        f = folder()
        st = (pw.folder_pictures(f), {}, {})
        write(f, name, part)
        cases[name] = {"looks": look(f, st, pw.READ_TRIES + 1), **lists(st)}
    out["cases"] = cases
    return out


def windows(pw):
    """The words of the wait window made for each of WINDOWS (never shown, so it watches nothing)."""
    kept, out = os.environ["AUTOEQSTUDIO_DOWNLOADS"], {}
    try:
        for name, (entry, folder) in WINDOWS.items():
            os.environ["AUTOEQSTUDIO_DOWNLOADS"] = folder
            w = pw.PictureWait(None, entry)
            out[name] = {"entry": entry, "folder": folder, "title": w.windowTitle(), "name": w.accessibleName(),
                         "description": w.accessibleDescription(), "heading": w.head.text(), "intro": w.intro.text()}
            w.deleteLater()
    finally:
        os.environ["AUTOEQSTUDIO_DOWNLOADS"] = kept
    return out


def main():
    qt_session()
    with app_copy() as app, fixed_clock():
        from eq import databases, service
        from ui import picture_wait as pw
        from_copy(app, service, databases, pw)
        top = app.top

        def plain(v):
            return json.loads(json.dumps(v).replace(json.dumps(top)[1:-1], "{studio}"))

        def ask(path, body=None):
            return plain(service.call(path, json.loads(json.dumps(body if body is not None else {}))))

        out = {}
        cfg = ask("/api/state")["settings"]
        saved = ask("/api/listen/save", {"device": "Selftest IEM", "eqs": [{"name": "A", "filters": F}]})
        out["listen"] = {"wrong_kinds": ask("/api/listen", {"kind": "measurement", "name": 5, "names": 4,
                                                            "content": 9}),
                         "saved": saved, "read": ask("/api/listen", {"device": "Selftest IEM"})}
        ask("/api/listen/save", {"device": "Selftest IEM", "eqs": []})

        databases.refresh_now(databases.sites_for(cfg))
        it = next(i for i in databases.items() if i.get("link") and i["name"] == "Truthear Gate")
        out["db_entry"] = {"found": ask("/api/db/entry", {"id": it["id"]}),
                           "missing": ask("/api/db/entry", {"id": "no-such-entry"})}

        out["compare"] = {"query": ask("/api/compare/query", {"settings": cfg}),
                          "average_odd": ask("/api/compare/average", {"keys": "x", "name": 3}),
                          "lists_not_ready": service.LISTS_NOT_READY}

        out["words"] = {
            "one_line": [[t, pw.one_line(t)] for t in TEXTS],
            "short_words": [[t, pw.short_words(t)] for t in TEXTS],
            "spoken": [[t, pw.spoken(t)] for t in SPOKEN],
            "steps": {f"{page} {folder}": pw.PictureWait.steps(SimpleNamespace(entry={"site_page": page},
                                                                                folder="x" if folder else ""))
                      for page in (False, True) for folder in (False, True)},
            "where": {str(folder): pw.PictureWait.where_text(SimpleNamespace(folder="x" if folder else ""))
                      for folder in (False, True)},
            "big_enough": [[w, h, pw.big_enough(SimpleNamespace(width=lambda w=w: w, height=lambda h=h: h))]
                           for w, h in ((400, 199), (400, 200), (299, 400), (300, 200))],
        }
        downloads = os.environ["AUTOEQSTUDIO_DOWNLOADS"]
        out["windows"] = windows(pw)
        out["looks"] = looks(pw, downloads)
        write_fixture(OUT, out)


if __name__ == "__main__":
    main()
