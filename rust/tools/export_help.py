"""Exports Help's words and the Guide's from python-final once (plan 1.5 and T10: from then on the JSON is their
source), and records how 1.7.17's Help window shows them, for the new Help's checks:

- web\\src\\lib\\help\\help-data.json: HELP (each key's tooltip line and its See-also ids), the start page's
  intro and 5 steps, the 5 groups of terms, the 16 questions, the 13 groups of All settings with All settings' own
  line, the EQ apps of "Load the EQ in your EQ app" by key (their names and platforms; their steps are the entry's
  words), and the Guide's 42 steps' words (each step's chapter, title, words and the words of its demo, with the
  code between words named where a step's words change with the page), as TS-D18 asks;
- web\\tests\\help\\fixtures\\python-help.json: what 1.7.17's help_window.py makes of them: its contents (groups and
  entry ids), each entry's Related links, help_key and entry_for of every key and the variants a settings box asks
  with, tag()'s tooltip and screen-reader name for every key, every page as plain text (QTextBrowser's), and what the
  contents and the page show for a list of searches;
- with --pictures DIR: today's Help window drawn off screen (Qt's offscreen platform, no window), light and dark, at
  its start page and at Filter counts to try (demo J's entry), as help-today-<look>-<page>.png in DIR.

    PY = "<main folder>\\.venv\\Scripts\\python.exe" -X utf8
    PY rust\\tools\\export_help.py [--pictures DIR]

It works on a temporary copy of python-final's app (fixtures_common.py: never your files, settings or Equalizer APO)
with the copy's own modules, Qt off screen. Each file is written to <name>.tmp, then put in its place, only while
nothing of the app came from outside the copy and the guard refused nothing. The copy goes to the Recycle Bin.
"""
import ast
import json
import os
import re
import sys

from fixtures_common import ROOT, Checks, app_copy, faults, from_copy

DATA = os.path.join(ROOT, "web", "src", "lib", "help", "help-data.json")
FIXTURE = os.path.join(ROOT, "web", "tests", "help", "fixtures", "python-help.json")

# (searches whose result the new Help must give as 1.7.17's did: test_help.py's, each EQ app's name, odd words)
SEARCHES = ["rig change database", "zzzz qqqq", "rig", "filter", "rig change", "Qudelix-T71", "RIG Change",
            "  pre-amp  ", "q", "the", "ⓘ", "5128 ⇄", "“custom”", "AutoEQ", "Equalizer APO", "seal leak", "x" * 3]
# (a search made while another entry is on the page: (entry shown first, words))
SEARCHES_FROM = [("unit-conversion", "rig change"), ("rig-tags", "zzzz qqqq"), ("set-best-fit-filter-counts", "filter"),
                 ("start", "filter"), ("settings", "rig"), ("q-error", "")]


def write(path, text, app):
    """A file written whole to <path>.tmp, then put in path's place (LF line ends)."""
    found = faults(app)
    if found:
        raise SystemExit(f"{path}: {'; '.join(found)}: nothing exported")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path + ".tmp", "w", encoding="utf-8", newline="\n") as fh:
        fh.write(text)
    os.replace(path + ".tmp", path)
    print(path, os.path.getsize(path) // 1024, "KB")


# ---------------------------------------------------------------- the Guide's words, read from the code (ast)
def _pieces(node, src, local=None):
    """The words an expression makes, in order: its strings, joined where they follow each other; {"code": "..."}
    for a part the page fills in; {"if": "...", "then": [...], "else": [...]} for a choice between words. A part that
    is a name given words in the step function (`local`: name to expression), or a call of such a name, also has
    those words ("is")."""
    local = local or {}
    if isinstance(node, ast.Constant) and isinstance(node.value, str):
        out = [node.value]
    elif isinstance(node, ast.BinOp) and isinstance(node.op, ast.Add):
        out = _pieces(node.left, src, local) + _pieces(node.right, src, local)
    elif isinstance(node, ast.JoinedStr):
        out = []
        for v in node.values:
            out += [v.value] if isinstance(v, ast.Constant) else [{"code": ast.get_source_segment(src, v.value)}]
    elif isinstance(node, ast.Lambda):
        out = _pieces(node.body, src, local)
    elif isinstance(node, ast.IfExp):
        out = [{"if": ast.get_source_segment(src, node.test), "then": _pieces(node.body, src, local),
                "else": _pieces(node.orelse, src, local)}]
    else:
        name = node.id if isinstance(node, ast.Name) else (
            node.func.id if isinstance(node, ast.Call) and isinstance(node.func, ast.Name) and not node.args else None)
        piece = {"code": ast.get_source_segment(src, node)}
        if name in local:
            piece["is"] = _pieces(local[name], src)
        out = [piece]
    joined = []
    for p in out:
        if isinstance(p, str) and joined and isinstance(joined[-1], str):
            joined[-1] += p
        else:
            joined.append(p)
    return joined


def _words(node, src, local=None):
    """A step's words: a string when they never change, else their pieces."""
    p = _pieces(node, src, local)
    return p[0] if len(p) == 1 and isinstance(p[0], str) else {"pieces": p}


def _locals_with_words(fn):
    """{name: expression} of the step function's own names that hold words: `name = <words>` (a string, a choice of
    strings) or `name = lambda: <words>`, as guide_trace's `sample` and guide_eq's `example`."""
    out = {}
    for n in fn.body:
        if isinstance(n, ast.Assign) and len(n.targets) == 1 and isinstance(n.targets[0], ast.Name):
            v = n.value.body if isinstance(n.value, ast.Lambda) else n.value
            if any(isinstance(x, ast.Constant) and isinstance(x.value, str) and x.value for x in ast.walk(v)):
                out[n.targets[0].id] = v
    return out


def _says(node, src):
    """Every "say" of a demo inside `node`, in the code's order: {"say": ...} in a demo action, say=... in a call and
    api.say(...)."""
    found = []
    for n in ast.walk(node):
        if isinstance(n, ast.Dict):
            for k, v in zip(n.keys, n.values):
                if isinstance(k, ast.Constant) and k.value == "say":
                    found.append((n.lineno, n.col_offset, _words(v, src)))
        elif isinstance(n, ast.Call):
            for kw in n.keywords:
                if kw.arg == "say":
                    found.append((kw.value.lineno, kw.value.col_offset, _words(kw.value, src)))
            f = n.func
            if isinstance(f, ast.Attribute) and f.attr == "say" and n.args:
                found.append((n.lineno, n.col_offset, _words(n.args[0], src)))
    return [w for _l, _c, w in sorted(found, key=lambda x: (x[0], x[1]))]


def guide_steps(path, function):
    """The steps of the Guide made by `function` in the file at `path`: [{chapter, title, text, alt_text?, says,
    demo_words}] in the steps' order. A step's demo names its own functions (find_target_demo…): their words are
    given as demo_words, by name."""
    with open(path, encoding="utf-8") as fh:
        src = fh.read()
    tree = ast.parse(src)
    fn = next(n for n in ast.walk(tree) if isinstance(n, ast.FunctionDef) and n.name == function)
    inner = {n.name: n for n in ast.walk(fn) if isinstance(n, ast.FunctionDef) and n is not fn}
    steps_list = next(n.value for n in ast.walk(fn) if isinstance(n, ast.Assign)
                      and any(isinstance(t, ast.Name) and t.id == "steps" for t in n.targets))
    local = _locals_with_words(fn)
    out = []
    for d in steps_list.elts:
        step = {}
        for k, v in zip(d.keys, d.values):
            key = k.value
            if key in ("chapter", "title"):
                step[key] = v.value
            elif key in ("text", "alt_text"):
                step[key] = _words(v, src, local)
        step["says"] = _says(d, src)
        used = sorted({n.id for n in ast.walk(d) if isinstance(n, ast.Name) and n.id in inner})
        demo = {name: _says(inner[name], src) for name in used}
        step["demo_words"] = {k: v for k, v in demo.items() if v}
        out.append(step)
    return out


def module_says(path):
    """{function: [words]} of the module-level functions of a file that say something (guide_demos.py's helpers)."""
    with open(path, encoding="utf-8") as fh:
        src = fh.read()
    tree = ast.parse(src)
    out = {}
    for n in tree.body:
        if isinstance(n, ast.FunctionDef):
            said = _says(n, src)
            if said:
                out[n.name] = said
    return out


# ---------------------------------------------------------------- 1.7.17's Help window, read back
def plain_lines(text):
    return [line.strip() for line in text.split("\n") if line.strip()]


def contents_state(w):
    """The contents as they show: the rows in sight in their order (a row is in sight when it isn't hidden and each
    group around it is open), and the groups open."""
    from PySide6.QtCore import Qt
    from PySide6.QtWidgets import QTreeWidgetItemIterator
    rows, opened = [], []
    it = QTreeWidgetItemIterator(w.toc)
    while it.value():
        item = it.value()
        anchor = item.data(0, Qt.UserRole)
        seen, p = not item.isHidden(), item.parent()
        while seen and p is not None:
            seen = not p.isHidden() and p.isExpanded()
            p = p.parent()
        if seen:
            rows.append(anchor)
        if item.childCount() and item.isExpanded() and not item.isHidden():
            opened.append(anchor)
        it += 1
    cur = w.toc.currentItem()
    return {"rows": rows, "open": opened, "current": cur.data(0, Qt.UserRole) if cur is not None else None}


def record_window(hw, checks):
    """What 1.7.17's Help window makes of its words: its contents, pages and searches."""
    from PySide6.QtWidgets import QWidget
    from ui.help_texts import HELP
    w = hw.HelpWindow()
    w.resize(1000, 760)
    by = hw._by_id()
    out = {"sections": [[t, sid, [e["id"] for e in entries]] for t, sid, entries in w.sections],
           "by_id": {i: {"title": e["title"], "see": [s for s in e.get("see") or []]} for i, e in by.items()}}
    variants = []
    for k in HELP:
        variants += [k, k + ".0", k + ".1", k + ".3", k + "_high", k + "_max"]
    variants += ["scoring.band_hz.1", "best_fit.freq_range.1", "best_fit.bands.freqs.4", "best_fit.gain_max",
                 "target_adjust.bass_q.1", "nothing", "", "#nothing", "slot:nothing", "export.apo.1"]
    variants = list(dict.fromkeys(variants))
    out["help_key"] = {v: hw.help_key(v) for v in variants}
    out["entry_for"] = {v: hw.entry_for(v) for v in variants}
    tags = {}
    for v in variants:
        box = QWidget()
        hw.tag(box, v)
        tags[v] = [box.toolTip(), box.accessibleName()]
        box.deleteLater()
    out["tags"] = tags
    # (the keys 1.7.17's screens tag their controls with: help_window.tag(<control>, "<key>") in every ui file, read
    # as tests\ui\test_help.py's test_links_and_f1_keys reads them; a settings box's own path is tagged by forms.py)
    ui = os.path.dirname(hw.__file__)
    tagged = set()
    for name in sorted(os.listdir(ui)):
        if name.endswith(".py"):
            with open(os.path.join(ui, name), encoding="utf-8") as fh:
                tagged |= set(re.findall(r'help_window\.tag\([^,]+, "([^"]+)"\)', fh.read()))
    out["tagged"] = sorted(tagged)
    anchors =["start", "settings"] + [sid for _t, sid, _e in w.sections] + list(by)
    pages = {}
    for a in anchors:
        w.show_page(a)
        pages[a] = plain_lines(w.view.toPlainText())
    out["pages"] = pages
    out["ui"] = {"placeholder": w.q.placeholderText(), "contents": w.toc.accessibleName(),
                 "page": w.view.accessibleName(), "start": w.items["start"].text(0),
                 "settings": w.items["settings"].text(0), "questions": w.items["questions"].text(0),
                 "title": w.windowTitle()}
    # (a fresh window for the searches: its first page, as the app shows it first)
    w.close()
    w = hw.HelpWindow()
    w.resize(1000, 760)
    out["first"] = dict(contents_state(w), page=w.page_now)
    searches = []

    def one(q, start):
        w.q.setText("")
        if start is not None:
            w.show_entry(start)
        w.q.setText(q)
        s = contents_state(w)
        text = plain_lines(w.view.toPlainText())
        s.update(q=q, start=start, found=w.found, page=w.page_now, no_results=bool(q.split()) and not w.found,
                 page_first_line=text[0] if text else "")
        searches.append(s)
    for q in SEARCHES:
        one(q, "start")
    from eq import eq_apps
    for a in eq_apps.APPS.values():
        one(a["name"], "start")
    for start, q in SEARCHES_FROM:
        one(q, start)
    # (the search cleared after one: the groups closed but the one of the entry shown)
    for q in ("filter", "zzzz qqqq", "rig"):
        w.q.setText("")
        w.show_entry("start")
        w.q.setText(q)
        w.q.setText("")
        searches.append(dict(contents_state(w), q=q, cleared=True, page=w.page_now))
    out["searches"] = searches
    w.q.setText("zzzz qqqq")
    out["ui"]["no_results"] = plain_lines(w.view.toPlainText())[0]
    # (going to an entry: its groups opened, its row the current one, the search cleared when it hid it)
    goes = []
    for q, entry in (("", "set-best-fit-filter-counts"), ("rig", "set-best-fit-filter-counts"), ("", "questions"),
                     ("filter", "rig-tags"), ("", "sg-settings-fit"), ("", "settings")):
        w.q.setText("")
        w.show_entry("start")
        w.q.setText(q)
        w.show_entry(entry)
        goes.append(dict(contents_state(w), q=q, entry=entry, page=w.page_now, search=w.q.text()))
    out["goes"] = goes
    w.q.setText("")
    w.close()
    checks.check("1.7.17's Help: every entry and group has its page", all(pages[a] for a in anchors),
                 [a for a in anchors if not pages[a]])
    return out


def pictures(hw, folder, theme, qapp):
    """Today's Help window, light and dark, at its start page and at Filter counts to try, drawn off screen."""
    os.makedirs(folder, exist_ok=True)
    for dark in (False, True):
        theme.apply(qapp, dark=dark, contrast=False)
        for name, entry in (("start", None), ("filter-counts", "set-best-fit-filter-counts")):
            w = hw.HelpWindow()
            w.resize(1000, 760)
            if entry:
                w.show_entry(entry)
            for _ in range(5):
                qapp.processEvents()
            path = os.path.join(folder, f"help-today-{'dark' if dark else 'light'}-{name}.png")
            w.grab().save(path)
            print(path)
            w.close()
            w.deleteLater()


# ---------------------------------------------------------------- the data
def data_of(app):
    from ui import help_text_apps, help_text_eq, help_text_trace, help_text_terms
    from ui.help_texts import HELP, WIKI
    from_copy(app, help_text_apps, help_text_eq, help_text_trace, help_text_terms)
    ui = os.path.join(app.top, "app", "ui")
    help_ = {}
    for k, h in HELP.items():
        line, see = (h[0], list(h[1:])) if isinstance(h, list) else (h, [])
        help_[k] = {"line": line, "see": see}
    settings = [{"title": g["title"], "items": [dict(e) for e in g["items"]]} for g in WIKI["settings"]]
    from ui import guide_eq, guide_trace
    from_copy(app, guide_eq, guide_trace)
    return {
        "about": "Help's words and the Guide's, exported once from python-final (d8313c9) by "
                 "rust/tools/export_help.py; from then on this file is their source (plan 1.5, T10). help: each "
                 "Help key's tooltip line (empty: no tooltip, the key kept for the entry it opens, the "
                 "screen-reader name and the Related links) and its Related ids. guide: each step's words; a part that the page fills in is "
                 "{code}, a choice of words {if, then, else}.",
        "help": help_,
        "intro": WIKI["intro"],
        "steps": list(WIKI["steps"]),
        "terms": [{"title": g["title"], "terms": [dict(t) for t in g["terms"]]} for g in WIKI["groups"]],
        "questions": [dict(q) for q in WIKI["questions"]],
        "settings": settings,
        "settings_intro": None,  # (set from the page below)
        "load_eq": [{"platform": p, "apps": [[k, n] for k, n, _s in apps]} for p, apps in help_text_apps.LOAD_EQ],
        "guide": {
            "eq": guide_steps(os.path.join(ui, "guide_eq.py"), "eq_steps"),
            "tracer": guide_steps(os.path.join(ui, "guide_trace.py"), "trace_steps"),
            "demo_words": module_says(os.path.join(ui, "guide_demos.py")),
            "step_features": {k: list(v) for k, v in guide_eq.STEP_FEATURES.items()},
            "tool_demo": dict(guide_trace.TOOL_DEMO),
        },
    }


def main():
    out_pictures = sys.argv[sys.argv.index("--pictures") + 1] if "--pictures" in sys.argv else None
    os.environ["QT_QPA_PLATFORM"] = "offscreen"
    # (Qt's offscreen platform has no fonts of its own: Windows' fonts, as the app has them on the screen)
    os.environ["QT_QPA_FONTDIR"] = os.path.join(os.environ.get("WINDIR", r"C:\Windows"), "Fonts")
    checks = Checks()
    with app_copy() as app:
        from PySide6.QtWidgets import QApplication
        qapp = QApplication.instance() or QApplication([])
        from ui import help_window as hw
        from ui import theme
        from_copy(app, hw, theme)
        theme.apply(qapp, dark=False, contrast=False)
        data = data_of(app)
        fixture = record_window(hw, checks)
        intro = fixture["pages"]["settings"][1]
        checks.check("All settings' own line is its page's second line", intro.startswith("Each setting in full."),
                     intro)
        data["settings_intro"] = intro
        n_steps = (len(data["guide"]["eq"]), len(data["guide"]["tracer"]))
        checks.check("the Guide's 42 steps (Make an EQ's 28, the tracer's 14), each with its chapter, title and words",
                     n_steps == (28, 14) and all(s.get("chapter") and s.get("title") and s.get("text")
                                                 for s in data["guide"]["eq"] + data["guide"]["tracer"]), n_steps)
        lines = sum(1 for h in data["help"].values() if h["line"])
        checks.check("HELP: 120 keys, 30 with a tooltip line", (len(data["help"]), lines) == (120, 30),
                     (len(data["help"]), lines))
        ids = list(fixture["by_id"])
        checks.check("180 entry ids, all different", len(ids) == len(set(ids)) == 180, len(ids))
        checks.check("no word of the data is a control character or a lone surrogate",
                     not re.search(r"[\x00-\x08\x0b\x0c\x0e-\x1f\ud800-\udfff]", json.dumps(data, ensure_ascii=False)))
        if checks.failed:
            checks.end("")
        write(DATA, json.dumps(data, ensure_ascii=False, indent=1) + "\n", app)
        write(FIXTURE, json.dumps(fixture, ensure_ascii=False, separators=(",", ":")) + "\n", app)
        if out_pictures:
            pictures(hw, out_pictures, theme, qapp)
    checks.end("All the export's checks passed.")


if __name__ == "__main__":
    main()
