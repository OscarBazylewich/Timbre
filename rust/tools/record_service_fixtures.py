"""Records Make an EQ's requests and answers as tests\\eq\\test_service.py makes them (eq\\service.py), as the fixtures
the Rust studio crate's commands are checked against (rust/studio/tests/fixtures/service.json). Run it again after a
change to eq\\service.py or the parts it calls:

    ".venv\\Scripts\\python.exe" rust\\tools\\record_service_fixtures.py

It works on a temporary copy of the app as the tag python-final has it (fixtures_common.py: never your files,
settings, Equalizer APO or registry; the tests' small database lists; offline) holding the sample target and the
sample device's measurements, as the Rust test kit's studio does, with the clock fixed. Each request goes through
JSON text both ways, as the page's did. What is kept:
- the chain's requests in test_service.py's order, on settings S (/api/state's, 2 CPU cores): the state, the
  curves (and the Guide's example filters on them, ui\\guide_demos.py's demo_filters), the analysis, the automatic
  values, Save filters in every format (each file's text; a WAV's length),
  your own file name and the question before replacing, the filters as text, a dropped target added and moved, a set
  of files numbered as one, and the plain words of wrong requests;
- the direct calls of its other checks: Use refusing an unknown "as", Preview unsmoothed, History's answer to a Save,
  a dropped file losing an old record, an add with a source (and sources of a wrong type).
Not kept: a run's results (the app's Best fit is the fit-method study's, not 1.7.17's: plan 3.9, R4b), its times,
and the time estimate's seconds (Rust's fits cost less: R6's costs). Paths are written with "{studio}" for the copy's
folder; times are left out. The copy goes to the Recycle Bin at the end.
"""
import ast
import json
import os
from types import SimpleNamespace

from fixtures_common import ROOT, app_copy, fixed_clock, from_copy, write_fixture

OUT = os.path.join(ROOT, "rust", "studio", "tests", "fixtures", "service.json")
CURVE = "".join(f"{20 * 1.1 ** i:.2f}\t{80 + i % 5}\n" for i in range(80))
FL = [{"type": "PK", "freq": 1000, "gain": -2, "q": 1}]
F = [{"type": "PK", "freq": 1000, "gain": -2, "q": 1}, {"type": "PK", "freq": 3000, "gain": 3, "q": 2}]
FORMATS = ("apo", "graphic", "poweramp", "uapp", "soundsource", "voicemeeter", "rockbox", "convolution")
HANGOUT = "https://graph.hangout.audio/iem/5128/"
DROPPED = "Frequency;dB\n" + "".join(f"{20 * 1.1 ** i:.2f};{80 + i % 5},5\n".replace(".", ",", 1) for i in range(80))


def demo_filters_of(app_folder):
    """ui\\guide_demos.py's demo_filters, taken from the copy's file alone: its module brings in the window toolkit,
    which a recorder has no need of."""
    path = os.path.join(app_folder, "ui", "guide_demos.py")
    with open(path, encoding="utf-8") as fh:
        tree = ast.parse(fh.read(), path)
    fn = next(n for n in tree.body if isinstance(n, ast.FunctionDef) and n.name == "demo_filters")
    found = {}
    exec(compile(ast.Module(body=[fn], type_ignores=[]), path, "exec"), found)
    return found["demo_filters"]


def main():
    with app_copy() as app, fixed_clock():
        from eq import rigs, service
        from_copy(app, service, rigs)
        top = app.top

        def plain(v):
            """v through JSON text, with the copy's folder written "{studio}"."""
            text = json.dumps(v).replace(json.dumps(top)[1:-1], "{studio}")
            return json.loads(text)

        def ask(path, body=None):
            return plain(service.call(path, json.loads(json.dumps(body if body is not None else {}))))

        def small(s):
            s["auto"]["enabled"] = False
            s["best_fit"].update(filter_counts=[3, 5], q_max=[2], gain_max=[6], random_starts=2, seed_with_site=True)
            return s

        def every_format(s):
            s["export"].update({k: True for k in FORMATS})
            return s

        out = {}
        state = ask("/api/state")
        out["state"] = state
        s = json.loads(json.dumps(state["settings"]))  # (S changes along the way; the state stays as answered)
        s["performance"]["cores"] = 2
        out["settings_saved"] = ask("/api/settings", {"settings": s})
        out["curves"] = ask("/api/curves", {"settings": s})
        demo = demo_filters_of(os.path.dirname(os.path.dirname(service.__file__)))
        out["example_filters"] = plain(demo(SimpleNamespace(curves=out["curves"], S=s)))
        an = ask("/api/analysis", {"settings": s})
        out["analysis"] = an
        out["auto"] = ask("/api/auto", {"settings": s, "analysis": an})
        s = every_format(small(s))
        out["S"] = s

        saved = ask("/api/export", {"settings": s, "filters": F, "preamp": -3, "name": "Selftest - best fit 2f"})
        texts = {}
        for fmt, p in (saved.get("written") or {}).items():
            real = p.replace("{studio}", top)
            if p.endswith(".wav"):
                texts[fmt] = {"bytes": os.path.getsize(real)}
            else:
                with open(real, "rb") as fh:
                    texts[fmt] = {"latin1": fh.read().decode("latin-1")}
        out["export"] = {"answer": saved, "files": texts}
        own = {"settings": s, "filters": F, "preamp": -3, "name": "My: EQ?", "formats": ["apo", "poweramp"]}
        out["own_name"] = [ask("/api/export", own), ask("/api/export", dict(own, filters=F[:1])),
                           ask("/api/export", dict(own, filters=F[:1], formats=["apo"], replace=True))]
        out["text"] = ask("/api/text", {"settings": s, "filters": F, "preamp": -3})

        added = ask("/api/files/add", {"kind": "auto", "name": "Selftest target.txt", "content": DROPPED, "settings": s})
        moved = ask("/api/files/move", {"kind": "target", "name": "Selftest target.txt",
                                        "settings": added.get("settings", s)})
        removed = ask("/api/files/remove", {"kind": "measurement", "names": ["Selftest target.txt"], "settings": s})
        out["dropped"] = [added, moved, removed]

        def lr(r_db):
            return [{"name": "Selftest set L.txt", "content": DROPPED},
                    {"name": "Selftest set R.txt", "content": DROPPED.replace(";8", f";{r_db}")}]
        first = ask("/api/files/add", {"kind": "measurement", "files": lr(7), "settings": s})
        second = ask("/api/files/add", {"kind": "measurement", "files": lr(6), "settings": s})
        ask("/api/files/remove", {"kind": "measurement", "settings": s, "names": [
            "Selftest set L.txt", "Selftest set R.txt", "Selftest set (2) L.txt", "Selftest set (2) R.txt"]})
        out["set"] = [first, second]

        out["missing_id"] = {p: ask(p, {"src": "pc"}) for p in ("/api/use", "/api/preview")}
        out["not_a_dict"] = plain(service.call("/api/files/move", ["not", "a", "dict"]))
        out["no_kind"] = ask("/api/files/move", {"settings": s})
        out["wrong_kinds"] = [ask(p, {"kind": "measurement", "name": 5, "names": 4, "content": 9}).get("error", "")
                              for p in ("/api/files/add", "/api/files/remove", "/api/files/move")]
        out["open_refused"] = [ask("/api/open", b) for b in ({"path": "C:\\Windows"}, {}, {"what": {"a": 1}},
                                                            {"path": ""})]

        try:
            service.use({"src": "app", "kind": "measurement", "names": ["x"], "as": "Target"})
            out["use_unknown_as"] = None
        except ValueError as e:
            out["use_unknown_as"] = str(e)
        target = state["inputs"]["active_target"]
        body = {"src": "app", "kind": "target", "names": [target], "settings": s}
        out["preview"] = {"usual": ask("/api/preview", body),
                          "edited": ask("/api/preview", dict(body, settings=dict(s, site=dict(s["site"],
                                                                                            smooth_level=0)))),
                          "plain": ask("/api/preview", dict(body, unsmoothed=True))}
        out["history_add"] = plain(service.history_add({"entry": {
            "key": "h-1", "filters": FL, "site": {"smooth_level": 5}, "rig_convert": False, "band": [20, 12000]}}))

        rigs.record_source(["Forget L.txt"], {"site": "Fake DB", "rig": "711"})
        service.files_add({"kind": "measurement", "name": "Forget L.txt", "content": CURVE, "settings": s})
        out["forgotten"] = "Forget L.txt" not in rigs.sources()
        service.files_remove({"kind": "measurement", "names": ["Forget L.txt"], "settings": s})

        src = {"site_url": HANGOUT, "site": "Hangout.Audio IEMs (Crinacle, 5128)", "name": "Truthear Gate",
               "link": HANGOUT + "?share=Gate", "tag": "Hangout 5128", "id": "x"}
        one = plain(service.files_add({"kind": "measurement", "files": [{"name": "Traced one.txt", "content": CURVE}],
                                       "settings": s, "source": src}))
        records = {"one": rigs.sources().get("Traced one.txt")}
        rigs.record_source(["Traced one (2).txt"], src)
        two = plain(service.files_add({"kind": "measurement", "settings": s, "files": [
            {"name": "Traced one.txt", "content": CURVE.replace("\t8", "\t7")}]}))
        records["two"] = {"names": two["names"], "kept": sorted(rigs.sources())}
        service.files_add({"kind": "measurement", "files": [{"name": "Traced two.txt", "content": CURVE}],
                           "settings": s, "source": dict(src, site_url="https://unknown.example/")})
        records["unknown_site"] = rigs.sources().get("Traced two.txt")
        wrong = {}
        for i, bad in enumerate(({"site_url": ["x"]}, {"site_url": {"x": 1}}, 5)):
            r = service.files_add({"kind": "measurement", "files": [{"name": f"Odd source {i}.txt", "content": CURVE}],
                                   "settings": s, "source": bad})
            wrong[str(i)] = [r["names"], f"Odd source {i}.txt" in rigs.sources()]
        service.files_add({"kind": "measurement", "files": [{"name": "Odd source 9.txt", "content": CURVE}],
                           "settings": s, "source": {"site_url": HANGOUT, "site": src["site"],
                                                     "name": ["not", "text"], "rig": 5}})
        records["wrong_types"] = wrong
        records["text_only"] = rigs.sources().get("Odd source 9.txt")
        out["sources"] = {"one": one["names"], "records": records}
        write_fixture(OUT, out)


if __name__ == "__main__":
    main()
