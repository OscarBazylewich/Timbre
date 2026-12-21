# S9: the automatic read's drawn numbers, decided

Spike S9 of the move (plan 3.3). Measured 2026-12-20 on this PC: AMD Ryzen 9 7940HX (32 threads), Windows 11 Home
10.0.26300, with its font files arial.ttf (1,045,956 bytes, 2026-11-10), segoeui.ttf (960,076, 2026-10-13),
verdana.ttf (243,304, 2024-04-01) and tahoma.ttf (919,260, 2026-04-14). "1.7.17" is python-final's app (PySide6 and
Qt 6.11.2, NumPy 2.5.3, SciPy 1.18.1); "here" is fontdue 0.9.5 (with ttf-parser 0.25.1) and Rust 1.100.1.

What it is about: when Windows' text reader can't read a graph's dB labels (about 6 px high on a real page at 75 %
size it gave "EPZ" and "ss"), 1.7.17's automatic read draws the numbers the labels could be (-40 to 140 dB) in
Arial, Segoe UI, Verdana and Tahoma at several sizes and compares them with the picture (trace_auto.drawn_labels,
with trace_digits.number). Qt draws them. The new app has no Qt.

## The short answer

- **fontdue draws the numbers well enough: the new app draws them itself, from Windows' own font files. No digit
  arrays are shipped.** The fonts are read from %WINDIR%\Fonts, read only; nothing is copied into the project.
- Fed into 1.7.17's own automatic read in place of Qt's numbers (in a copy of python-final), fontdue's numbers give:
  - bench.py's 1,500 cases as they are: the same counts as Qt's (good 1,434, soft 13, wrong 0, lost 0, refused 53).
    The read never reaches the drawn numbers there: the true labels stand in for the text reader;
  - the same 1,500 cases with no dB label read, so that the drawn numbers read every dB axis: good 1,119 (Qt's
    numbers: 1,008), soft 16 (12), wrong 0 (0), lost 0 (0), refused 365 (480). Case by case, 120 cases Qt's numbers
    left refused now pass (116 good, 4 soft) and 5 good ones are refused; none went into "wrong";
  - DRAWN measured again: on the 49 real pages as JPEG 60 and at 75 % size (98 reads) the same axis as Qt's in 97
    of the 98 (in the 98th, the one truly wrong read, each drawing finds another wrong axis, far under DRAWN), and
    89 right axes pass DRAWN (Qt's numbers: 88) with no wrong one more; on the 1,500 look-alikes no wrong axis
    passes (Qt's: 1, which the dB range check then refused). DRAWN stays (0.5, 0.03).
- fontdue's numbers are not Qt's pixel for pixel: Qt's font engine hints (it snaps stems and bars to whole pixels at
  small sizes), fontdue doesn't. On the 5,920 numbers the read asks for on a graph up to about 4,200 px wide (37
  values, 4 fonts, 15 to 54 px) the likeness (the correlation the read itself uses) is 0.959 on average and 0.73 at
  the least. 1.7.17 as you run it (Qt's Windows platform) differs from the drawing DRAWN was measured with (Qt's
  offscreen platform) about as much: 0.965.
- Drawing is about nine times faster: 25 to 27 µs a number here, 225 to 234 µs in 1.7.17 (three runs each).
- As shipped data the numbers would take 7.2 MB (2.2 MB with zlib) for 15 to 54 px, the sizes for a graph up to
  about 4,200 px wide, and grow with the square of the size: 77 MB (12 MB with zlib) for 15 to 120 px.

## How it was measured

- **The drawer** (`src\lib.rs`): trace_digits.number's steps with fontdue. 1.7.17 draws the text in black on a white
  Grayscale8 picture `px × len + 8` wide and `2 × px` high, the baseline at row `int(1.5 × px)`, the pen from x = 4,
  and keeps `1 − gray / 255` cut to the rows and columns holding a value over 0.2. Here fontdue rasterizes each
  glyph (coverage 0 to 255) onto the same picture. Ways of placing the glyphs, the fonts' kerning and edge gammas
  were tried (next section).
- **1.7.17's numbers**: `measure.py` runs python-final's own `trace_digits.number` in a copy of python-final
  (`rust\tools\fixtures_common.py`) with Qt's offscreen platform and Windows' font folder, as bench.py, glyph.py and
  the tests do. `tests\fixtures\qt-digits.json` (91 KB) keeps 72 of them (6 texts, 4 fonts, 18, 24 and 33 px).
- **The read with fontdue's numbers**: `measure.py` starts `s9-digits serve` (a pipe: text, font and size in, the
  array out) and puts its arrays where trace_core.auto_read puts Qt's (`trace_auto.draw_number`), in the copy. All
  the rest is 1.7.17's own code, unchanged.
- **The bench**: bench.py (`.claude\notes\tracer-2026-12-15`, on this PC only) with its 1,500 seeded look-alikes
  (python-final's `tests\helpers\website_graph.py`) and its grades: good (every check passed, each point within
  0.5 dB of the truth), soft (passed, 0.5 to 1 dB off), wrong (passed, over 1 dB off), lost (passed as a target
  line, the measurement not seen), refused (a check failed). Two ways: as bench.py is (the true words of every label
  stand in for the text reader), and with the dB labels' words left out (only the frequency labels are read), as
  `tests\tracer\test_trace_real_page.py` does to try drawn_labels. Each drawn_labels call is also measured with no
  limits (its best axis, score and lead, right or wrong against the truth), then held to DRAWN.
- **The real pages**: glyph.py's measurement on `reports\tracer-2026-12-15\real` (49 pictures of 11 squig.link
  websites, on this PC only, read only): the true axis read by Windows' text reader on each PNG, then drawn_labels
  with no limits on the page as JPEG 60 and at 75 % size, with each drawing. "Right": within 0.6 dB of the true axis
  at every grid line.

Commands (PY is the main folder's `.venv\Scripts\python.exe -X utf8`; first `cargo build --release` here):
`PY measure.py record` (3 s), `PY measure.py compare OUT` (25 s), `PY measure.py real OUT` (2.5 min, 6 processes),
`PY measure.py bench OUT rust all 1500 12` (2.5 min; 1,500 cases, 12 processes: 8 when left out),
`PY measure.py bench OUT rust hz 1500 12` (33 min, the PC busy). `cargo test` here: 3 tests, 11 checks, 0.3 s.

## What was tried: placing the glyphs

Each look against Qt's array of all 5,920 numbers. Likeness: the largest correlation of the two arrays with one
moved up to 2 px each way. "Same size": the same height and width.

| Look | Likeness: mean | lowest 1 % | lowest | Same size | Height here − Qt | Width here − Qt |
|---|---|---|---|---|---|---|
| exact advances, the glyph at the nearest pixel | 0.941 | 0.731 | 0.414 | 786 | −1 to 2 | −2 to 5 |
| exact advances, the glyph moved by the fraction | 0.939 | 0.757 | 0.413 | 725 | −1 to 2 | −2 to 5 |
| whole-pixel advances | 0.956 | 0.761 | 0.526 | 896 | −1 to 2 | −2 to 4 |
| exact advances, kerned | 0.945 | 0.775 | 0.703 | 786 | −1 to 2 | −2 to 2 |
| the fraction, kerned | 0.942 | 0.813 | 0.683 | 725 | −1 to 2 | −2 to 2 |
| **whole-pixel advances, kerned (chosen)** | **0.959** | **0.865** | **0.734** | **900** | **−1 to 2** | **−2 to 1** |

- Qt rounds each advance to whole pixels (its font engine hints) and kerns. Of the four fonts only Arial has a pair
  among these characters: "11", 152 of 2,048 units closer (1.3 px at 18 px). Without it Arial's "110" was 5 px too
  wide at 35 px.
- Darker or lighter edges (gamma 1.4 and 0.7) are less like Qt's than none (the test checks it on the 72).
- fontdue prepares its outlines for 40 px (FontSettings' scale; it says larger glyphs "look worse"). Prepared for 60
  or 200 px the chosen look is 0.959 alike on average too, and 0.964 at 41 to 54 px either way: the default stays.
- By size, the chosen look: 0.947 at 15 to 20 px, 0.959 at 21 to 30, 0.961 at 31 to 40, 0.964 at 41 to 54. The
  difference is the hinting: at 35 px Arial's "110" is 0.994 alike; at 18 px Qt snaps the stems, and Verdana's minus
  to a sharp bar 2 rows high, where fontdue spreads them over a row more. Heights here are often a row more (the
  round digits' overshoot).
- 1.7.17 as you run it draws through Qt's Windows platform, not the offscreen one: on the 72 recorded numbers its
  arrays are 0.965 alike to the offscreen ones (none identical), and fontdue's 0.929 alike to them.

## The numbers

### The bench (1,500 cases)

| Run | good | soft | wrong | lost | refused | drawn_labels asked | right best axis | of them pass DRAWN | wrong best axis | of them pass |
|---|---|---|---|---|---|---|---|---|---|---|
| as bench.py is, Qt's numbers | 1,434 | 13 | 0 | 0 | 53 | in 0 cases | | | | |
| as bench.py is, fontdue's | 1,434 | 13 | 0 | 0 | 53 | in 0 cases | | | | |
| no dB label read, Qt's numbers | 1,008 | 12 | 0 | 0 | 480 | in 1,500 | 1,187 | 1,030 | 308 | 1 |
| no dB label read, fontdue's | 1,119 | 16 | 0 | 0 | 365 | in 1,500 | 1,324 | 1,149 | 171 | 0 |

- bench.py as it is gives the counts of its own record (`.claude\notes\tracer-2026-12-15\results.md`, 2026-12-16)
  with either drawing: there the read never asks.
- No dB label read, case by case from Qt's numbers to fontdue's: 116 refused to good, 4 refused to soft, 5 good to
  refused; nothing else changed grade, and nothing went into "wrong".
  - The 4 soft ones: 3 are just as soft with every label read (the curve's own error, 0.55 to 0.99 dB); the 4th
    (a target line alone, 500 px, JPEG 70) has its worst point at 22 Hz beside the dB labels (0.53 dB; 0.05 dB
    with every label read): the read keeps points off the labels' boxes, and a drawn box is not the true word's.
  - The 5 refused: right axes of 600 px pictures just under a limit with fontdue's numbers (two with a score of
    0.48, four with a lead of 0.018 to 0.030, one of them under both; with Qt's numbers scores 0.50 to 0.58 and
    leads 0.034 to 0.071).
  - Of the 1,015 cases both pass, 987 give the same points. The other 28 have the same axis (the same dB at every
    row) but other labels' boxes, so a few points beside the labels are kept or dropped (in 5 of them the best label
    set is the other half of the labels, every second line); all 28 are still good.
- The one wrong axis that passed with Qt's numbers (800 px, JPEG 30, score 0.56, lead 0.036) was refused by
  axes_db_range ("Detected dB range is -10 to 30 dB").
- DRAWN's room on the look-alikes (their labels are in Consolas with slashed zeros, none of the four fonts): with
  fontdue's numbers the highest lead of a wrong axis scoring 0.5 or more is 0.029 (Qt's: 0.036), the highest score
  of a wrong axis leading by 0.03 or more is 0.42 (Qt's: 0.56). A lead limit of 0.025 would take 2 wrong axes.

### The real pages: DRAWN measured again (98 reads)

| Drawing | right best axis | of them pass DRAWN | wrong best axis | of them pass | no axis | the truly wrong one: score, lead | lowest lead of a right one that passes the score |
|---|---|---|---|---|---|---|---|
| Qt offscreen (as DRAWN was measured) | 91 | 88 | 3 | 2 | 4 | 0.352, 0.001 | 0.020 |
| Qt's Windows platform (1.7.17 as you run it) | 91 | 90 | 3 | 2 | 4 | 0.370, 0.015 | 0.032 |
| fontdue | 91 | 89 | 3 | 2 | 4 | 0.343, 0.008 | 0.026 |

- All three find the same axis, right or wrong, in 97 of the 98 reads (the 98th: jaytiss-2 at 75 %, below);
  fontdue's scores are −0.06 to +0.13 from Qt offscreen's (0.000 on average).
- Of the 3 wrong, 2 are right labels on grid rows the JPEG moved (audioamigo-3 and u-audioamigo-0 as JPEG 60: the
  labels 75, 65, 55 are right, the rows found are 3.7 and 7.3 px off the PNG's), in all three drawings; 1 is truly
  wrong (jaytiss-2 at 75 %): there each drawing finds a different wrong axis (its top grid line 30 dB with Qt
  offscreen, 25 with fontdue, 35 with Qt's Windows platform, 5 dB a line), all far under both limits (scores 0.34
  to 0.37), so nothing in the choice changes.
- The reads that pass with one drawing and not another, all right axes near the lead's limit: jaytiss-1 as JPEG 60
  (lead offscreen 0.027, Windows 0.032, fontdue 0.059), u-audioamigo-1 at 75 % (0.020, 0.035, 0.085) and
  v-bakkwatan-0 at 75 % (0.041, 0.058, 0.026).

### Time

- One number: 25 to 27 µs here (the 5,920 in 0.15 s, release build), 225 to 234 µs in 1.7.17 (1.33 to 1.39 s).
  drawn_labels draws up to about 1,600 numbers (37 values, 4 fonts, 11 sizes): 40 ms here, 0.37 s in 1.7.17.
- The rest of drawn_labels (1.7.17's NumPy and SciPy FFT) is most of its time: 0.05 to 17 s a read of a real page
  with either drawing (6 at once, the PC busy).

## The choice

fontdue, with the chosen look (`Look::CHOSEN`: whole-pixel advances and the font's kerning pairs). Plan 3.3's
criterion holds: bench.py's counts don't get worse and "wrong" stays 0, also when the drawn numbers read every dB
axis; and DRAWN, measured again with fontdue's numbers, takes as many right axes as before and no wrong one more.
DRAWN stays (0.5, 0.03): the lead limit has little room on the look-alikes (a wrong axis at 0.029), and a lower
score limit would only be tuning beyond this spike.

## Where it can't hold

- **A font Windows doesn't have**: Windows 10 and 11 have all four (from memory: GitHub's windows-latest is checked
  by R22). A font that is missing or can't be read is left out; with none, drawn_labels gives nothing and the text
  reader's result stands. 1.7.17's Qt would draw another font in its place (from memory, not tried).
- **Another version of a font**: Windows updates fonts now and then (arial.ttf here: 2026-11-10). A new version may
  move a pixel; the checks compare by likeness, never byte for byte.
- **Small sizes**: fontdue has no hinting, so its numbers are least like Qt's at 15 to 20 px; neither the bench nor
  the real pages show that it matters to the read.
- **A graph wider than about 4,200 px**: drawn_labels then asks for sizes over 54 px (86 to 96 px at 8,000 px). The
  widest pictures measured are 2,400 px (the bench) and 2,560 px (the real pages), so these sizes were not compared
  with Qt's; rule 6 has R22 draw a few of them.
- **The labels' boxes**: drawn_labels gives each label's box from the drawn number's size and place; the read keeps
  curve points off those boxes, so a pixel's difference in a box can keep or drop a point beside a label (28 of
  1,015 look-alikes, all still good; one target line alone 0.53 dB off at 22 Hz).

## Rules for R22

1. **Where**: `src\lib.rs`'s `Drawer` and `number` move into rust\tracer (into `auto\labels.rs`, R22's own file, or a
   `digits.rs` beside it if the main session agrees), with fontdue 0.9.5 as plan 1.3 lists it.
2. **The fonts**: DRAWN_FONTS' four files (`FONTS`: arial.ttf, segoeui.ttf, verdana.ttf, tahoma.ttf) from Windows'
   font folder, read once per run of the app when the first drawn number is needed (most reads never need one),
   read only; never copied into the project, the installer or a cache. A missing or unreadable font is left out;
   with none left, drawn_labels gives None. rust\tracer is given the folder (`Drawer::from_folder` takes it) and
   never finds it itself: only base's places.rs, testkit's session.rs and winsys may read WINDIR (the rules crate's
   folder_variables_read_only_by_places), and only winsys may ask Windows for a known folder
   (known_folders_and_apo_s_key_only_in_winsys). So a shared change comes first, the main session's: a new place in
   base::places (%WINDIR%\Fonts), or Windows' Fonts folder from winsys, handed to the tracer through studio. The
   spike's `windows_fonts` (in `src\main.rs` and the tests) stands in for it and does not move;
   `tests\against_qt.rs` checks that `src\lib.rs` passes both rules. R22's tests draw from the real folder too
   (read only; folder_variables_read_only_by_places scans src only), so that rule 9's skip comes only from a font
   Windows lacks.
3. **The look** (`Look::CHOSEN`): the picture `px × len + 8` by `2 × px`, the baseline at `floor(1.5 × px)`, the pen
   from 4; each glyph at `round(pen) + xmin`, its top at `baseline − (ymin + height)`; the pen moves by
   `round(advance)` plus the kerning pair (fontdue's `horizontal_kern`); each glyph darkens what is there (paper ×
   (1 − coverage)); the gray kept as whole levels; the array is `1 − gray / 255` (f32), cut to the rows and columns
   holding a value over 0.2 (ink 52 of 255 or more). No gamma, no fractional placing, fontdue's default
   FontSettings: `Pen`, `gamma` and `prepared_for` were for the measurement only.
4. **DRAWN** stays (0.5, 0.03), DRAWN_ONE_LOOK true, DRAWN_FONTS as they are: measured again here with fontdue.
5. **Draw each number once**: drawn_labels asks for the same (text, font, px) on every read of a picture (auto_read
   reads up to 10 times); keep the drawn numbers for the run (they never change).
6. **Tests**: `tests\against_qt.rs`'s checks move into rust\tracer's tests with `qt-digits.json` (taken over, or
   recorded again by R22's recorder): each recorded number of 1.7.17 like fontdue's (0.73 or more), 0.95 or more on
   average, the sizes as measured, Arial's "11" kerned, every number drawn and cut (15 to 54 px, and a few of the
   larger sizes a graph wider than about 4,200 px asks for). "a drawn number is cut to its ink, and three digits are
   wider than two" is test_trace_real_page.py's check: its name stays. The check on `src\lib.rs` stays here: in
   rust\tracer the rules crate checks the same.
7. **R22's fixtures of drawn_labels**: record Python's drawn_labels with fontdue's numbers put in (as `measure.py`'s
   `Rust` class does over `s9-digits serve`), so the fixtures check the port of drawn_labels itself (scores to
   1e-6) apart from the drawing, which rule 6 checks.
8. **R24's bench test**: bench.py as it is never reaches drawn_labels; add its "no dB label read" way (`measure.py
   bench OUT rust hz`), with these counts as the floor: good 1,119 or more, wrong 0, refused 365 or fewer.
9. **GitHub**: the drawn-number tests need the four fonts; where one is missing they skip, saying which.
