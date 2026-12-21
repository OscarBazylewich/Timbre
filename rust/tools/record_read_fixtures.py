"""The fixtures of rust\\tracer's automatic read, part 3 (the target line, read_once and auto_read), recorded from
python-final's own trace_auto in a copy of it (fixtures_common.py), in a process with no window (Qt's offscreen
platform, Windows' fonts named for it, read only).

    PY = "<main folder>\\.venv\\Scripts\\python.exe" -X utf8
    PY rust\\tools\\record_read_fixtures.py        about 6 minutes (record_auto_fixtures.py's and
                                                  record_band_fixtures.py's pictures first)

Where: tests\\fixtures\\read\\read.json and its few look-alikes (committed: the owner's decision O2, "Only the core
ones"; the others it reads are the committed ones of fixtures\\auto and fixtures\\band); tests\\fixtures\\local\\
read-local.json and its look-alikes (read-*.png), kept on this PC only (git-ignored: their checks skip, saying so,
where the folder is missing, as on GitHub).

The look-alikes are those of the Python tests of the whole read (tests\\tracer\\test_trace_target_only.py,
test_trace_target_rules.py, test_trace_target_save.py, test_trace_website.py, test_trace_real_page.py,
test_trace_band_rules.py and test_trace_steep_end.py), drawn with python-final's tests\\helpers\\website_graph.py
and the tests' own tables and curves (the test modules are imported from python-final), each named with the test it
comes from. What it records, for each: the picture the read gets (PNG, lossless; a JPEG form after its decoding),
its true words (they stand in for the text reader, as helpers.website_graph.truth_reader does in the Python tests,
with drawn_labels off as tests\\tracer\\conftest.py has it), the true curves at each point's frequency (1/48 octave
from 20 Hz to 20 kHz; and, for the tests that take a point's error as the nearest of the true curve within one pixel,
the 9 values from a pixel to its left to a pixel to its right, with 6 significant digits), and auto_read's reads with their steps: each
find_target's answer (the line's points, its hidden columns, its colour, all of the line), each read's checks and
words, its curves, points, axis values and settings, and which read is the result. Numbers keep every digit; an
array of numbers is one text, its numbers parted by commas and an empty place for NaN, in read-local.json for each
look-alike's first read; elsewhere each such array is kept in short (its count of numbers, their sum in order and
the runs of places that have one), so the committed fixtures stay small. The true curves keep 8 significant digits.
"""
import math
import os
import sys
import zlib

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
FIXTURES = os.path.join(ROOT, "rust", "tracer", "tests", "fixtures")
OWN = os.path.join(FIXTURES, "read")
LOCAL = os.path.join(FIXTURES, "local")

sys.path.insert(0, HERE)

NO_WORDS = lambda rgb: []  # (an ocr_words that reads nothing: the stand-in gives the words)
N0, N1 = -270, 207  # (the points' places: 1000 * 2 ** (n / 48) Hz from 20 Hz to 20 kHz)
GRID = [1000 * 2 ** (n / 48) for n in range(N0, N1 + 1)]


# ---------------------------------------------------------------- the forms of the numbers

def text_of(a):
    """An array of numbers as one text: its numbers parted by commas (every digit), an empty place for NaN."""
    return ",".join(repr(float(v)) if math.isfinite(v) else "" for v in np.asarray(a, float))


def short_of(a):
    """The same with 8 significant digits (the true curves)."""
    return ",".join(f"{float(v):.8g}" if math.isfinite(v) else "" for v in np.asarray(a, float))


def runs_text(a):
    m = np.concatenate(([0], np.isfinite(np.asarray(a, float)).astype(np.int8), [0]))
    e = np.flatnonzero(np.diff(m))
    return ",".join(f"{a_}-{b_}" for a_, b_ in zip(e[::2], e[1::2]))


def digest(a):
    """An array in short: the count of its numbers, their sum (in order), and the runs of places with a number."""
    v = [float(x) for x in np.asarray(a, float) if math.isfinite(x)]
    s = 0.0
    for x in v:
        s += x
    return {"n": len(v), "sum": s, "runs": runs_text(a)}


def cols_text(cols):
    """Whole numbers in order as runs "a-b" (b not included), parted by commas."""
    cols = sorted(int(c) for c in cols)
    out, start = [], None
    for i, c in enumerate(cols):
        if start is None:
            start = c
        if i + 1 == len(cols) or cols[i + 1] != c + 1:
            out.append(f"{start}-{c + 1}")
            start = None
    return ",".join(out)


def array(a, whole):
    return text_of(a) if whole else digest(a)


def word(w):
    return {k: w[k] if k == "text" else float(w[k]) for k in ("text", "x0", "y0", "x1", "y1")}


def mark(a):
    b = np.ascontiguousarray(a, np.uint8).tobytes()
    h, w = a.shape[:2]
    return {"width": int(w), "height": int(h), "crc32": zlib.crc32(b), "adler32": zlib.adler32(b)}


# ---------------------------------------------------------------- the look-alikes

class Case:
    """A look-alike: its name, whether it is committed, the Python test it comes from, how it is drawn (website_graph
    or, with look, target_graph, of plot width w and the options kw), then made dark, cut or drawn on (draw(img,
    truth)) and through a JPEG of that quality; the entry's kind (want), the name the read gets, the stand-in for the
    text reader ("truth", "none": no reader, "unavailable": a reader that is not there, "on-lines": the reader of
    test_db_labels_written_on_their_grid_lines), another true curve to record (other), whether the tests take a
    point's error within one pixel (near) and need each channel's true curve (chans). `file`: a picture already recorded (a committed one of fixtures\\auto or
    fixtures\\band, or another case's), checked by its mark; `path`: the JPEG's way (as_rgb from the drawing, or the
    array through a QImage: "array")."""

    def __init__(self, name, test, w=1000, jpeg=None, core=False, look=False, want=None, dark=False, crop=None,
                 draw=None, other=None, near=False, label="Sample IEM", strips="truth", file=None, path=None,
                 chans=False, **kw):
        self.__dict__.update(name=name, test=test, w=w, jpeg=jpeg, core=core, look=look, want=want, dark=dark,
                             crop=crop, draw=draw, other=other, near=near, label=label, strips=strips, file=file,
                             path=path, chans=chans, kw=kw)


def cases(wg, mods):
    """Every case, from the Python tests' own tables and curves."""
    to, tr, tw, rp, br, se = (mods[k] for k in ("only", "rules", "website", "real", "band", "steep"))
    out = []
    add = lambda *a, **k: out.append(Case(*a, **k))
    T = "test_trace_target_only.py: "
    # (the committed look-alikes of fixtures\auto and fixtures\band, read whole)
    auto = dict(file="auto")
    w1000 = dict(file="auto:w1000")
    add("w1000", "test_trace_website.py: test_all_checks_pass", core=True, chans=True, **auto)
    add("w1000-page", "test_trace_website.py: test_grid_in_a_full_page", page=True, core=True, **auto)
    add("w600-page", "test_trace_website.py: test_grid_in_a_full_page", w=600, page=True, core=True, **auto)
    add("w1000-no-ends", "test_trace_real_page.py: test_grid_with_no_line_at_20_hz_and_20_khz", lines=wg.TICKS[1:-1],
        core=True, near=True, **auto)
    add("w700-small-graph", "test_trace_real_page.py: test_grid_of_few_lines", w=700, lines=rp.SMALL_GRAPH, core=True,
        near=True, **auto)
    add("w700-gray-page", "test_trace_real_page.py: test_graph_of_another_colour_than_the_page", w=700, **rp.PAGE,
        core=True, near=True, **auto)
    add("w700-pale-page", "test_trace_real_page.py: test_grid_lines_in_the_color_of_the_page", w=700, **rp.PALE_PAGE,
        core=True, near=True, **auto)
    add("w1000-pale-page", "test_trace_real_page.py: test_grid_lines_in_the_color_of_the_page", **rp.PALE_PAGE,
        core=True, near=True, **auto)
    add("w1300-light-labels", "test_trace_real_page.py: test_light_labels_just_under_light_lines", w=1300,
        background="#ffffff", grid=("#ececec", "#f4f4f4"), hz_labels=("#c4c4c4", 335), core=True, near=True, **auto)
    add("w1000-labels-on-lines", "test_trace_real_page.py: test_db_labels_written_on_their_grid_lines",
        db_label_dy=3.3, core=True, strips="on-lines", **auto)
    add("w1000-target", T + "test_entry_of_a_target (no target line)", want="target", core=True, **w1000)
    add("w1000-measurement", T + "test_entry_of_a_measurement", want="measurement", core=True, **w1000)
    add("w1000-no-reader", "test_trace_website.py: test_no_text_reader", strips="none", core=True, **w1000)
    add("w1000-unavailable", "test_trace_website.py: test_no_text_reader", strips="unavailable", core=True, **w1000)
    steep = lambda **k: dict(dict(chan_fns=wg.STEEP_END, clip_db=True, top_logo=True, colours=se.REAL), **k)
    bass = (se._bass_out(wg.STEEP_END[0]), se._bass_out(wg.STEEP_END[1]))
    dip = lambda fn: lambda f: fn(f) - 30 * math.exp(-math.log2(f / 1000) ** 2 / 0.02)
    add("steep-1000", "test_trace_steep_end.py: test_out_at_the_top (the real form at 1000 px)", file="band", core=True,
        **steep())
    add("bass-1000", "test_trace_steep_end.py: test_out_in_the_bass", file="band", core=True, **steep(chan_fns=bass))
    add("dip-out-1000", "test_trace_steep_end.py: test_dip_out_of_the_grid", file="band", core=True,
        **steep(chan_fns=(dip(wg.STEEP_END[0]), dip(wg.STEEP_END[1]))))
    # (new committed look-alikes: a target line alone, a website's graph of a target, a target beside a measurement)
    add("alone-solid-1000", T + "test_target_line_alone", target="solid", curves=False, label="Sample Target",
        core=True)
    add("graph-1200", T + "test_target_graph_of_a_website", w=1200, look=True, label="Sample Target", core=True)
    add("target-solid-1000", "test_trace_website.py: test_target", target="solid", core=True)
    add("alone-solid-1000-measurement", T + "test_entry_of_a_measurement", target="solid", curves=False,
        want="measurement", label="Sample Target", file="alone-solid-1000", core=True)
    add("graph-1200-measurement", T + "test_entry_of_a_measurement_and_a_graph_of_a_target", w=1200, look=True,
        want="measurement", label="Sample Target", file="graph-1200", core=True)
    add("target-solid-1000-target", T + "test_entry_of_a_target (a target line across it)", target="solid",
        want="target", file="target-solid-1000", core=True)

    # ---- test_trace_target_only.py
    for w in (1000, 1396, 2234):
        for kind in ("solid", "dashed"):
            for jpeg in (None, 85):
                name = f"alone-{kind}-{w}" + (f"-jpeg{jpeg}" if jpeg else "")
                if name != "alone-solid-1000":
                    add(name, T + "test_target_line_alone", w=w, jpeg=jpeg, target=kind, curves=False,
                        label="Sample Target", path="array")
    for name, rng, jpeg, dark in (("alone-dashed-1000-35-85-jpeg60", (35, 85), 60, False),
                                  ("alone-dashed-1000-45-75-dark-jpeg85", (45, 75), 85, True),
                                  ("alone-dashed-1000-dark", (40, 80), None, True)):
        add(name, T + "test_target_line_alone_more_forms", jpeg=jpeg, dark=dark, target="dashed", curves=False,
            db_range=rng, label="Sample Target", path="array")
    for w in (1200, 1458, 2400):
        for jpeg in (None, 85):
            name = f"graph-{w}" + (f"-jpeg{jpeg}" if jpeg else "")
            if name != "graph-1200":
                add(name, T + "test_target_graph_of_a_website", w=w, jpeg=jpeg, look=True, label="Sample Target",
                    path="array")
    add("negative-axis-1000", T + "test_negative_axis_only_for_a_target", db_range=(-20, 20),
        chan_fns=(lambda f: 1.0 + math.sin(math.log2(f)), lambda f: math.sin(math.log2(f))), label="Sample Target",
        path="array")
    for name, w, jpeg, dark in (("graph-1000-dark-jpeg85", 1000, 85, True), ("graph-1000", 1000, None, False),
                                ("graph-1700", 1700, None, False)):
        add(name, T + "test_blue_shape_and_watermark_are_not_the_curve", w=w, jpeg=jpeg, dark=dark, look=True,
            label="Sample Target", path="array")
    add("graph-1700-strong-bands", T + "test_soft_db_bands_in_a_strong_color_are_not_the_curve", w=1700, look=True,
        bands=((5.0, "#f6ead8"), (3.4, "#efdfc6"), (1.8, "#e6d3b6")), label="Sample Target")
    for kind in ("solid", "dashed"):
        add(f"beside-{kind}-1000-target", T + "test_entry_of_a_target", target=kind,
            target_fn=lambda f: to.website_graph_target(f) - 14, db_range=(30, 80), want="target",
            label="Sample Target", path="array")
    add("graph-1000-no-line-30-target", T + "test_words_for_an_entry_of_a_target", look=True, target=None,
        db_range=(-30, 30), want="target", label="Sample Target", path="array")
    add("graph-1000-no-line-60-target", T + "test_words_for_an_entry_of_a_target", look=True, target=None,
        db_range=(-60, -20), want="target", label="Sample Target", path="array")
    for name, (kw, w, jpeg) in (("purple-550-jpeg20-measurement", (dict(colours=("#8e44ad", "#6c3483"), offset_db=5), 550, 20)),
                                ("gray-1000-measurement", (dict(colours=("#808080", "#6e6e6e")), 1000, None)),
                                ("black-1396-jpeg85-measurement", (dict(colours=("#000000", "#202020")), 1396, 85))):
        add(name, T + "test_measurement_that_the_app_cannot_read", w=w, jpeg=jpeg, want="measurement",
            label="Sample Target", path="array", **kw)
    add("blue-500-jpeg50-6db", T + "test_pale_measurement_in_a_small_jpeg", w=500, jpeg=50, offset_db=6,
        label="Sample Target", path="array")
    add("alone-solid-500-jpeg50", T + "test_pale_measurement_in_a_small_jpeg", w=500, jpeg=50, target="solid",
        curves=False, label="Sample Target", path="array")
    add("alone-dashed-500-jpeg85", T + "test_pale_measurement_in_a_small_jpeg", w=500, jpeg=85, target="dashed",
        curves=False, label="Sample Target", path="array")
    add("grid-only-1000-measurement", T + "test_entry_of_a_measurement_with_no_grey_line", curves=False,
        want="measurement", label="Sample Target", path="array")
    add("graph-1200-no-line-measurement", T + "test_entry_of_a_measurement_and_a_graph_of_a_target", w=1200,
        look=True, target=None, want="measurement", label="Sample Target", path="array")
    outs = {"treble down": ((lambda f: 62.5 - 25 * max(0.0, math.log2(f / 8000)) ** 1.5), False),
            "treble up, cut": ((lambda f: 62 + 25 * max(0.0, math.log2(f / 8000)) ** 1.5), True),
            "bass out at the bottom, cut": ((lambda f: 37.5 + 25 * math.log10(f / 20) if f < 200 else 62.5), True),
            "bass out to 21.9 Hz, cut": ((lambda f: 38.5 + 25 * math.log10(f / 20) if f < 200 else 63.5), True)}
    for i, (form, (fn, clip)) in enumerate(outs.items()):
        add(f"alone-out-{i}", T + f"test_target_line_out_of_the_grid ({form})", target="solid", curves=False,
            target_fn=fn, clip_db=clip, label="Sample Target", path="array")
    for w in (600, 1000, 2234):
        for kind, kw in (("grid", dict(curves=False)), ("page", dict(curves=False, page=True)),
                         ("graph", dict(look=True, target=None)), ("legend", dict(look=True, target_width=0.01))):
            for jpeg in (None, 60):
                add(f"noline-{kind}-{w}" + (f"-jpeg{jpeg}" if jpeg else ""), T + "test_no_line_gives_no_target", w=w,
                    jpeg=jpeg, label="Sample Target", path="array", **kw)
    for c1, c2, w, jpeg, off in (("#27ae60", "#1e8449", 550, 40, 5), ("#8e44ad", "#6c3483", 800, 40, 3),
                                 ("#27ae60", "#1e8449", 500, 50, 5)):
        add(f"pale-{c1[1:]}-{w}-jpeg{jpeg}", T + "test_pale_measurement_is_not_a_target", w=w, jpeg=jpeg,
            colours=(c1, c2), offset_db=off, label="Sample Target")

    # ---- test_trace_target_rules.py
    R = "test_trace_target_rules.py: "
    add("tinted-grey-1000", R + "test_tinted_grey_target", target="solid", curves=False, target_colour="#a09890",
        label="Sample Target")
    add("label-start-1200", R + "test_no_points_on_a_label", w=1200, target="solid", curves=False,
        target_fn=lambda f: 57.5 + 8 / (1 + (f / 100) ** 2), label="Sample Target")
    for i, (name, w, jpeg, page_dark, colour, kind, rows) in enumerate(tr.GREY_ROWS):
        for over in (True, False):
            add(f"grey-rows-{i}-{'over' if over else 'under'}", R + f"test_grey_db_grid_lines_are_not_the_target "
                f"({name})", w=w, jpeg=jpeg, dark=page_dark, path="array", curves=False, target=kind,
                target_fn=tr.harman(30, 80), db_range=(30, 80), target_colour=colour, grey_rows=rows + (over,),
                page="page" in name, label="Sample Target")
    add("row-grey-white-1000", R + "test_row_grey_on_a_white_page", curves=False, target="dashed",
        target_colour="#b0b0b0", db_range=(-10, 10), db_step=2, target_fn=lambda f: 0.15,
        grey_rows=("#707078", 1.0, True), background="#ffffff", label="Sample Target")
    add("row-grey-white-2234", R + "test_row_grey_on_a_white_page", w=2234, curves=False, target="solid",
        target_colour="#9e9ea3", db_range=(30, 80), db_step=5, target_fn=lambda f: 55.375,
        grey_rows=("#b4b4c0", 1.0, False), background="#ffffff", label="Sample Target")
    for i, (name, worst, kw) in enumerate(tr.TINTED):
        kw = dict(kw)
        add(f"tinted-rows-{i}", R + f"test_limit_grey_db_grid_lines_with_a_tint ({name})", w=kw.pop("plot_w"),
            curves=False, label="Sample Target", **kw)
    for i, (name, kind, other) in enumerate(tr.TWO):
        add(f"two-lines-{i}", R + f"test_two_target_lines ({name})", w=1396, path="array", curves=False, target=kind,
            target_fn=tr.harman(-20, 20), db_range=(-20, 20), extra=[(other, "#b0b0b0")], label="Sample Target")
    add("thin-line-1000-target", R + "test_one_thin_line_is_one_target_line", page=True, curves=False,
        target="solid", target_width=0.8, target_colour="#b0b0b0", target_fn=tr.tilt(-15, 15), db_range=(-15, 15),
        db_step=5, want="target", label="Sample Target")
    add("dotted-1000", R + "test_limit_dotted_line", target="dashed", target_dash=(1, 3), curves=False,
        target_fn=tr.harman(-20, 20), db_range=(-20, 20), label="Sample Target")
    add("text-across-1000-jpeg85-target", R + "test_limit_text_across_the_line", jpeg=85, curves=False,
        target="dashed", target_fn=lambda f: 0.3, db_range=(-20, 20), target_colour="#9ca29a", draw="across",
        want="target", label="Sample Target")
    add("text-along-700-target", R + "test_limit_text_along_the_line", w=700, curves=False, target="solid",
        target_colour="#b0b0b0", db_range=(-40, 40), db_step=10, target_fn=tr.tilt(-40, 40), target_look=True,
        draw="along", want="target", label="Sample Target")
    add("two-lines-one-found-1000-jpeg70-target", R + "test_limit_two_lines_with_one_not_found", jpeg=70,
        path="array", curves=False, target="dashed", target_fn=tr.harman(-20, 20), db_range=(-20, 20),
        target_colour="#c8c8c8", extra=[(tr.tilt(-20, 20), "#9e9ea3")], other=tr.tilt(-20, 20), want="target",
        label="Sample Target")
    for i, (name, w, jpeg, kind, colour, other) in enumerate(tr.SHELF):
        add(f"shelf-{i}-target", R + f"test_limit_two_lines_the_same_except_at_one_end ({name})", w=w, jpeg=jpeg,
            path="array", curves=False, target=kind, target_fn=tr.harman(-20, 20), db_range=(-20, 20),
            extra=[(other, colour)], other=other, want="target", label="Sample Target")
    add("black-1000-jpeg40-page", R + "test_limit_grey_measurement", jpeg=40, path="array", page=True,
        colours=("#000000", "#202020"), db_range=(35, 85), label="Sample Target")
    add("black-1000-jpeg40-page-measurement", R + "test_limit_grey_measurement", jpeg=40, path="array", page=True,
        colours=("#000000", "#202020"), db_range=(35, 85), want="measurement", label="Sample Target",
        file="black-1000-jpeg40-page")
    add("grey-measurement-1396-target", R + "test_limit_grey_measurement_beside_a_target", w=1396, path="array",
        curves=True, colours=("#808080", "#808080"), target="solid", target_fn=lambda f: tr.harman(40, 80)(f) - 14,
        db_range=(40, 80), target_colour="#9ca29a", want="target", label="Sample Target")
    for i, (name, colour, w, jpeg) in enumerate(tr.BANDS):
        add(f"soft-bands-{i}", R + f"test_soft_grey_db_bands ({name})", w=w, jpeg=jpeg, look=True, bands=tr.GRAYISH,
            target_colour=colour, label="Sample Target")

    # ---- test_trace_target_save.py's reads (the window's checks are W12's)
    S = "test_trace_target_save.py: "
    add("graph-1200-target", S + "test_target_alone_in_3_save", w=1200, look=True, want="target",
        label="Sample Target (Site 1)", file="graph-1200", core=True)
    add("alone-solid-1000-target", S + "test_kind_of_entry_and_picture_disagree", target="solid", curves=False,
        want="target", label="Sample Target (Site 1)", file="alone-solid-1000", core=True)
    add("two-targets-1396-target", S + "test_kind_of_entry_and_picture_disagree (two target lines)", w=1396,
        target="solid", curves=False, db_range=(-20, 20), target_fn=lambda f: 2 + 8 / (1 + (f / 100) ** 2),
        extra=[(lambda f: 10 + 8 / (1 + (f / 100) ** 2), "#b0b0b0")], want="target", label="Sample Target (Site 1)")

    # ---- test_trace_website.py
    W = "test_trace_website.py: "
    for w in (600, 1000, 1400):
        for jpeg in (None, 60):
            name = f"w{w}" + (f"-jpeg{jpeg}" if jpeg else "")
            if name != "w1000":
                add(name, W + "test_curve_is_the_true_average", w=w, jpeg=jpeg, file="auto")
    add("one-curve-1000", W + "test_one_curve", one_curve=True)
    add("target-dashed-1000-jpeg60", W + "test_target", jpeg=60, target="dashed")
    cross = lambda f: wg._iem(f) + 3.5 * math.sin(math.log2(f) * 3.1)
    near = lambda f: (wg._left(f) + wg._right(f)) / 2 - 1.5
    for name, w, jpeg, kw in (("hides-cross-1000-jpeg60", 1000, 60, {"target": "dashed", "target_fn": cross}),
                              ("hides-600-jpeg60", 600, 60, {"target": "dashed"}),
                              ("hides-page-800-solid-jpeg50", 800, 50, {"target": "solid", "page": True}),
                              ("hides-page-800-dashed-jpeg50", 800, 50, {"target": "dashed", "page": True}),
                              ("hides-near-600", 600, None, {"target": "dashed", "target_fn": near}),
                              ("hides-level-800-jpeg60", 800, 60, {"target": "solid", "target_fn": lambda f: 62.5}),
                              ("hides-cross-1000", 1000, None, {"target": "dashed", "target_fn": cross})):
        add(name, W + "test_target_where_the_band_hides_it", w=w, jpeg=jpeg, **kw)
    avg = lambda f: (wg._left(f) + wg._right(f)) / 2
    for i, (w, jpeg, kind, fn) in enumerate(((700, 30, "dashed", lambda f: avg(f) - 1), (500, 50, "solid", lambda f: avg(f) + 1),
                                             (1200, 30, "dashed", lambda f: avg(f) - 2), (700, 30, "solid", lambda f: 61.0))):
        add(f"off-line-{i}", W + "test_target_off_the_line", w=w, jpeg=jpeg, target=kind, target_fn=fn)
    for i, (w, jpeg, kind, fn, rng) in enumerate(((700, None, "dashed", lambda f: avg(f) - 1, (32, 72)),
                                                  (1000, 30, "solid", lambda f: avg(f) + 1, (33, 73)))):
        add(f"gray-text-{i}", W + "test_target_near_gray_text", w=w, jpeg=jpeg, target=kind, target_fn=fn,
            db_range=rng)
    add("level-48.6-1000", W + "test_target_known_limit", target="dashed", target_fn=lambda f: 48.6)
    add("two-level-1600-jpeg30", W + "test_target_with_two_level_parts", w=1600, jpeg=30, target="solid",
        target_fn=lambda f: 52 + 20 / (1 + math.exp(-40 * math.log2(f / 600))))
    add("dashes-8-4-1300-jpeg30", W + "test_target_with_two_level_parts", w=1300, jpeg=30, target="dashed",
        target_dash=(8, 4))
    add("no-labels-1000", W + "test_no_labels", labels=False)
    for name, w, jpeg, kw in (("channels-apart-1000", 1000, None, dict(offset_db=10)),
                              ("band-minus6.5-1000", 1000, None, dict(offset_db=-6.5)),
                              ("band-plus5-1000", 1000, None, dict(offset_db=5)),
                              ("band-minus5-1000", 1000, None, dict(offset_db=-5)),
                              ("orange-1000-jpeg60", 1000, 60, dict(colours=tw.ORANGE)),
                              ("out-50-90-1000", 1000, None, dict(db_range=(50, 90))),
                              ("out-50-76-1000", 1000, None, dict(db_range=(50, 76), db_step=2)),
                              ("edge-600-jpeg60", 600, 60, dict(db_range=(46, 76), db_step=2, offset_db=-3)),
                              ("edge-40-70-1000", 1000, None, dict(db_range=(40, 70), offset_db=-3)),
                              ("edge-50-76-1000", 1000, None, dict(db_range=(50, 76), db_step=2, offset_db=-3)),
                              ("edge-48-72-900", 900, None, dict(db_range=(48, 72), db_step=2)),
                              ("faded-minus3-1000", 1000, None, dict(offset_db=-3)),
                              ("faded-plus3-1000", 1000, None, dict(offset_db=3)),
                              ("faded-20-100-1000", 1000, None, dict(db_range=(20, 100), db_step=10, offset_db=3)),
                              ("light-colour-700-jpeg40", 700, 40, dict(colours=("#d9a05b", "#c08a45"), offset_db=1.5)),
                              ("far-900-jpeg50", 900, 50, dict(colours=("#74a9f7", "#5c93e6"), offset_db=-5,
                                                                db_range=(40, 70), db_step=5)),
                              ("far-1300-jpeg30", 1300, 30, dict(colours=("#a4b000", "#7d8700"), offset_db=-5,
                                                                 db_range=(40, 70), db_step=5)),
                              ("word-far-800-jpeg30", 800, 30, dict(colours=("#a4b000", "#7d8700"), offset_db=1.5)),
                              ("word-far-500-jpeg85", 500, 85, dict(colours=("#74a9f7", "#5c93e6"), offset_db=1)),
                              ("short-part-1000", 1000, None, dict(db_range=(50, 90), offset_db=3)),
                              ("lost-1600-jpeg30", 1600, 30, dict(colours=("#74a9f7", "#5c93e6"), offset_db=-4)),
                              ("lost-900-jpeg85", 900, 85, dict(colours=("#a4b000", "#7d8700"), offset_db=4)),
                              ("lost-orange-1600-jpeg30", 1600, 30, dict(colours=tw.ORANGE, offset_db=-2)),
                              ("lost-text-1800-jpeg20", 1800, 20, dict(colours=("#00a8c6", "#0087a0"), offset_db=-3)),
                              ("lost-text-1000-jpeg30", 1000, 30, dict(colours=tw.ORANGE, offset_db=-2.5)),
                              ("stretch-0", 1000, 60, dict(colours=("#00a8c6", "#0087a0"), offset_db=3)),
                              ("stretch-1", 1000, 40, dict(colours=("#74a9f7", "#5c93e6"), offset_db=-3)),
                              ("stretch-2", 1000, 60, dict(colours=("#e84393", "#c2337a"), offset_db=3)),
                              ("stretch-3", 1000, 40, dict(colours=("#00a8c6", "#0087a0"), offset_db=3)),
                              ("stretch-4", 1400, 40, dict(colours=tw.ORANGE, offset_db=-3)),
                              ("red-hue-1000", 1000, None, dict(one_curve=True, extra=[(lambda f: wg._iem(f) + 5 if f < 1500 else -100, "#c0392b")])),
                              ("violet-line-1000", 1000, None, dict(one_curve=True, extra=[(lambda f: wg._iem(f) + 5, "#8e44ad")])),
                              ("near-colour-1000-jpeg60", 1000, 60, dict(extra=[(lambda f: wg._iem(f) + 3 * math.sin(math.log2(f) * 0.5), "#5a48c0")])),
                              ("orange-1000", 1000, None, dict(colours=tw.ORANGE)),
                              ("orange-1000-jpeg90", 1000, 90, dict(colours=tw.ORANGE)),
                              ("target-solid-1000-jpeg60", 1000, 60, dict(target="solid"))):
        add(name, W + "the hard cases of the curve and the tracer's part", w=w, jpeg=jpeg, **kw)
    for xy, one in (((650, 236), True), ((300, 150), False), ((650, 232), False), ((650, 220), False),
                    ((620, 160), False)):
        add(f"legend-{xy[0]}-{xy[1]}" + ("-one" if one else ""), W + "test_legend_on_the_curve", legend_xy=xy,
            one_curve=one)
    for xy in ((680, 220), (680, 184)):
        add(f"legend-700-{xy[0]}-{xy[1]}", W + "test_legend_known_limit", w=700, legend_xy=xy)
    # (a curve on a small part of the grid only: measurement_colour finds no colour there, so a read's points never
    # fall under the save's 32, and trace_points (TR-1253) can't fail on a picture)
    short = lambda d: lambda f: 60.0 + d if 900 <= f <= 1100 else -100.0
    add("short-curve-1000", "a curve from 900 Hz to 1.1 kHz only (inventory 5, TR-1253)", chan_fns=(short(0.0), short(0.5)),
        clip_db=True)
    for xy in ((300, 212), (300, 196), (590, 84), (300, 120), (650, 188), (650, 84)):
        add(f"legend-600-{xy[0]}-{xy[1]}", W + "test_legend_words_at_600_px", w=600, legend_xy=xy)

    # ---- test_trace_real_page.py (beside the committed look-alikes above)
    P = "test_trace_real_page.py: test_grid_of_few_lines"
    add("w1000-one-website", P, lines=rp.ONE_WEBSITE, near=True, file="auto")
    add("w700-small-graph-16", P, w=700, lines=sorted(rp.SMALL_GRAPH + [300, 1500, 3000, 8000]), near=True,
        file="auto")
    add("w1000-ten-times-high", W + "test_labels_ten_times_off", decade=1, file="auto")
    add("w1000-ten-times-low", W + "test_labels_ten_times_off", decade=-1, file="auto")

    # ---- test_trace_band_rules.py (each point's error within one pixel)
    B = "test_trace_band_rules.py: "
    for i, (name, w, jpeg, kw) in enumerate(br.LOOK_ALIKES):
        add(f"rules-{i}", B + f"test_look_alikes_that_the_rules_read ({name})", w=w, jpeg=jpeg, near=True, **kw)
    for i, (name, w, jpeg, kw) in enumerate(br.SECOND_READ):
        add(f"second-{i}", B + f"test_second_read_with_the_wide_limit ({name})", w=w, jpeg=jpeg, near=True, **kw)
    for i, (limit, name, w, jpeg, kw) in enumerate(br.LOOSE_READ):
        add(f"loose-{i}", B + f"test_reads_with_a_looser_limit ({name})", w=w, jpeg=jpeg, near=True, **kw)
    stp = dict(chan_fns=wg.STEEP_END, clip_db=True, db_range=(40, 80))
    add("narrow-red-500-jpeg85", B + "test_narrow_peak_and_words_on_a_channel", w=500, jpeg=85, near=True,
        colours=("#c0392b", "#962d22"), legend_xy=(120, 60), **stp)
    add("words-orange-500", B + "test_narrow_peak_and_words_on_a_channel", w=500, near=True,
        colours=("#e67e22", "#c96a15"), legend_xy=(600, 120), **stp)
    add("words-olive-500-jpeg85", B + "test_narrow_peak_and_words_on_a_channel", w=500, jpeg=85, near=True,
        colours=("#8a8a2a", "#6e6e1f"), legend_xy=(600, 120), **stp)
    add("gap-olive-500-jpeg50", B + "test_part_with_no_curve_where_the_curve_goes_on_evenly", w=500, jpeg=50,
        near=True, colours=("#8a8a2a", "#6e6e1f"), legend_xy=(300, 200), target="solid", db_range=(40, 80))
    add("gap-green-700-jpeg30", B + "test_part_with_no_curve_where_the_curve_goes_on_evenly", w=700, jpeg=30,
        near=True, colours=("#2e8b57", "#1f6b41"), legend_xy=(120, 60), offset_db=2.0, db_range=(40, 80))
    for w, jpeg in ((1200, 50), (800, 70)):
        add(f"look-dashed-{w}-jpeg{jpeg}", B + "test_target_alone_in_a_jpeg", w=w, jpeg=jpeg, look=True,
            target="dashed", page=False, near=True)
    add("pale-curve-600-jpeg30", B + "test_pale_curve_beside_a_target_line", w=600, jpeg=30, near=True,
        colours=("#2e8b57", "#1f6b41"), legend_xy=(600, 120), one_curve=True, offset_db=4.0, target="dashed",
        db_range=(30, 90), chan_fns=br._random_curves(624472, 30, 90))

    # ---- test_trace_steep_end.py (the real form's options, or in place of them)
    E = "test_trace_steep_end.py: "
    blue = dict(chan_fns=None, top_logo=False, colours=("#1a48a0", "#0d357d"))
    for name, w, jpeg, kw in (("steep-1396", 1396, None, steep()), ("steep-1117", 1117, None, steep()),
                              ("steep-1675", 1675, None, steep()), ("steep-2234", 2234, None, steep()),
                              ("steep-1117-jpeg85", 1117, 85, steep()), ("steep-1396-jpeg85", 1396, 85, steep()),
                              ("steep-1675-jpeg85", 1675, 85, steep()), ("steep-2234-jpeg85", 2234, 85, steep()),
                              ("steep-1396-jpeg60", 1396, 60, steep()), ("steep-1396-jpeg30", 1396, 30, steep()),
                              ("steep-2234-jpeg60", 2234, 60, steep()), ("steep-2234-jpeg30", 2234, 30, steep()),
                              ("out-top-1000", 1000, None, steep(chan_fns=se.OUT_TOP)),
                              ("out-top-1396", 1396, None, steep(chan_fns=se.OUT_TOP)),
                              ("bass-1396", 1396, None, steep(chan_fns=bass)),
                              ("bass-2234-jpeg85", 2234, 85, steep(chan_fns=bass)),
                              ("dip-out-1396", 1396, None, steep(chan_fns=(dip(wg.STEEP_END[0]), dip(wg.STEEP_END[1])))),
                              ("one-out-800", 800, None, steep(**blue, clip_db=True, db_range=(48, 88), db_step=5)),
                              ("one-out-1000", 1000, None, steep(**blue, clip_db=True, db_range=(48, 88), db_step=5)),
                              ("one-out-1000-jpeg85", 1000, 85, steep(**blue, clip_db=True, db_range=(48, 88), db_step=5)),
                              ("one-out-1300", 1300, None, steep(**blue, clip_db=True, db_range=(48, 88), db_step=5)),
                              ("no-cut-800", 800, None, steep(**blue, clip_db=False, db_range=(48, 88), db_step=5)),
                              ("no-cut-1396", 1396, None, steep(**blue, clip_db=False, db_range=(48, 88), db_step=5)),
                              ("narrow-gap-800", 800, None, steep(**blue, clip_db=True, db_range=(47.5, 87.5), db_step=5)),
                              ("narrow-gap-1000", 1000, None, steep(**blue, clip_db=True, db_range=(47.5, 87.5), db_step=5)),
                              ("narrow-gap-1396", 1396, None, steep(**blue, clip_db=True, db_range=(47.5, 87.5), db_step=5)),
                              ("narrow-gap-1396-minus3", 1396, None, steep(**blue, clip_db=True, db_range=(44.5, 84.5),
                                                                           db_step=5, offset_db=-3.0)),
                              ("straight-800", 800, None, steep(**blue, clip_db=False, db_range=(48.5, 88.5), db_step=5)),
                              ("straight-1000", 1000, None, steep(**blue, clip_db=False, db_range=(48.5, 88.5), db_step=5)),
                              ("end-middle-1000", 1000, None, steep(chan_fns=bass, db_range=(47, 87), db_step=5)),
                              ("end-middle-1396", 1396, None, steep(chan_fns=bass, db_range=(48, 88), db_step=5)),
                              ("wide-out-1000", 1000, None, steep(**blue, clip_db=True, target="solid",
                                                                  db_range=(52, 92), db_step=5)),
                              ("ends-early-1000", 1000, None, steep(**blue, clip_db=False, db_range=(55, 95))),
                              ("falls-1000", 1000, None, steep(chan_fns=(lambda f: wg.STEEP_END[0](f) - 40 * max(0.0, math.log2(f / 7500)),
                                                                         lambda f: wg.STEEP_END[1](f) - 40 * max(0.0, math.log2(f / 7500))))),
                              ("stays-1000", 1000, None, steep(chan_fns=None, clip_db=False, top_logo=False)),
                              ("dip-touches-1000", 1000, None, steep(**blue, clip_db=False, db_range=(50, 90), offset_db=3))):
        add(name, E + "the forms of real screen copies", w=w, jpeg=jpeg, **kw)
    for kind in ("solid", "dashed"):
        for clip in (False, True):
            add(f"target-out-800-{kind}-{'cut' if clip else 'drawn'}", E + "test_target_when_the_curve_is_out", w=800,
                **steep(**dict(blue, clip_db=clip), target=kind, db_range=(55, 85), db_step=5))
        for w in (1000, 1396):
            add(f"target-bass-{w}-{kind}", E + "test_target_when_the_curve_is_out", w=w,
                **steep(chan_fns=bass, target=kind))
    add("target-48-88-1000", E + "test_target_when_the_curve_is_out", **steep(**blue, clip_db=True, target="solid",
                                                                              db_range=(48, 88), db_step=5))
    add("target-50-90-1000", E + "test_target_when_the_curve_is_out", **steep(**blue, clip_db=True, target="solid",
                                                                              db_range=(50, 90), db_step=5))
    for xy in ((700, 150), (650, 120), (560, 100), (680, 180), (700, 220)):
        add(f"steep-legend-{xy[0]}-{xy[1]}", E + "test_legend_on_the_steep_part", w=1396, **steep(legend_xy=xy))
    for w, xy in ((1396, (690, 200)), (1000, (690, 200)), (1000, (700, 150))):
        add(f"steep-legend-{w}-{xy[0]}-{xy[1]}", E + "test_legend_known_limit", w=w, **steep(legend_xy=xy))
    for crop in ((5, 5), (20, 0), (0, 25), (40, 0), (0, 40)):
        add(f"cut-{crop[0]}-{crop[1]}", E + "test_cut_screen_copy", w=1396, crop=crop, **steep())
    return out


# ---------------------------------------------------------------- drawing and reading

def draw_text(wg, img, truth, how):
    """test_limit_text_across_the_line's and test_limit_text_along_the_line's text, drawn on the picture."""
    from PySide6.QtCore import QPointF
    from PySide6.QtGui import QColor, QFont, QPainter
    s = truth["scale"]
    g = QPainter(img)
    g.setRenderHint(QPainter.Antialiasing)
    g.setRenderHint(QPainter.TextAntialiasing)
    font = QFont("Arial")
    if how == "across":
        font.setPixelSize(max(6, round(10 * s)))
        font.setBold(True)
        g.setFont(font)
        g.setPen(QColor("#808080"))
        g.translate(truth["x"](150) + 0.5, truth["y"](0.3) + 0.5)
        g.rotate(-60)
        g.drawText(QPointF(-40 * s, 4 * s), "Sample Target (Tilt)")
    else:
        font.setPixelSize(max(6, round(9 * s)))
        font.setBold(True)
        g.setFont(font)
        g.setPen(QColor("#9e9ea3"))
        g.drawText(QPointF(truth["x"](60) - 60 * s, truth["y"](truth["tgt"](60)) + 6 * s),
                   "Sample Target (Tilt: -0.8dB/Oct, Bass: 6dB)")
    g.end()


def dark(rgb):
    """The same hue and chroma, the lightness inverted (a dark page): test_trace_target_only.py's dark."""
    a = rgb.astype(np.int32)
    return np.clip(a + (255 - a.max(2) - a.min(2))[..., None], 0, 255).astype(np.uint8)


def picture_of(wg, c):
    """(rgb, truth) of a case, as its test makes them."""
    img, truth = (wg.target_graph(c.w, **c.kw) if c.look else wg.website_graph(plot_w=c.w, **c.kw))
    if c.draw:
        draw_text(wg, img, truth, c.draw)
    if c.path == "array":
        from PySide6.QtGui import QImage
        rgb = wg.as_rgb(img)
        if c.dark:
            rgb = dark(rgb)
        if c.jpeg:
            h, w = rgb.shape[:2]
            rgb = np.ascontiguousarray(rgb)
            rgb = wg.as_rgb(QImage(rgb.data, w, h, 3 * w, QImage.Format_RGB888).copy(), c.jpeg)
    else:
        rgb = wg.as_rgb(img, c.jpeg)
    if c.crop:
        left, right = c.crop
        rgb = np.ascontiguousarray(rgb[:, left:rgb.shape[1] - right])
        truth = dict(truth, words=[dict(q, x0=q["x0"] - left, x1=q["x1"] - left) for q in truth["words"]])
    return rgb, truth


def truth_of(wg, c, truth):
    """The true curves at the points' frequencies, and what the tests compare the grid with."""
    out = {"n0": N0, "avg": None, "tgt": None, "chans": None, "other": None, "near": None, "near_of": None,
           "band_true": None, "plot": {k: float(v) for k, v in truth["plot"].items()},
           "db_rows": [float(v) for v in truth["db_rows"]], "ticks": [float(truth["x"](f)) for f in wg.TICKS]}
    on = lambda fn: short_of([fn(f) for f in GRID])
    if truth["avg"]:
        out["avg"] = on(truth["avg"])
    if truth["tgt"]:
        out["tgt"] = on(truth["tgt"])
    if len(truth["chans"]) == 2:
        if c.chans:
            out["chans"] = [on(fn) for fn in truth["chans"]]
        fs = [20 * 1000 ** (i / 999) for i in range(1000)]
        out["band_true"] = float(np.percentile([abs(truth["chans"][0](f) - truth["chans"][1](f)) for f in fs], 90))
    if c.other:
        out["other"] = on(c.other)
    if c.near:
        fn = truth["tgt"] if c.look else truth["avg"]
        px = 10 ** (3 / c.w)
        out["near_of"] = "tgt" if c.look else "avg"
        out["near"] = ",".join(f"{fn(f * px ** (k / 4)):.6g}" for f in GRID for k in range(-4, 5))
    return out


def strips_of(ta, wg, c, truth, words):
    """The stand-in for read_strip (and the ocr_words) a case is read with."""
    from ui import ocr
    if c.strips == "none":
        return ta.read_strip, None
    if c.strips == "unavailable":
        def no_reader(_rgb):
            raise ocr.Unavailable("no text reader for this language (a stand-in for the test)")
        return ta.read_strip, no_reader
    whole = wg.truth_reader({"words": words})
    if c.strips == "on-lines":
        gap = abs(truth["db_rows"][1] - truth["db_rows"][0])

        def reader(rgb, ocr_words, x0, y0, x1, y1, k, gray, copies=1):
            ws = whole(rgb, ocr_words, x0, y0, x1, y1, k, gray, copies)
            if x1 - x0 > 0.2 * rgb.shape[1]:
                return ws  # (the frequency labels' strip)
            if y1 - y0 > 1.2 * gap:
                return []
            return [w for w in ws if abs((w["y0"] + w["y1"]) / 2 - (y0 + y1) / 2) <= (y1 - y0) / 6]
        return reader, NO_WORDS
    return whole, NO_WORDS


def line_of(tg, whole):
    if tg is None:
        return None
    xs = sorted(tg["ys"])
    lx = sorted(tg["line"])
    return {"cols": cols_text(xs), "ys": array([tg["ys"][x] for x in xs], whole), "hidden": cols_text(tg["hidden"]),
            "colour": [int(v) for v in tg["colour"]], "strong": bool(tg["strong"]), "line_cols": cols_text(lx),
            "line": array([tg["line"][x] for x in lx], whole), "fade": int(tg["fade"]),
            "second": bool(tg.get("second", False))}


def points_of(pts, whole):
    if pts is None:
        return None
    return {"f": array([p[0] for p in pts], whole), "v": array([p[1] for p in pts], whole)}


def way_of(wide):
    if wide is None:
        return None
    loose = wide.get("loose")
    return {"beside": wide.get("beside"), "loose": [*next(iter(loose.items()))] if loose else None,
            "pale": list(wide["pale"]) if wide.get("pale") else None}


def read_steps(ta, c, rgb, read_strip, ocr_words):
    """auto_read of a picture with a case's stand-in (drawn_labels off), each read_once's steps kept."""
    real = {n: getattr(ta, n) for n in ("read_once", "find_target", "band")}
    reads, cur = [], {}

    def read_once(rgb_, ocr_words_=None, jpeg_=False, name="Traced graph", want=None, wide=None):
        cur.clear()
        cur.update(way=way_of(wide), targets=[], band=None)
        r = real["read_once"](rgb_, ocr_words_, jpeg_, name, want, wide)
        reads.append((dict(cur), r, wide))
        return r

    def band(*a, **k):
        cur["band"] = real["band"](*a, **k)
        return cur["band"]

    def find_target(t, top, bot, lw, alone=False):
        tg = real["find_target"](t, top, bot, lw, alone)
        cur["targets"].append((bool(alone), float(lw), tg))
        return tg
    strip, drawn = ta.read_strip, ta.DRAWN
    try:
        ta.read_once, ta.find_target, ta.band = read_once, find_target, band
        ta.read_strip, ta.DRAWN = read_strip, None
        final = ta.auto_read(rgb, ocr_words, bool(c.jpeg), c.label, c.want)
    finally:
        ta.read_once, ta.find_target, ta.band = real["read_once"], real["find_target"], real["band"]
        ta.read_strip, ta.DRAWN = strip, drawn
    out = []
    for k, (steps, r, wide) in enumerate(reads):
        whole = not c.core and k == 0
        t = r.tracer
        band = steps["band"]
        cs = t.curves
        target = next((i for i, q in enumerate(cs) if q is r.target), None) if r.target is not None else None
        curve = next((i for i, q in enumerate(cs) if q is r.curve), None) if r.curve is not None else None
        v = t.v
        out.append({
            "way": steps["way"], "ok": bool(r.ok), "checks": [[q.name, bool(q.ok), q.reason] for q in r.checks],
            "out_words": r.out_words, "target_only": bool(r.target_only), "curve": curve, "target": target,
            "curves": [[q["label"], bool(q.get("target", False)),
                        None if q.get("colour") is None else [int(x) for x in q["colour"]]] for q in cs],
            "cur": int(t.cur) if cs else 0,
            "ys": array(cs[0]["ys"], whole) if cs else None,
            "tys": array(cs[target]["ys"], whole) if target is not None else None,
            "points": points_of(r.points, whole), "target_points": points_of(r.target_points, whole),
            "plot": None if r.plot is None else [int(r.plot[k]) for k in ("x0", "y0", "x1", "y1")],
            "v": {"f1": v["f1"], "f2": v["f2"], "d1": v["d1"], "d2": v["d2"], "tol": int(v["tol"]),
                  "ppo": int(v["ppo"]), "fmin": str(v["fmin"]), "fmax": str(v["fmax"]), "dashed": bool(v["dashed"])},
            "jpeg": bool(t.ta["jpeg"]), "axis_note": t.axis_note, "detect_note": t.detect_note,
            "label_words": len(t.label_words), "size": [int(t.W), int(t.H)],
            "frame": None if not t.has_image else [int(t.box[k]) for k in ("x0", "x1", "y0", "y1")],
            "lost": None if band is None else int(band["cut"]["lost"]),
            "targets": [[a, lw, line_of(tg, whole)] for a, lw, tg in steps["targets"]]})
    return {"reads": out, "result": next(k for k, (_s, r, _w) in enumerate(reads) if r is final)}


def picture(wg, folder, file, want_mark):
    from PySide6.QtGui import QImage
    rgb = wg.as_rgb(QImage(os.path.join(FIXTURES, folder, file)))
    if mark(rgb) != want_mark:
        raise SystemExit(f"{folder}\\{file} is not the picture its fixture recorded: nothing recorded")
    return rgb


def main():
    import json
    from fixtures_common import _load, app_copy, from_copy, write_fixture
    from record_tracer_fixtures import save_png
    from record_tracer_pictures import qt_session
    # (the look-alikes are drawn in Consolas: Qt's offscreen platform has no fonts of its own, so it takes Windows'
    # folder, read only, as the tests do)
    os.environ["QT_QPA_FONTDIR"] = os.path.join(os.environ.get("WINDIR", r"C:\Windows"), "Fonts")
    qt_session()
    only = set(sys.argv[1:])
    with app_copy() as app:
        from ui import trace_auto as ta
        from ui import trace_core as tc
        from_copy(app, ta, tc)
        import PySide6
        import scipy
        sys.path.insert(0, os.path.join(app.source, "tests"))
        from helpers import website_graph as wg
        mods = {k: _load(f"{f}_of_python_final", os.path.join(app.source, "tests", "tracer", f + ".py")) for k, f in (
            ("only", "test_trace_target_only"), ("rules", "test_trace_target_rules"),
            ("website", "test_trace_website"), ("real", "test_trace_real_page"), ("band", "test_trace_band_rules"),
            ("steep", "test_trace_steep_end"))}
        known = {}
        for folder, file in (("auto", "auto.json"), ("band", "band.json"), ("local", "local.json")):
            path = os.path.join(FIXTURES, folder, file)
            if os.path.isfile(path):
                with open(path, encoding="utf-8") as fh:
                    for k in json.load(fh)["cases"]:
                        known.setdefault(k["name"], (folder, k["file"], k["mark"]))
        core, local, saved = [], [], {}
        for c in cases(wg, mods):
            if only and c.name not in only:
                continue
            rgb, truth = picture_of(wg, c)
            m = mark(rgb)
            if c.file in ("auto", "band") or (c.file or "").startswith("auto:"):
                folder, file, want = known[c.file[5:] if c.file.startswith("auto:") else c.name]
                if want != m:
                    raise SystemExit(f"{c.name}: drawn here, it differs from its recorded picture: nothing recorded")
            elif c.file:
                folder, file, want = saved[c.file]
                if want != m:
                    raise SystemExit(f"{c.name}: drawn here, it differs from {c.file}'s picture: nothing recorded")
            else:
                folder = "read" if c.core else "local"
                file = f"{c.name}.png" if c.core else f"read-{c.name}.png"
                os.makedirs(os.path.join(FIXTURES, folder), exist_ok=True)
                save_png(rgb, os.path.join(FIXTURES, folder, file))
            saved[c.name] = (folder, file, m)
            if folder == "read" or folder == "auto" or folder == "band":
                again = picture(wg, folder, file, m)  # (the saved picture is the one the read gets)
                del again
            words = truth["words"]
            read_strip, ocr_words = strips_of(ta, wg, c, truth, words)
            got = read_steps(ta, c, rgb, read_strip, ocr_words)
            (core if c.core else local).append(
                {"name": c.name, "from": c.test, "dir": folder, "file": file, "mark": m, "jpeg": c.jpeg,
                 "want": c.want, "label": c.label, "strips": c.strips, "w": c.w, "words": [word(q) for q in words],
                 "truth": truth_of(wg, c, truth), **got})
            print(c.name, rgb.shape, "reads:", len(got["reads"]), "result:", got["result"], flush=True)
        about = {"pyside6": PySide6.__version__, "numpy": np.__version__, "scipy": scipy.__version__}
        if not only:
            write_fixture(os.path.join(OWN, "read.json"), {"about": about, "n0": N0, "cases": core})
            write_fixture(os.path.join(LOCAL, "read-local.json"), {"about": about, "n0": N0, "cases": local})
        else:
            print("(a part only: nothing written but the pictures)")


if __name__ == "__main__":
    main()
