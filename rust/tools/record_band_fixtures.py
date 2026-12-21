"""The fixtures of rust\\tracer's automatic read, part 2 (the measurement's colour, its band and the checks of the
curve), recorded from python-final's own trace_auto in a copy of it (fixtures_common.py), in a process with no window
(Qt's offscreen platform, Windows' fonts named for it, read only).

    PY = "<main folder>\\.venv\\Scripts\\python.exe" -X utf8
    PY rust\\tools\\record_band_fixtures.py        about 4 minutes (record_auto_fixtures.py's pictures first)

Where: tests\\fixtures\\band\\band.json and its few look-alikes (committed: the owner's decision O2, "Only the core
ones"); tests\\fixtures\\local\\band-local.json and its look-alikes (band-*.png), kept on this PC only (git-ignored:
their checks skip, saying so, where the folder is missing, as on GitHub).

What it records, for each look-alike: the picture the read gets (PNG, lossless; a JPEG form after its decoding), its
true words (they stand in for the text reader, as helpers.website_graph.truth_reader does in the Python tests, with
drawn_labels off as tests\\tracer\\conftest.py has it), and auto_read's reads of it, each with its steps:
measurement_colour, band's input px_db and its result, out_parts, height_steps, the straight_gap tests, find_target's
answers (only whether its line was in a strong colour: the target line is part 3's), and the read's checks and words.
The look-alikes are those of record_auto_fixtures.py (their pictures and words are read from its fixtures, checked by
their marks) and those of the Python tests of the band's rules, the steep forms of a real screen copy and the hard
cases of the curve (tests\\tracer\\test_trace_band_rules.py, test_trace_steep_end.py, test_trace_website.py), each
named with the test it comes from. Numbers keep every digit. An array of whole numbers is one text of runs
("value*count"); an array of other numbers is one text, its numbers parted by commas and an empty place for NaN, in
band-local.json for each look-alike's first read; elsewhere (band.json, and the later reads) each such array is kept in
short: its count of numbers, their sum in order and the runs of columns that have one (the committed fixtures stay
small).
"""
import math
import os
import sys
import zlib

import numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(os.path.dirname(HERE))
FIXTURES = os.path.join(ROOT, "rust", "tracer", "tests", "fixtures")
OWN = os.path.join(FIXTURES, "band")
LOCAL = os.path.join(FIXTURES, "local")

sys.path.insert(0, HERE)

NO_WORDS = lambda rgb: []  # (an ocr_words that reads nothing: the stand-in gives the words)
REAL = ("#002b83", "#0048b4")  # (test_trace_steep_end.py: the colours of the real screen copy's curves)
BLUE_PAIR = ("#1a48a0", "#0d357d")
ORANGE = ("#e67e22", "#c96a15")
CREAM = (255, 247, 234)
FLOATS = ("top", "bot", "mid", "first", "c1", "c2", "m1", "m2", "full_top", "full_bot")
INTS = ("runs", "mruns", "touch")


def steep_kw(**kw):
    """test_trace_steep_end.py's read(): the real form's options, kw in place of them or more."""
    return dict(dict(chan_fns="STEEP_END", clip_db=True, top_logo=True, colours=REAL), **kw)


# (name, kept with the committed fixtures, the Python test it comes from, website_graph's options, JPEG quality,
# columns cut off at the left and right); "STEEP_END", "BASS", "DIP", "FALL" and "OUT_TOP" name curves made below
CASES = [
    # test_trace_steep_end.py
    ("steep-1000", True, "test_trace_steep_end.py (the real form at 1000 px)", steep_kw(), None, None),
    ("bass-1000", True, "test_trace_steep_end.py: test_out_in_the_bass", steep_kw(chan_fns="BASS"), None, None),
    ("dip-out-1000", True, "test_trace_steep_end.py: test_dip_out_of_the_grid", steep_kw(chan_fns="DIP"), None, None),
    ("steep-1396", False, "test_trace_steep_end.py: test_real_form_is_read", steep_kw(), None, None),
    ("steep-1117", False, "test_trace_steep_end.py: test_screen_scales", steep_kw(), None, None),
    ("steep-1396-jpeg85", False, "test_trace_steep_end.py: test_jpeg", steep_kw(), 85, None),
    ("steep-1396-jpeg30", False, "test_trace_steep_end.py: test_jpeg_known_limit", steep_kw(), 30, None),
    ("out-top-1000", False, "test_trace_steep_end.py: test_out_at_the_top", steep_kw(chan_fns="OUT_TOP"), None, None),
    ("one-out-1000", False, "test_trace_steep_end.py: test_one_channel_out_in_the_middle",
     steep_kw(chan_fns=None, top_logo=False, colours=BLUE_PAIR, db_range=(48, 88), db_step=5), None, None),
    ("one-out-1000-jpeg85", False, "test_trace_steep_end.py: test_one_channel_out_in_the_middle",
     steep_kw(chan_fns=None, top_logo=False, colours=BLUE_PAIR, db_range=(48, 88), db_step=5), 85, None),
    ("no-cut-800", False, "test_trace_steep_end.py: test_one_channel_out_in_the_middle (no cut)",
     steep_kw(chan_fns=None, clip_db=False, top_logo=False, colours=BLUE_PAIR, db_range=(48, 88), db_step=5), None,
     None),
    ("narrow-gap-1000", False, "test_trace_steep_end.py: test_narrow_gap_next_to_the_edge",
     steep_kw(chan_fns=None, top_logo=False, colours=BLUE_PAIR, db_range=(47.5, 87.5), db_step=5), None, None),
    ("narrow-gap-1396", False, "test_trace_steep_end.py: test_narrow_gap_next_to_the_edge (-3 dB)",
     steep_kw(chan_fns=None, top_logo=False, colours=BLUE_PAIR, db_range=(44.5, 84.5), db_step=5, offset_db=-3.0),
     None, None),
    ("straight-1000", False, "test_trace_steep_end.py: test_straight_line_known_limit",
     steep_kw(chan_fns=None, clip_db=False, top_logo=False, colours=BLUE_PAIR, db_range=(48.5, 88.5), db_step=5),
     None, None),
    ("end-and-middle-1000", False, "test_trace_steep_end.py: test_end_and_middle_out_of_the_grid",
     steep_kw(chan_fns="BASS", db_range=(47, 87), db_step=5), None, None),
    ("wide-out-1000", False, "test_trace_steep_end.py: test_wide_part_out_in_the_middle",
     steep_kw(chan_fns=None, top_logo=False, colours=BLUE_PAIR, target="solid", db_range=(52, 92), db_step=5), None,
     None),
    ("ends-early-1000", False, "test_trace_steep_end.py: test_curve_that_ends_early",
     steep_kw(chan_fns=None, clip_db=False, top_logo=False, colours=BLUE_PAIR, db_range=(55, 95)), None, None),
    ("falls-1000", False, "test_trace_steep_end.py: test_curve_that_ends_early (88 %)", steep_kw(chan_fns="FALL"),
     None, None),
    ("target-out-800", False, "test_trace_steep_end.py: test_target_when_the_curve_is_out",
     steep_kw(chan_fns=None, clip_db=False, top_logo=False, colours=BLUE_PAIR, target="solid", db_range=(55, 85),
              db_step=5), None, None),
    ("dip-touches-1000", False, "test_trace_steep_end.py: test_dip_that_touches_the_edge",
     steep_kw(chan_fns=None, clip_db=False, top_logo=False, colours=BLUE_PAIR, db_range=(50, 90), offset_db=3),
     None, None),
    ("legend-steep-1396", False, "test_trace_steep_end.py: test_legend_on_the_steep_part",
     steep_kw(legend_xy=(700, 150)), None, None),
    ("legend-cross-1000", False, "test_trace_steep_end.py: test_legend_known_limit",
     steep_kw(legend_xy=(690, 200)), None, None),
    ("cut-copy-1396", False, "test_trace_steep_end.py: test_cut_screen_copy", steep_kw(), None, (20, 0)),
    # test_trace_band_rules.py: LOOK_ALIKES, SECOND_READ, LOOSE_READ and the look-alikes of its other tests
    ("rules-steep-1800-jpeg70", False, "test_trace_band_rules.py: a steep pair of channels near the grid's end",
     dict(colours=("#6fb3e0", "#4f97c8"), legend_xy=(200, 280), offset_db=4.0, target="solid", chan_fns="STEEP_END",
          clip_db=True, db_range=(40, 80)), 70, None),
    ("rules-olive-500-jpeg85", False, "test_trace_band_rules.py: an olive curve with a gray target line",
     dict(colours=("#8a8a2a", "#6e6e1f"), legend_xy=(300, 200), one_curve=True, offset_db=4.0, target="solid",
          db_range=(40, 80)), 85, None),
    ("rules-light-blue-500-jpeg85", False, "test_trace_band_rules.py: a light blue curve in a small JPEG",
     dict(colours=("#6fb3e0", "#4f97c8"), legend_xy=(200, 280), one_curve=True, offset_db=1.0, db_range=(40, 80)), 85,
     None),
    ("rules-green-500-jpeg70", True, "test_trace_band_rules.py: the widest piece ends before the grid's end",
     dict(colours=("#2e8b57", "#1f6b41"), legend_xy=(200, 280), db_range=(40, 80)), 70, None),
    ("rules-level-line-500-jpeg70", False, "test_trace_band_rules.py: a level line beside a single curve",
     dict(colours=("#1a48a0", "#0d357d"), legend_xy=(600, 120), one_curve=True, offset_db=2.0, target="dashed",
          db_range=(40, 80)), 70, None),
    ("rules-second-line-1200-jpeg30", False, "test_trace_band_rules.py: a second line for a few columns",
     dict(colours=("#c0392b", "#962d22"), legend_xy=(120, 60), one_curve=True, target="solid", chan_fns="STEEP_END",
          clip_db=True, db_range=(40, 80)), 30, None),
    ("rules-gray-pieces-1000-jpeg50", False, "test_trace_band_rules.py: pieces of the gray target line",
     dict(colours=("#2e8b57", "#1f6b41"), page=True, legend_xy=(300, 200), one_curve=True, offset_db=4.0,
          target="solid", chan_fns="STEEP_END", clip_db=True, db_range=(40, 80)), 50, None),
    ("rules-weak-ticks-500-jpeg30", False, "test_trace_band_rules.py: the grid's light lines in a small JPEG",
     dict(colours=("#c0392b", "#962d22"), legend_xy=(500, 285), db_range=(40, 80)), 30, None),
    ("rules-dashed-600-jpeg30", False, "test_trace_band_rules.py: the same with a dashed target line",
     dict(colours=("#1a48a0", "#0d357d"), legend_xy=(500, 285), target="dashed", db_range=(40, 80)), 30, None),
    ("rules-pale-line-600-jpeg50", False, "test_trace_band_rules.py: the gray target line under a narrow peak",
     dict(colours=("#2e8b57", "#1f6b41"), legend_xy=(600, 120), one_curve=True, offset_db=4.0, target="solid",
          chan_fns="STEEP_END", clip_db=True, db_range=(40, 80)), 50, None),
    ("rules-dip-700", False, "test_trace_band_rules.py: one channel at its dip where the other is steep",
     dict(colours=("#c0392b", "#962d22"), legend_xy=(120, 60), target="solid", chan_fns="STEEP_END", clip_db=True,
          db_range=(40, 80)), None, None),
    ("rules-level-steps-600-jpeg85", False, "test_trace_band_rules.py: a JPEG's level steps on a steep part",
     dict(colours=("#6fb3e0", "#4f97c8"), legend_xy=(300, 200), offset_db=1.0, db_range=(40, 80)), 85, None),
    ("rules-thin-pair-500", False, "test_trace_band_rules.py: a steep pair of thin lines",
     dict(colours=("#2e8b57", "#1f6b41"), page=True, legend_xy=(200, 280), offset_db=4.0, target="solid",
          chan_fns="STEEP_END", clip_db=True, db_range=(40, 80)), None, None),
    ("rules-page-500-jpeg30", False, "test_trace_band_rules.py: 13 or 14 of the grid's lines as strong peaks",
     dict(colours=("#1a48a0", "#0d357d"), page=True, legend_xy=(500, 285), db_range=(40, 80)), 30, None),
    ("rules-tip-2400-jpeg70", False, "test_trace_band_rules.py: a steep pair whose tip is 2.05 rows from the edge",
     dict(colours=("#6fb3e0", "#4f97c8"), legend_xy=(600, 120), offset_db=2.0, target="dashed", chan_fns="STEEP_END",
          clip_db=True, db_range=(40, 80)), 70, None),
    ("rules-green-700-jpeg50", False, "test_trace_band_rules.py: a green pair 4 dB apart in a JPEG",
     dict(colours=("#2e8b57", "#1f6b41"), legend_xy=(500, 285), offset_db=4.0, db_range=(40, 80)), 50, None),
    ("rules-green-500-jpeg70-1db", False, "test_trace_band_rules.py: a green pair 1 dB apart in a small JPEG",
     dict(colours=("#2e8b57", "#1f6b41"), legend_xy=(300, 200), offset_db=1.0, db_range=(40, 80)), 70, None),
    ("second-light-blue-500-jpeg85", False, "test_trace_band_rules.py: test_second_read_with_the_wide_limit",
     dict(colours=("#6fb3e0", "#4f97c8"), legend_xy=(500, 285), db_range=(40, 80)), 85, None),
    ("second-red-700-jpeg50", False, "test_trace_band_rules.py: test_second_read_with_the_wide_limit",
     dict(colours=("#c0392b", "#962d22"), legend_xy=(300, 200), offset_db=4.0, target="solid", db_range=(40, 80)), 50,
     None),
    ("second-orange-1200-jpeg30", False, "test_trace_band_rules.py: test_second_read_with_the_wide_limit",
     dict(colours=("#e67e22", "#c96a15"), legend_xy=(500, 285), offset_db=4.0, target="dashed", db_range=(40, 80)), 30,
     None),
    ("loose-step-line-800-jpeg50", False, "test_trace_band_rules.py: test_reads_with_a_looser_limit (STEP_LINE)",
     dict(colours=("#2e8b57", "#1f6b41"), legend_xy=(200, 280), one_curve=True, target="solid", db_range=(40, 80)), 50,
     None),
    ("loose-ends-zone-500-jpeg50", False, "test_trace_band_rules.py: test_reads_with_a_looser_limit (ENDS_ZONE)",
     dict(colours=("#8a8a2a", "#6e6e1f"), legend_xy=(200, 280), offset_db=4.0, chan_fns="STEEP_END", clip_db=True,
          db_range=(40, 80)), 50, None),
    ("loose-text-runs-600-jpeg30", False, "test_trace_band_rules.py: test_reads_with_a_looser_limit (TEXT_RUNS)",
     dict(colours=("#c0392b", "#962d22"), legend_xy=(600, 120), target="solid", chan_fns="STEEP_END", clip_db=True,
          db_range=(40, 80)), 30, None),
    ("narrow-peak-500-jpeg85", False, "test_trace_band_rules.py: test_narrow_peak_and_words_on_a_channel",
     dict(colours=("#c0392b", "#962d22"), legend_xy=(120, 60), chan_fns="STEEP_END", clip_db=True, db_range=(40, 80)),
     85, None),
    ("words-orange-500", False, "test_trace_band_rules.py: test_narrow_peak_and_words_on_a_channel (orange)",
     dict(colours=("#e67e22", "#c96a15"), legend_xy=(600, 120), chan_fns="STEEP_END", clip_db=True, db_range=(40, 80)),
     None, None),
    ("words-olive-500-jpeg85", False, "test_trace_band_rules.py: test_narrow_peak_and_words_on_a_channel (olive)",
     dict(colours=("#8a8a2a", "#6e6e1f"), legend_xy=(600, 120), chan_fns="STEEP_END", clip_db=True, db_range=(40, 80)),
     85, None),
    ("gap-olive-500-jpeg50", False, "test_trace_band_rules.py: test_part_with_no_curve_where_the_curve_goes_on_evenly",
     dict(colours=("#8a8a2a", "#6e6e1f"), legend_xy=(300, 200), target="solid", db_range=(40, 80)), 50, None),
    ("gap-green-700-jpeg30", False, "test_trace_band_rules.py: test_part_with_no_curve_where_the_curve_goes_on_evenly",
     dict(colours=("#2e8b57", "#1f6b41"), legend_xy=(120, 60), offset_db=2.0, db_range=(40, 80)), 30, None),
    # test_trace_website.py: the checks of the curve and the hard cases of the band
    ("band-check-1000", False, "test_trace_website.py: test_band_check (-6.5 dB)", dict(offset_db=-6.5), None, None),
    ("band-check-1000-5", False, "test_trace_website.py: test_band_check (+5 dB)", dict(offset_db=5), None, None),
    ("channels-apart-1000", False, "test_trace_website.py: test_channels_apart", dict(offset_db=10), None, None),
    ("orange-1000-jpeg60", False, "test_trace_website.py: test_channel_cut_from_the_band", dict(colours=ORANGE), 60,
     None),
    ("channel-out-1000", False, "test_trace_website.py: test_channel_out_of_the_grid", dict(db_range=(50, 90)), None,
     None),
    ("edge-600-jpeg60", False, "test_trace_website.py: test_channel_out_of_the_grid (edge)",
     dict(db_range=(46, 76), db_step=2, offset_db=-3), 60, None),
    ("faded-1000", False, "test_trace_website.py: test_faded_ends (-3 dB)", dict(offset_db=-3), None, None),
    ("faded-axis-80-1000", False, "test_trace_website.py: test_faded_ends (20 to 100 dB)",
     dict(db_range=(20, 100), db_step=10, offset_db=3), None, None),
    ("legend-one-1000", False, "test_trace_website.py: test_legend_on_the_curve",
     dict(legend_xy=(650, 236), one_curve=True), None, None),
    ("legend-steep-700", False, "test_trace_website.py: test_legend_known_limit", dict(legend_xy=(680, 220)), None,
     None),
    ("light-colour-700-jpeg40", False, "test_trace_website.py: test_light_colour_known_limit",
     dict(colours=("#d9a05b", "#c08a45"), offset_db=1.5), 40, None),
    ("legend-words-600", False, "test_trace_website.py: test_legend_words_at_600_px", dict(legend_xy=(300, 212)),
     None, None),
    ("far-channel-900-jpeg50", False, "test_trace_website.py: test_channel_far_from_the_band",
     dict(colours=("#74a9f7", "#5c93e6"), offset_db=-5, db_range=(40, 70), db_step=5), 50, None),
    ("word-far-800-jpeg30", False, "test_trace_website.py: test_word_far_from_the_curve",
     dict(colours=("#a4b000", "#7d8700"), offset_db=1.5), 30, None),
    ("short-part-1000", False, "test_trace_website.py: test_short_part_between_gaps",
     dict(db_range=(50, 90), offset_db=3), None, None),
    ("lost-1600-jpeg30", False, "test_trace_website.py: test_lost_channel_look_alikes",
     dict(colours=("#74a9f7", "#5c93e6"), offset_db=-4), 30, None),
    ("lost-olive-900-jpeg85", False, "test_trace_website.py: test_lost_channel_look_alikes",
     dict(colours=("#a4b000", "#7d8700"), offset_db=4), 85, None),
    ("lost-text-1800-jpeg20", False, "test_trace_website.py: test_lost_channel_and_the_text_cut",
     dict(colours=("#00a8c6", "#0087a0"), offset_db=-3), 20, None),
    ("lost-text-1000-jpeg30", False, "test_trace_website.py: test_lost_channel_and_the_text_cut",
     dict(colours=ORANGE, offset_db=-2.5), 30, None),
    ("stretch-1000-jpeg60", False, "test_trace_website.py: test_one_channel_on_a_stretch",
     dict(colours=("#00a8c6", "#0087a0"), offset_db=3), 60, None),
    ("stretch-1000-jpeg40", False, "test_trace_website.py: test_one_channel_on_a_stretch",
     dict(colours=("#74a9f7", "#5c93e6"), offset_db=-3), 40, None),
    ("red-hue-1000", False, "test_trace_website.py: test_two_measurements (the hue rule)",
     dict(one_curve=True, extra="RED"), None, None),
    ("violet-line-1000", False, "test_trace_website.py: test_two_measurements (a second line)",
     dict(one_curve=True, extra="VIOLET"), None, None),
    ("near-colour-1000-jpeg60", False, "test_trace_website.py: test_two_measurements (a near colour)",
     dict(extra="NEAR"), 60, None),
    ("orange-1000", False, "test_trace_website.py: test_orange_curve_is_one_measurement", dict(colours=ORANGE), None,
     None),
]
# (record_auto_fixtures.py's look-alikes: the core ones, then those kept on this PC only)
AUTO_NAMES = ["w1000", "w1000-page", "w600-page", "w700-gray-page", "w1000-gray-page", "w700-pale-page",
              "w1000-pale-page", "w1000-no-ends", "w700-small-graph", "w1300-light-labels", "w1000-labels-on-lines",
              "w450", "w1000-db-60-72", "w1000-db-55-95", "w1000-jpeg60", "w600", "w600-jpeg60", "w1400",
              "w1400-jpeg60", "w1000-one-website", "w700-small-graph-16", "w1000-ten-times-high",
              "w1000-ten-times-low", "w1000-page-jpeg50", "w2400-jpeg85"]
# (test_trace_website.py: test_trace_curve_and_gaps_fail: the curve's pixels in columns from 700 Hz made the
# background's colour, on record_auto_fixtures.py's look-alike w1000)
ERASED = [("w1000-erased-12", "test_trace_website.py: test_trace_curve_and_gaps_fail (12 columns)", 12),
          ("w1000-erased-50", "test_trace_website.py: test_trace_curve_and_gaps_fail (50 columns)", 50)]


def text_of(a):
    """An array of numbers as one text: its numbers parted by commas (every digit), an empty place for NaN."""
    return ",".join(repr(float(v)) if math.isfinite(v) else "" for v in np.asarray(a, float))


def counts_text(a):
    """An array of whole numbers as one text: each run of one value as "value*count", parted by commas."""
    out = []
    for v in (int(x) for x in a):
        if out and out[-1][0] == v:
            out[-1][1] += 1
        else:
            out.append([v, 1])
    return ",".join(f"{v}*{n}" for v, n in out)


def runs_text(a):
    """The runs of places with a number: "a-b" (b not included), parted by commas."""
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


def band_of(b, whole):
    """band()'s result: its arrays of numbers whole, or each in short (digest)."""
    if b is None:
        return None
    out = {"x0": int(b["x0"]), "lw": float(b["lw"]), "cut": {k: int(v) for k, v in b["cut"].items()},
           "clip": [int(v) for v in b["clip"]], "pieces": int(b["pieces"]), "apart": float(b["apart"])}
    for k in FLOATS:
        out[k] = text_of(b[k]) if whole else digest(b[k])
    for k in INTS:
        out[k] = counts_text(b[k])
    return out


def mc_of(mc):
    return None if mc is None else {"colour": [float(v) for v in mc["colour"]], "share": float(mc["share"]),
                                    "hue": int(mc["hue"]), "second": float(mc["second"])}


def way_of(wide):
    if wide is None:
        return None
    loose = wide.get("loose")
    return {"beside": wide.get("beside"), "loose": [*next(iter(loose.items()))] if loose else None,
            "pale": list(wide["pale"]) if wide.get("pale") else None}


def word(w):
    return {k: w[k] if k == "text" else float(w[k]) for k in ("text", "x0", "y0", "x1", "y1")}


def mark(a):
    b = np.ascontiguousarray(a, np.uint8).tobytes()
    h, w = a.shape[:2]
    return {"width": int(w), "height": int(h), "crc32": zlib.crc32(b), "adler32": zlib.adler32(b)}


def read_steps(ta, wg, rgb, words, jpeg, whole):
    """auto_read of a picture with its true words (drawn_labels off), each read_once's steps kept."""
    names = ("read_once", "measurement_colour", "band", "out_parts", "height_steps", "straight_gap", "find_target")
    real = {n: getattr(ta, n) for n in names}
    reads, cur = [], {}

    def read_once(rgb_, ocr_words=None, jpeg_=False, name="Traced graph", want=None, wide=None):
        cur.clear()
        cur.update(way=way_of(wide), mc=None, px_db=None, band=None, out_parts=None, steps=None, gaps=[], targets=[])
        r = real["read_once"](rgb_, ocr_words, jpeg_, name, want, wide)
        reads.append((dict(cur), r))
        return r

    def measurement_colour(rgb_, plot, pale=None):
        cur["mc"] = real["measurement_colour"](rgb_, plot, pale)
        return cur["mc"]

    def band(rgb_, plot, bg, colour, px_db=None, beside=None, loose=None):
        cur["px_db"] = px_db
        cur["band"] = real["band"](rgb_, plot, bg, colour, px_db, beside, loose)
        return cur["band"]

    def out_parts(inside, touch, clip=()):
        cur["out_parts"] = real["out_parts"](inside, touch, clip)
        return cur["out_parts"]

    def height_steps(b, loose=None):
        cur["steps"] = real["height_steps"](b, loose)
        return cur["steps"]

    def straight_gap(ys, a, e, lw, px_db=None):
        ok = real["straight_gap"](ys, a, e, lw, px_db)
        cur["gaps"].append([int(a), int(e), bool(ok)])
        return ok

    def find_target(t, top, bot, lw, alone=False):
        tg = real["find_target"](t, top, bot, lw, alone)
        cur["targets"].append([bool(alone), None if tg is None else bool(tg["strong"])])
        return tg
    local = dict(read_once=read_once, measurement_colour=measurement_colour, band=band, out_parts=out_parts,
                 height_steps=height_steps, straight_gap=straight_gap, find_target=find_target)
    strip, drawn = ta.read_strip, ta.DRAWN
    try:
        for n in names:
            setattr(ta, n, local[n])
        ta.read_strip, ta.DRAWN = wg.truth_reader({"words": words}), None
        final = ta.auto_read(rgb, NO_WORDS, bool(jpeg), "Sample IEM")
    finally:
        for n in names:
            setattr(ta, n, real[n])
        ta.read_strip, ta.DRAWN = strip, drawn
    out = []
    for steps, r in reads:
        parts = steps["out_parts"]
        out.append({"way": steps["way"], "mc": mc_of(steps["mc"]), "px_db": steps["px_db"],
                    "band": band_of(steps["band"], whole and not out),
                    "out_parts": None if parts is None else [[[int(v) for v in q] for q in p] for p in parts],
                    "steps": None if steps["steps"] is None else [[int(x), k] for x, k in steps["steps"]],
                    "gaps": steps["gaps"], "targets": steps["targets"], "ok": bool(r.ok),
                    "checks": [[c.name, bool(c.ok), c.reason] for c in r.checks], "out_words": r.out_words,
                    "target_only": bool(r.target_only)})
    return {"reads": out, "result": next(k for k, (_s, r) in enumerate(reads) if r is final)}


def curves(wg):
    """The made-up curves the cases name (test_trace_steep_end.py's and test_trace_website.py's)."""
    left, right = wg.STEEP_END
    bass = lambda fn: lambda f: fn(f) - 40 / (1 + (f / 35) ** 2)
    dip = lambda fn: lambda f: fn(f) - 30 * math.exp(-math.log2(f / 1000) ** 2 / 0.02)
    fall = lambda fn: lambda f: fn(f) - 40 * max(0.0, math.log2(f / 7500))
    return {"STEEP_END": wg.STEEP_END, "BASS": (bass(left), bass(right)), "DIP": (dip(left), dip(right)),
            "FALL": (fall(left), fall(right)), "OUT_TOP": (lambda f: 120 - left(f), lambda f: 120 - right(f)),
            "RED": [(lambda f: wg._iem(f) + 5 if f < 1500 else -100, "#c0392b")],
            "VIOLET": [(lambda f: wg._iem(f) + 5, "#8e44ad")],
            "NEAR": [(lambda f: wg._iem(f) + 3 * math.sin(math.log2(f) * 0.5), "#5a48c0")]}


def size_of(name):
    """A case's grid width: the first number of 400 or more in its name."""
    return next(int(p) for p in name.split("-") if p.isdigit() and int(p) >= 400)


def from_auto(name):
    """A look-alike of record_auto_fixtures.py: (its record, the folder of its picture)."""
    import json
    for folder, file in (("auto", "auto.json"), ("local", "local.json")):
        path = os.path.join(FIXTURES, folder, file)
        if os.path.isfile(path):
            with open(path, encoding="utf-8") as fh:
                for c in json.load(fh)["cases"]:
                    if c["name"] == name:
                        return c, folder
    raise SystemExit(f"record_auto_fixtures.py's look-alike {name} is missing: record it first")


def picture(wg, folder, file, want_mark):
    from PySide6.QtGui import QImage
    rgb = wg.as_rgb(QImage(os.path.join(FIXTURES, folder, file)))
    if mark(rgb) != want_mark:
        raise SystemExit(f"{folder}\\{file} is not the picture its fixture recorded: nothing recorded")
    return rgb


def main():
    from fixtures_common import app_copy, from_copy, write_fixture
    from record_tracer_fixtures import save_png
    from record_tracer_pictures import qt_session
    # (the look-alikes are drawn in Consolas: Qt's offscreen platform has no fonts of its own, so it takes Windows'
    # folder, read only, as the tests do)
    os.environ["QT_QPA_FONTDIR"] = os.path.join(os.environ.get("WINDIR", r"C:\Windows"), "Fonts")
    qt_session()
    with app_copy() as app:
        from ui import trace_auto as ta
        from_copy(app, ta)
        from fixtures_common import _load
        import PySide6
        import scipy
        wg = _load("website_graph_of_python_final", os.path.join(app.source, "tests", "helpers", "website_graph.py"))
        made = curves(wg)
        core, local = [], []
        for name in AUTO_NAMES:
            c, folder = from_auto(name)
            rgb = picture(wg, folder, c["file"], c["mark"])
            words = c["truth"]["words"]
            got = read_steps(ta, wg, rgb, words, c["jpeg"], folder == "local")
            (core if folder == "auto" else local).append(
                {"name": name, "from": "record_auto_fixtures.py", "dir": folder, "file": c["file"], "mark": c["mark"],
                 "jpeg": c["jpeg"], "crop": None, "erase": None, "words": [word(w) for w in words], **got})
            print(name, "reads:", len(got["reads"]), flush=True)
        base, _folder = from_auto("w1000")
        for name, test, n in ERASED:
            img, truth = wg.website_graph(plot_w=1000)
            rgb = wg.as_rgb(img)
            if mark(rgb) != base["mark"]:
                raise SystemExit("the look-alike w1000 drawn here differs from its recorded picture: nothing recorded")
            cols = list(range(int(truth["x"](700)), int(truth["x"](700)) + n))
            for x in cols:  # (test_trace_website.py's _erase_curve: blue over red by 40 or more)
                p = rgb[:, x].astype(int)
                rgb[:, x][(p[:, 2] - p[:, 0]) >= 40] = CREAM
            got = read_steps(ta, wg, rgb, truth["words"], None, False)
            core.append({"name": name, "from": test, "dir": "auto", "file": base["file"], "mark": mark(rgb),
                         "jpeg": None, "crop": None, "erase": {"cols": cols, "colour": list(CREAM)},
                         "words": [word(w) for w in truth["words"]], **got})
            print(name, "reads:", len(got["reads"]), flush=True)
        for name, own, test, kw, jpeg, crop in CASES:
            kw = dict(kw)
            for k in ("chan_fns", "extra"):
                if isinstance(kw.get(k), str):
                    kw[k] = made[kw[k]]
            img, truth = wg.website_graph(plot_w=size_of(name), **kw)
            rgb = wg.as_rgb(img, jpeg)
            words = truth["words"]
            if crop:
                left, right = crop
                rgb = np.ascontiguousarray(rgb[:, left:rgb.shape[1] - right])
                words = [dict(q, x0=q["x0"] - left, x1=q["x1"] - left) for q in words]
            folder = "band" if own else "local"
            file = f"{name}.png" if own else f"band-{name}.png"
            os.makedirs(os.path.join(FIXTURES, folder), exist_ok=True)
            save_png(rgb, os.path.join(FIXTURES, folder, file))
            got = read_steps(ta, wg, rgb, words, jpeg, not own)
            (core if own else local).append(
                {"name": name, "from": test, "dir": folder, "file": file, "mark": mark(rgb), "jpeg": jpeg,
                 "crop": list(crop) if crop else None, "erase": None, "words": [word(q) for q in words], **got})
            print(name, rgb.shape, "reads:", len(got["reads"]), flush=True)
        about = {"pyside6": PySide6.__version__, "numpy": np.__version__, "scipy": scipy.__version__}
        write_fixture(os.path.join(OWN, "band.json"), {"about": about, "cases": core})
        write_fixture(os.path.join(LOCAL, "band-local.json"), {"about": about, "cases": local})


if __name__ == "__main__":
    main()
