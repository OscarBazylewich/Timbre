"""Records what the app does today with Settings › Features and the values hidden features put aside (ui\\features.py,
ui\\eq_page_kept.py), as the fixtures the Rust studio crate's shell is checked against
(rust/studio/tests/fixtures/shell.json). Run it again after a change to ui\\features.py, ui\\eq_page_kept.py, the
Settings fold's boxes in ui\\eq_settings.py or eq\\eq_apps.py:

    ".venv\\Scripts\\python.exe" -X utf8 rust\\tools\\record_shell_fixtures.py

It works on a temporary copy of the app as the tag python-final has it (fixtures_common.py: never your files,
settings, Equalizer APO or registry) and calls the app's own functions, with no window made:
- ui.features: read and read_defaults of odd and older settings; what choose and set_defaults keep, one after the
  other, on a stand-in switcher.
- ui.eq_page_kept's EqKept on a stand-in page (Make an EQ's settings, the app's tables and the Settings fold's
  boxes, their paths read from eq_settings.py): for every EQ app, the settings with that app's own values
  (_take_settings then puts nothing aside) and the same settings with changes of yours, before and after
  _take_adjust and _take_settings, what each put aside, and the settings after _give_adjust and _give_settings
  (each as its changes from the defaults, by path).
The copy goes to the Recycle Bin at the end.
"""
import copy
import os
import re
import sys
import types

from fixtures_common import ROOT, app_copy, from_copy, write_fixture

OUT = os.path.join(ROOT, "rust", "studio", "tests", "fixtures", "shell.json")

SELECTIONS = [
    {}, {"features": "x"}, {"features": {"mode": "expert"}}, {"features": {"mode": "simple"}},
    {"features": {"mode": "custom", "on": ["history", "nothing"]}},
    {"features": {"mode": "custom", "on": ["sliders", "trace"], "defaults": False}},
    {"features": {"mode": "custom", "on": "trace"}},
    {"features": {"mode": "advanced", "on": ["trace"], "defaults": True}},
    {"features": {"mode": "custom", "on": ["trace"], "defaults": {"simple": False, "custom": False}}},
    {"features": {"mode": "simple", "on": [], "defaults": {"simple": False, "custom": False}}},
    {"features": {"mode": "custom", "on": [], "defaults": {"custom": "yes"}}},
    {"features": {"mode": "custom", "on": ["trace", "history", "manual"], "defaults": "yes"}},
]
# (what Settings and Select features… do, one after the other: (the call, its arguments))
STEPS = [
    ("choose", "simple", None, None), ("choose", "custom", None, None), ("choose", "custom", ["trace", "manual"], None),
    ("choose", "advanced", None, None), ("choose", "custom", None, None), ("set_defaults", False, None, None),
    ("choose", "simple", None, True), ("choose", "custom", ["history", "nothing"], False), ("set_defaults", True, None, None),
]


class Sw:
    """The switcher as features.py uses it: its settings, saved in memory."""

    def __init__(self, s):
        self.s = s

    def save(self):
        pass


def record_features(features):
    reads = [{"settings": s, "read": [features.read(s)[0], sorted(features.read(s)[1])],
              "defaults": features.read_defaults(s)} for s in SELECTIONS]
    sw, steps = Sw({}), []
    features.load({}, sw)
    for call, a, b, c in STEPS:
        if call == "choose":
            features.choose(sw, a, b, c)
        else:
            features.set_defaults(sw, a)
        steps.append({"call": call, "a": a, "on": b, "defaults": c, "kept": copy.deepcopy(sw.s["features"]),
                      "shown": sorted(features.keys_on())})
    features.load({})
    return {"reads": reads, "steps": steps}


def leaves(v, at=""):
    """Every value of a settings dict by its path (a list counts as one value)."""
    if isinstance(v, dict) and v:
        out = {}
        for k, x in v.items():
            out.update(leaves(x, f"{at}.{k}" if at else k))
        return out
    return {at: v}


def changed(S, base):
    """What S holds that base doesn't, as {path: value}: the Rust check sets them over the defaults."""
    a, b = leaves(S), leaves(base)
    return {p: v for p, v in a.items() if p not in b or b[p] != v or type(b[p]) is not type(v)}


def paths_of(eq_settings_source):
    """The Settings fold's boxes, in their order: the form's and the adv_form's fields."""
    at = eq_settings_source.index("self.form = Form([")
    end = eq_settings_source.index("# (History's two settings")
    found = re.findall(r'"((?:scoring|best_fit|site|performance)\.[\w.]+)"', eq_settings_source[at:end])
    fields = [p for p in dict.fromkeys(found) if p != "best_fit.layout"]
    computer = [p for p in fields if p.startswith(("site.", "performance."))]
    from eq import exports
    return [p for p in fields if p not in computer] + ["export." + f for f in exports.FORMATS] + computer


def record_kept(settings, eq_apps, eq_page, kept_module, source):
    fields = paths_of(source)
    meta = {"defaults": settings.DEFAULTS, "limits": {**settings.LIMITS, **settings.UI_LIMITS},
            "eq_apps": eq_apps.listing()}

    def page(S):
        p = object.__new__(kept_module.EqKept)
        p.S, p.meta, p._kept_dirty = S, meta, False
        p.settings = types.SimpleNamespace(
            eq_settings=settings, auto_paths=[x for ps in settings.AUTO_PATHS.values() for x in ps],
            form=types.SimpleNamespace(fields=dict.fromkeys(fields)), adv_form=types.SimpleNamespace(fields={}))
        p.eq_app = lambda key=None: eq_page.EqPage.eq_app(p, key)
        p.bands_of = lambda a: eq_page.EqPage.bands_of(p, a)
        return p

    out = []
    keys = [""] + [r["key"] for r in meta["eq_apps"]]
    for key in keys:
        S = copy.deepcopy(settings.DEFAULTS)
        S["eq_app"] = key
        p = page(S)
        for path, v in p.app_values().items():
            settings.set_path(S, path, copy.deepcopy(v))
        S = settings.with_auto(S)
        yours = copy.deepcopy(S)
        yours["target_adjust"]["tilt"] = -0.5
        yours["scoring"]["ear_db"] = 0.4
        yours["best_fit"]["q_max"] = [3.0]
        yours["auto"]["manual"] = ["best_fit.q_max", "scoring.ear_db"]
        yours["export"]["graphic"] = not yours["export"]["graphic"]
        yours["performance"]["cores"] = 4
        for case, start in (("app", S), ("yours", yours)):
            p = page(copy.deepcopy(start))
            adjust, setts = p._take_adjust(), p._take_settings()
            after = copy.deepcopy(p.S)
            back = None
            if adjust is not None or setts is not None:
                if adjust is not None:
                    p._give_adjust(copy.deepcopy(adjust))
                if setts is not None:
                    p._give_settings(copy.deepcopy(setts))
                back = p.S
            D = settings.DEFAULTS
            out.append({"app": key, "case": case, "before": changed(start, D), "adjust": adjust, "settings": setts,
                        "after": changed(after, D), "back": back and changed(back, D)})
    return {"paths": fields, "cases": out}


def main():
    if sys.argv[1:]:
        raise SystemExit(__doc__)
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    with app_copy() as app:
        from eq import eq_apps, exports, settings
        from ui import eq_page, eq_page_kept, eq_settings, features
        from_copy(app, eq_apps, exports, settings, eq_page, eq_page_kept, eq_settings, features)
        with open(eq_settings.__file__, encoding="utf-8") as fh:
            source = fh.read()
        kept = record_kept(settings, eq_apps, eq_page, eq_page_kept, source)
        write_fixture(OUT, {"features": record_features(features), **kept})
        print(f"{OUT}: {len(kept['cases'])} cases of kept values, {len(kept['paths'])} boxes")


if __name__ == "__main__":
    main()
