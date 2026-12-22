"""Exports Help's words and the Guide's from python-final once (plan 1.5 and T10: from then on the JSON is their
source), and records how 1.7.17's Help window shows them, for the new Help's checks:

- web\\src\\lib\\help\\help-data.json: HELP (each key's tooltip line and its See-also ids), the start page's
  intro and 5 steps, the 5 groups of terms, the 16 questions, the 13 groups of All settings with All settings' own
  line, the EQ apps of "Load the EQ in your EQ app" by key (their names and platforms; their steps are the entry's
  words), and the Guide's 42 steps' words (each step's chapter, title, words, its own buttons and every word its
  demo shows: what it says, its notes, the words it types or writes, its curves' names, its menus' rows, a drag's
  words, its key caps; the code between words named where a step's words change with the page), as TS-D18 asks. A
  check finds every other string of the Guide's files in the export, but those that NOT_SHOWN names;
- web\\tests\\help\\fixtures\\python-help.json: what 1.7.17's help_window.py makes of them: its contents (groups and
  entry ids), each entry's Related links, help_key and entry_for of every key and the variants a settings box asks
  with, tag()'s tooltip and screen-reader name for every key, every page as plain text (QTextBrowser's), what the
  contents and the page show for a list of searches, and after each of KEY_STEPS (the contents' keys while the
  current row is out of sight, the contents given the focus with no current row);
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
# (steps on the contents of a fresh Help, each step's result recorded: the keys while the current row is out of sight,
# its group closed by its chevron or hidden by a search (Qt's tree keeps it the current one), and the contents given
# the focus with no current row, by Tab and by a click below their rows. A step: ["entry", id] (show_entry: F1 or a
# link), ["search", words], ["chevron", id] (a group opened or closed by its chevron), ["click", id] (a row),
# ["tab"] (Tab from the search box), ["click_empty"], ["key", name] (the key's name as the page has it))
KEY_STEPS = [
    ["its group closed, Left", [["entry", "set-best-fit-filter-counts"], ["chevron", "settings"], ["key", "ArrowLeft"],
                                ["key", "ArrowLeft"], ["key", "ArrowDown"]]],
    ["Tab in, Down", [["tab"], ["key", "ArrowDown"], ["key", "ArrowDown"]]],
    ["a search hid it, Left", [["entry", "q-error"], ["search", "zzzz"], ["key", "ArrowLeft"]]],
    ["its group closed, Down", [["entry", "q-error"], ["chevron", "questions"], ["key", "ArrowDown"]]],
    ["its group closed, Up", [["entry", "q-error"], ["chevron", "questions"], ["key", "ArrowUp"]]],
    ["its group closed, Right", [["entry", "q-error"], ["chevron", "questions"], ["key", "ArrowRight"],
                                 ["key", "ArrowDown"]]],
    ["its group closed, Home", [["entry", "set-pk-f-sure"], ["chevron", "settings"], ["key", "Home"]]],
    ["its group closed, End", [["entry", "q-error"], ["chevron", "questions"], ["key", "End"]]],
    ["its group closed, Enter", [["entry", "q-error"], ["chevron", "questions"], ["key", "Enter"], ["key", "ArrowLeft"]]],
    ["a search hid it, Down Up Home End Right", [["entry", "rig-tags"], ["search", "zzzz qqqq"], ["key", "ArrowDown"],
                                                 ["key", "ArrowUp"], ["key", "Home"], ["key", "End"],
                                                 ["key", "ArrowRight"]]],
    ["a search hid the start, Left", [["entry", "start"], ["search", "zzzz"], ["key", "ArrowLeft"],
                                      ["key", "ArrowDown"]]],
    ["a result's group closed in a search, Left Down", [["search", "rig"], ["click", "target"],
                                                       ["chevron", "g-curves-and-sound"], ["key", "ArrowLeft"],
                                                       ["key", "ArrowDown"]]],
    ["a result's group closed in a search, Right", [["search", "rig"], ["chevron", "questions"], ["key", "ArrowRight"],
                                                   ["key", "ArrowRight"], ["key", "ArrowDown"]]],
    ["Tab in with a current row", [["entry", "q-error"], ["tab"], ["key", "ArrowDown"]]],
    ["Tab in, no row in sight", [["search", "zzzz"], ["tab"], ["key", "ArrowDown"], ["search", ""],
                                 ["key", "ArrowDown"]]],
    ["a click below the rows, Down", [["click_empty"], ["key", "ArrowDown"], ["key", "ArrowDown"]]],
    ["a click below the rows, Right", [["click_empty"], ["key", "ArrowRight"]]],
    ["a click below the rows, End", [["click_empty"], ["key", "End"]]],
]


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
def _pieces(node, src, local=None, each=None):
    """The words an expression makes, in order: its strings, joined where they follow each other; {"code": "..."}
    for a part the page fills in; {"if": "...", "then": [...], "else": [...]} for a choice between words. A part that
    is a name given words in the step function (`local`: name to expression), or a call of such a name, also has
    those words ("is"); a part that is a loop's name (`each`: name to the words it takes in turn, _loop_words), or a
    call of it, has those words in their order ("each")."""
    local = local or {}
    each = each or {}
    if isinstance(node, ast.Constant) and isinstance(node.value, str):
        out = [node.value]
    elif isinstance(node, ast.BinOp) and isinstance(node.op, ast.Add):
        out = _pieces(node.left, src, local, each) + _pieces(node.right, src, local, each)
    elif isinstance(node, ast.JoinedStr):
        out = []
        for v in node.values:
            if isinstance(v, ast.Constant):
                out.append(v.value)
                continue
            piece = {"code": ast.get_source_segment(src, v.value)}
            if v.format_spec is not None:  # (how the number is written: ":+.1f" gives "+3.0")
                piece["format"] = "".join(x.value if isinstance(x, ast.Constant) else
                                          "{" + ast.get_source_segment(src, x.value) + "}" for x in v.format_spec.values)
            out.append(piece)
    elif isinstance(node, ast.Lambda):
        out = _pieces(node.body, src, local, each)
    elif isinstance(node, ast.IfExp):
        out = [{"if": ast.get_source_segment(src, node.test), "then": _pieces(node.body, src, local, each),
                "else": _pieces(node.orelse, src, local, each)}]
    else:
        called = node.func.id if isinstance(node, ast.Call) and isinstance(node.func, ast.Name) else None
        named = node.id if isinstance(node, ast.Name) else called
        piece = {"code": ast.get_source_segment(src, node)}
        if (named if called is None or not node.args else None) in local:
            piece["is"] = _pieces(local[named], src)
        if named in each:
            piece["each"] = each[named]
        out = [piece]
    joined = []
    for p in out:
        if isinstance(p, str) and joined and isinstance(joined[-1], str):
            joined[-1] += p
        else:
            joined.append(p)
    return joined


def _words(node, src, local=None, each=None):
    """A step's words: a string when they never change, else their pieces."""
    p = _pieces(node, src, local, each)
    return p[0] if len(p) == 1 and isinstance(p[0], str) else {"pieces": p}


def _loop_words(scope, src, module):
    """{name: [words]} of the loops in `scope` over a list written in the code or named at the module's top (as
    guide_demos' ADJ): each of the loop's names, with the words it takes in turn (way_demo's `for key, say in …`)."""
    tops = {n.targets[0].id: n.value for n in module.body
            if isinstance(n, ast.Assign) and len(n.targets) == 1 and isinstance(n.targets[0], ast.Name)}
    out = {}
    for n in ast.walk(scope) if scope is not None else []:
        if not isinstance(n, ast.For):
            continue
        items = tops.get(n.iter.id) if isinstance(n.iter, ast.Name) else n.iter
        if not isinstance(items, (ast.List, ast.Tuple)):
            continue
        names = n.target.elts if isinstance(n.target, ast.Tuple) else [n.target]
        for i, t in enumerate(names):
            if isinstance(t, ast.Name):
                got = [_words(e.elts[i] if isinstance(e, ast.Tuple) else e, src) for e in items.elts
                       if not isinstance(n.target, ast.Tuple) or isinstance(e, ast.Tuple) and len(e.elts) > i]
                if _has_words(got):
                    out[t.id] = got
    return out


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


def _has_words(w):
    """Whether words hold a letter of their own (not only a part the page fills in)."""
    if isinstance(w, str):
        return bool(re.search(r"[^\W\d_]", w))
    if isinstance(w, list):
        return any(_has_words(x) for x in w)
    if isinstance(w, dict):
        return any(_has_words(x) for k, x in w.items() if k in ("pieces", "then", "else", "is", "each"))
    return False


def _listy(n):
    """Whether an expression makes a list (a menu's rows), not words."""
    if isinstance(n, (ast.List, ast.Tuple, ast.ListComp)):
        return True
    if isinstance(n, ast.BoolOp):
        return any(_listy(v) for v in n.values)
    if isinstance(n, ast.IfExp):
        return _listy(n.body) or _listy(n.orelse)
    if isinstance(n, ast.BinOp):
        return _listy(n.left) or _listy(n.right)
    return False


def _rows(node, src, scope, seen=()):
    """The words of a mock menu's or list's rows, in the code's order: a name is followed to what the function gives
    it (`rows = …`, `names.append(…)`); a row only there in some cases is given as well."""
    if node is None or isinstance(node, ast.Constant) and node.value is None:
        return []
    if isinstance(node, (ast.List, ast.Tuple)):
        return [w for e in node.elts for w in _rows(e, src, scope, seen)]
    if isinstance(node, ast.BoolOp):
        return [w for v in node.values for w in _rows(v, src, scope, seen)]
    if isinstance(node, ast.IfExp) and _listy(node):
        return _rows(node.body, src, scope, seen) + _rows(node.orelse, src, scope, seen)
    if isinstance(node, ast.BinOp) and _listy(node):
        return _rows(node.left, src, scope, seen) + _rows(node.right, src, scope, seen)
    if isinstance(node, ast.Name):
        if scope is None or node.id in seen:
            return []
        out = []
        for n in ast.walk(scope):
            if isinstance(n, ast.Assign) and any(isinstance(t, ast.Name) and t.id == node.id for t in n.targets):
                out += _rows(n.value, src, scope, seen + (node.id,))
            elif isinstance(n, ast.Call) and isinstance(n.func, ast.Attribute) and n.func.attr == "append" \
                    and isinstance(n.func.value, ast.Name) and n.func.value.id == node.id and n.args:
                out += _rows(n.args[0], src, scope, seen + (node.id,))
        return out
    w = _words(node, src)
    return [w] if _has_words(w) else []


def _returns(node, src, scope):
    """The words a function gives back: a lambda's, or those of the function of that name in `scope`."""
    if isinstance(node, ast.Lambda):
        return [_words(node.body, src)]
    if isinstance(node, ast.Name) and scope is not None:
        fn = next((n for n in ast.walk(scope) if isinstance(n, ast.FunctionDef) and n.name == node.id), None)
        if fn is not None:
            return [_words(r.value, src) for r in ast.walk(fn) if isinstance(r, ast.Return) and r.value is not None]
    return [_words(node, src)]


# (what a demo shows, by kind: the words it says in the card; its notes under a control; the words it types over a
# field; a drag's words while it goes; the words it writes on a control or gives a picture as its name; the names of
# the curves it draws; the rows of its mock menus and lists; its key caps)
KINDS = ("says", "notes", "typed", "labels", "lines", "curves", "menus", "keys")


def _shows(node, src, scope=None, module=None):
    """Every word a demo shows inside `node`, by kind (KINDS), each kind in the code's order: says: {"say": ...} in a
    demo action, say=... and api.say(...); notes: api.note(words) and a "note" action's text; typed: api.type(field,
    words), type_search(api, list, words), api.mock(..., search=words, typed=True) (typed in a list's search box) and
    a "type" action's text; labels: a "drag" action's label (what its function gives back); lines: setText(words),
    api.stage_text(control, words) and load_image(picture, name); curves: api.curve(..., name=words); menus:
    mock_menu(api, control, rows) and api.mock(control, rows, search=words) (its search box's words shown, not
    typed), each menu's rows as one list; keys: api.key(name) and a "key" action. The kinds other than says
    keep only words with letters of their own (a number typed, a value put back, are none). A name that the function
    `scope` gives words has those words, as in a step's text (_locals_with_words: find_target_demo's q, typed); with
    the `module`, a loop's name in `scope` has the words it takes in turn (_loop_words)."""
    found = {k: [] for k in KINDS}
    local = _locals_with_words(scope) if isinstance(scope, ast.FunctionDef) else {}
    each = _loop_words(scope, src, module) if module is not None else {}

    def words(x):
        return _words(x, src, local, each)

    def add(kind, at, words):
        if kind == "says" or _has_words(words):
            found[kind].append((at.lineno, at.col_offset, words))
    for n in ast.walk(node):
        if isinstance(n, ast.Dict):
            keys = {k.value: v for k, v in zip(n.keys, n.values) if isinstance(k, ast.Constant)}
            if "say" in keys:
                add("says", n, words(keys["say"]))
            if "text" in keys and "note" in keys:
                add("notes", keys["text"], words(keys["text"]))
            if "text" in keys and "type" in keys:
                add("typed", keys["text"], words(keys["text"]))
            if "label" in keys and "drag" in keys:
                for w in _returns(keys["label"], src, scope):
                    add("labels", keys["label"], w)
            if "key" in keys:
                add("keys", keys["key"], words(keys["key"]))
        elif isinstance(n, ast.Call):
            for kw in n.keywords:
                if kw.arg == "say":
                    add("says", kw.value, words(kw.value))
            f = n.func
            method = f.attr if isinstance(f, ast.Attribute) else None
            name = method or (f.id if isinstance(f, ast.Name) else None)
            args = n.args
            if method == "say" and args:
                add("says", n, words(args[0]))
            elif method == "note" and args:
                add("notes", n, words(args[0]))
            elif method == "type" and len(args) > 1:
                add("typed", n, words(args[1]))
            elif name == "type_search" and len(args) > 2:
                add("typed", n, words(args[2]))
            elif name == "setText" and args:
                add("lines", n, words(args[0]))
            elif name in ("stage_text", "load_image") and len(args) > 1:
                add("lines", n, words(args[1]))
            elif method == "curve":
                for kw in n.keywords:
                    if kw.arg == "name":
                        add("curves", n, words(kw.value))
            elif name == "mock_menu" and len(args) > 2:
                add("menus", n, _rows(args[2], src, scope))
            elif method == "mock" and len(args) > 1:
                search = [words(kw.value) for kw in n.keywords if kw.arg == "search"]
                typed = any(kw.arg == "typed" and isinstance(kw.value, ast.Constant) and kw.value.value is True
                            for kw in n.keywords)
                add("menus", n, _rows(args[1], src, scope) + ([] if typed else [w for w in search if _has_words(w)]))
                for w in search if typed else []:
                    add("typed", n, w)
            elif method == "key" and args:
                add("keys", n, words(args[0]))
    return {k: [w for _l, _c, w in sorted(v, key=lambda x: (x[0], x[1]))] for k, v in found.items() if v}


def _used(node, inner):
    """The step function's own functions that `node` uses, and those that they use in turn, by name."""
    todo = [n.id for n in ast.walk(node) if isinstance(n, ast.Name) and n.id in inner]
    seen = []
    while todo:
        name = todo.pop(0)
        if name not in seen:
            seen.append(name)
            todo += [n.id for n in ast.walk(inner[name]) if isinstance(n, ast.Name) and n.id in inner]
    return sorted(seen)


def guide_steps(path, function):
    """The steps of the Guide made by `function` in the file at `path`: [{chapter, title, text, alt_text?, says, the
    other kinds its demo shows (KINDS), buttons?, demo_words}] in the steps' order. A step names its own functions
    (find_target_demo, its before and after…), which may use more of them: the words each shows are given as
    demo_words, by name."""
    with open(path, encoding="utf-8") as fh:
        src = fh.read()
    tree = ast.parse(src)
    fn = next(n for n in ast.walk(tree) if isinstance(n, ast.FunctionDef) and n.name == function)
    inner = {n.name: n for n in fn.body if isinstance(n, ast.FunctionDef)}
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
        shows = _shows(d, src, fn)
        step["says"] = shows.pop("says", [])
        step.update(shows)
        buttons = next((v for k, v in zip(d.keys, d.values) if k.value == "buttons"), None)
        if buttons is not None:  # (the card's own buttons: (words, what it does))
            step["buttons"] = [_words(t.elts[0], src) for t in ast.walk(buttons) if isinstance(t, ast.Tuple) and t.elts]
        demo = {name: _shows(inner[name], src, inner[name], tree) for name in _used(d, inner)}
        step["demo_words"] = {k: v for k, v in demo.items() if v}
        out.append(step)
    return out


def module_shows(paths, skip):
    """{function: {kind: [words]}} of the module-level functions of the files that show words (guide_demos.py's
    helpers, the Guide's start and end), but the step functions (`skip`)."""
    out = {}
    for path in paths:
        with open(path, encoding="utf-8") as fh:
            src = fh.read()
        tree = ast.parse(src)
        for n in tree.body:
            if isinstance(n, ast.FunctionDef) and n.name not in skip:
                shown = _shows(n, src, n, tree)
                if shown:
                    out[n.name] = shown
    return out


def _table(node, src):
    """A table of words as it is written: its lists, its keys, its words (a lambda's words are those it gives)."""
    if isinstance(node, (ast.List, ast.Tuple)):
        return [_table(e, src) for e in node.elts]
    if isinstance(node, ast.Dict):
        return {ast.get_source_segment(src, k).strip("\"'"): _table(v, src) for k, v in zip(node.keys, node.values)}
    if isinstance(node, ast.Lambda):
        return _words(node.body, src)
    return _words(node, src)


def named_words(path, skip):
    """{name: words} of a file's tables of words (a module-level name, as guide_demos' ADJ) and of its functions that
    give words back (guide_eq's model, a drag's label, guide_demos' _hz), for the parts of the words above that only
    name them ({"code": "model()"}). `skip`: tables exported on their own."""
    with open(path, encoding="utf-8") as fh:
        src = fh.read()
    tree = ast.parse(src)
    out = {}
    for n in tree.body:
        if isinstance(n, ast.Assign) and len(n.targets) == 1 and isinstance(n.targets[0], ast.Name) \
                and n.targets[0].id not in skip and _has_words(_table(n.value, src)):
            out[n.targets[0].id] = _table(n.value, src)
    def own_returns(fn):
        """The returns of the function itself, not of the functions inside it."""
        todo, out = list(fn.body), []
        while todo:
            n = todo.pop(0)
            if isinstance(n, ast.Return) and n.value is not None:
                out.append(n.value)
            elif not isinstance(n, (ast.FunctionDef, ast.Lambda)):
                todo += list(ast.iter_child_nodes(n))
        return out
    for fn in ast.walk(tree):
        if isinstance(fn, ast.FunctionDef):
            gives = [_words(r, src) for r in own_returns(fn)
                     if not isinstance(r, (ast.List, ast.Tuple, ast.Dict)) and _has_words(_words(r, src))]
            if gives:
                if fn.name in out:
                    raise SystemExit(f"{path}: two functions named {fn.name} give words: name them apart here")
                out[fn.name] = gives
    return out


# (the strings of the Guide's three files that are not words it shows, each with why: the check below finds every
# other string with a letter in help-data.json's guide)
NOT_SHOWN = {
    r"\s*\([^)]*\)": "a pattern: model() takes the brackets out of the measurement's name",
    "/api/curves": "the service's address",
    "/api/preview": "the service's address",
    "PK": "a filter's type",
    "LSQ": "a filter's type",
    "HSQ": "a filter's type",
    "top bar": "a step's key: the step is about the app window's top bar",
    "Use": "Find's Use button, found by its words",
    "Target": "the graph's Target curve, found by its name",
    "Filter 1 gain (dB)": "a control of the filters editor, found by its name",
    "Filter ": "a control of the filters editor, found by its name",
    " gain slider": "a control of the filters editor, found by its name",
    "Remove filter 1": "a control of the filters editor, found by its name",
    "Sources…": "a button, found by its words",
    "Find…": "a button, found by its words",
    "Other measurements of this model…": "a button, found by its words",
    "Save filters": "a button, found by its words",
    "The selected EQ": "a button, found by its words",
    "From an EQ file…": "a button, found by its words",
    "Paste filters…": "a button, found by its words",
    "from scratch": "where a manual EQ began, given to the page's start_manual (Your result shows it in its own words)",
    **dict.fromkeys(("chapter", "title", "say", "alt", "alt_text", "alt_demo", "ready", "avoid", "hold", "feature"),
                    "a key of a step or of a demo's action (its words are exported under it)"),
    **dict.fromkeys(("live_graph", "_handles", "hand_rows_held", "hand_before", "open_help", "nav", "target_rig",
                     "rig_note", "sample_open", "listen", "has_search_box", "_target_item", "_drawn", "_box", "way",
                     "role"),
                    "a name in the app's code, asked for by getattr, hasattr, setattr or property()"),
    **dict.fromkeys(("enabled", "rig_convert", "active_target", "targets", "bg", "applied", "with_eq", "rigs",
                     "scoring", "ear_db", "preamp", "sample_rate", "band_hz", "n_filters", "rms", "layout", "q_max",
                     "gain_max", "ear_at", "target_name", "pick_case", "best_fit", "vals", "target_adjust", "src",
                     "current", "link", "series", "bass_freq", "treble_freq", "_freq", "_q"),
                    "a key of the app's data, settings, colours or rows, or a part of one"),
    **dict.fromkeys(("f", "meas", "freq", "q", "site", "id", "mode", "pick", "n", "r", "v", "ta", "w"),
                    "a key of the app's data (curves, filters, settings, a run, a row of a list, the tracer's values) or "
                    "of a demo's own"),
    **dict.fromkeys(("x", "y", "ms", "view"), "a key of a demo's action: where it points, how long it takes, the graph's "
                    "view"),
    **dict.fromkeys(("auto", "hand"), "Automatic or Manual, by its key (the steps have their words)"),
    "num": "a settings box's kind",
    **dict.fromkeys(("site.sample_rate", "performance.cores", "scoring.band_hz.0", "scoring.band_hz.1",
                     "best_fit.gain_min", "best_fit.bands.gain_min", "export.apo", "target_adjust."),
                    "a setting's path, to find its box in a form"),
    **dict.fromkeys(("poweramp", "wavelet", "apo", "peace", "other_graphic_10", "other_graphic_15"),
                    "an EQ app's key in the Your EQ app list (the list shows its name)"),
    **dict.fromkeys(("advanced", "update_profile"), "the features' mode or a feature, by its key"),
    **dict.fromkeys(("fits", "yours", "intlist", "numlist", "rel", "inside", "chip", "valid", "guide", "pc"),
                    "a value the code sets or compares (a filter's choice, a tag's state, a box's kind, a view, a "
                    "note's place, a label's role, numpy's mode, a made-up result's id, where a row is from)"),
    **dict.fromkeys(("erase", "pan"), "a tool's key in the tracer: guide.tool_demo has it as its key"),
    **dict.fromkeys(("d1", "d2", "f1", "f2"), "a value box's key in the tracer's window"),
}


def word_texts(v):
    """The words of the export (not the code between them, nor a choice's test)."""
    if isinstance(v, str):
        return [v]
    if isinstance(v, list):
        return [w for x in v for w in word_texts(x)]
    if isinstance(v, dict):
        return [w for k, x in v.items() if k not in ("code", "if") for w in word_texts(x)]
    return []


def has_words(text, words):
    """Whether `text` has these words as whole ones: "pan" isn't in "pane"."""
    before = r"(?<!\w)" if re.match(r"\w", words) else ""
    after = r"(?!\w)" if re.search(r"\w\Z", words) else ""
    return re.search(before + re.escape(words) + after, text) is not None


def missing_words(paths, guide):
    """The strings with a letter in the Guide's files, single lower-case words too, that the export has nowhere as
    whole words and NOT_SHOWN doesn't name: [file:line: string]. Docstrings are none. Then a NOT_SHOWN string that the
    files no longer have: [NOT_SHOWN: string]."""
    texts = "\n".join(word_texts(guide))
    out, found = [], set()
    for path in paths:
        with open(path, encoding="utf-8") as fh:
            src = fh.read()
        tree = ast.parse(src)
        docs = {id(n.body[0].value) for n in ast.walk(tree) if isinstance(n, (ast.FunctionDef, ast.Module))
                and n.body and isinstance(n.body[0], ast.Expr) and isinstance(n.body[0].value, ast.Constant)}
        for n in ast.walk(tree):
            if isinstance(n, ast.Constant) and isinstance(n.value, str) and id(n) not in docs \
                    and re.search(r"[A-Za-z]", n.value):
                found.add(n.value)
                if n.value not in NOT_SHOWN and not has_words(texts, n.value.strip()):
                    out.append(f"{os.path.basename(path)}:{n.lineno}: {n.value!r}")
    return out + [f"NOT_SHOWN: {w!r}" for w in NOT_SHOWN if w not in found]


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


def record_keys(hw, qapp, checks):
    """KEY_STEPS on 1.7.17's contents, each list of steps on a fresh Help window shown (off screen) and active, its
    search box with the focus: after each step, the contents (contents_state), the page and the search box's words."""
    from PySide6.QtCore import QPoint, Qt
    from PySide6.QtTest import QTest
    from PySide6.QtWidgets import QApplication
    keys = {"ArrowUp": Qt.Key_Up, "ArrowDown": Qt.Key_Down, "ArrowLeft": Qt.Key_Left, "ArrowRight": Qt.Key_Right,
            "Home": Qt.Key_Home, "End": Qt.Key_End, "Enter": Qt.Key_Return}
    out, focused = [], []
    for name, steps in KEY_STEPS:
        w = hw.HelpWindow()
        w.resize(1000, 760)
        w.show()
        w.activateWindow()
        active = QTest.qWaitForWindowActive(w, 2000)
        w.q.setFocus()
        qapp.processEvents()
        focused.append(active and QApplication.focusWidget() is w.q)
        after = []
        for step in steps:
            kind = step[0]
            if kind == "entry":
                w.show_entry(step[1])
            elif kind == "search":
                w.q.setText(step[1])
            elif kind == "chevron":
                w.items[step[1]].setExpanded(not w.items[step[1]].isExpanded())
            elif kind == "click":
                QTest.mouseClick(w.toc.viewport(), Qt.LeftButton, Qt.NoModifier,
                                 w.toc.visualItemRect(w.items[step[1]]).center())
            elif kind == "click_empty":
                QTest.mouseClick(w.toc.viewport(), Qt.LeftButton, Qt.NoModifier,
                                 QPoint(20, w.toc.viewport().height() - 4))
                focused.append(QApplication.focusWidget() is w.toc)
            elif kind == "tab":
                QTest.keyClick(QApplication.focusWidget(), Qt.Key_Tab)
                focused.append(QApplication.focusWidget() is w.toc)
            else:
                QTest.keyClick(w.toc, keys[step[1]])
            qapp.processEvents()
            after.append(dict(contents_state(w), page=w.page_now, search=w.q.text()))
        out.append({"name": name, "steps": steps, "after": after})
        w.close()
        w.deleteLater()
    checks.check("1.7.17's Help shown off screen and active, its search box with the focus; Tab and a click below the "
                 "rows gave the contents the focus", all(focused), focused)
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
    files = {k: os.path.join(ui, f"guide_{k}.py") for k in ("eq", "trace", "demos")}
    return {
        "about": "Help's words and the Guide's, exported once from python-final (d8313c9) by "
                 "rust/tools/export_help.py; from then on this file is their source (plan 1.5, T10). help: each "
                 "Help key's tooltip line (empty: no tooltip, the key kept for the entry it opens, the "
                 "screen-reader name and the Related links) and its Related ids. guide: each step's words; a part that the page fills in is "
                 "{code} (with its number's format, Python's, if any), a choice of words {if, then, else}. A step's "
                 "demo shows words of these kinds, each in the code's order: says (in the card), notes (under a "
                 "control), typed (over a field), labels (a drag's words while it goes), lines (written on a control, "
                 "or a picture's name), curves (a demo curve's name), menus (a mock menu's or list's rows, one list "
                 "each), keys (key caps); buttons: the card's own buttons. demo_words: the same for each function a "
                 "step uses, by name; guide.demo_words for guide_demos.py's helpers and the Guide's start. "
                 "guide.named: the tables of words and the functions that give words back, by file, for a {code} "
                 "that only names them.",
        "help": help_,
        "intro": WIKI["intro"],
        "steps": list(WIKI["steps"]),
        "terms": [{"title": g["title"], "terms": [dict(t) for t in g["terms"]]} for g in WIKI["groups"]],
        "questions": [dict(q) for q in WIKI["questions"]],
        "settings": settings,
        "settings_intro": None,  # (set from the page below)
        "load_eq": [{"platform": p, "apps": [[k, n] for k, n, _s in apps]} for p, apps in help_text_apps.LOAD_EQ],
        "guide": {
            "eq": guide_steps(files["eq"], "eq_steps"),
            "tracer": guide_steps(files["trace"], "trace_steps"),
            "demo_words": module_shows(files.values(), ("eq_steps", "trace_steps")),
            "named": {k: named_words(p, ("STEP_FEATURES", "TOOL_DEMO")) for k, p in files.items()},
            "step_features": {k: list(v) for k, v in guide_eq.STEP_FEATURES.items()},
            "tool_demo": dict(guide_trace.TOOL_DEMO),
        },
    }, list(files.values())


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
        data, guide_files = data_of(app)
        fixture = record_window(hw, checks)
        fixture["keys"] = record_keys(hw, qapp, checks)
        intro = fixture["pages"]["settings"][1]
        checks.check("All settings' own line is its page's second line", intro.startswith("Each setting in full."),
                     intro)
        data["settings_intro"] = intro
        n_steps = (len(data["guide"]["eq"]), len(data["guide"]["tracer"]))
        checks.check("the Guide's 42 steps (Make an EQ's 28, the tracer's 14), each with its chapter, title and words",
                     n_steps == (28, 14) and all(s.get("chapter") and s.get("title") and s.get("text")
                                                 for s in data["guide"]["eq"] + data["guide"]["tracer"]), n_steps)
        checks.check("the words check finds whole words only: not \"pan\" in \"pane\", nor \"x\" in \"box\"",
                     not has_words("a pane, a box", "pan") and not has_words("a pane, a box", "x")
                     and has_words("a pane, a box", "box") and has_words("a pane, a box", ", a"))
        missing = missing_words(guide_files, data["guide"])
        checks.check("every word of the Guide's three files is in the export, but the strings that only find a control "
                     "or are code (NOT_SHOWN)", not missing, missing)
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
