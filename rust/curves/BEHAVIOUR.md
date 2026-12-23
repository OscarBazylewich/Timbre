# What the curves library does

How Timbre turns measurement and target files into the curves a fit uses, as the app has always done it.
The library is written from this description and checked against the app's own results (tests/fixtures, made by
`rust/tools/record_curve_fixtures.py`). Each value must agree within 0.001 dB.

## 1. A file's bytes to text (`text::decode`, `text::read_curve_file`)

- Over 20,000,000 bytes: refused (not a curve file).
- Starts with FF FE or FE FF: UTF-16 little or big endian after those two bytes.
- Else, when the first 512 bytes (at least 8 of them) are more than a quarter zero bytes: UTF-16 without a mark,
  little endian when the zeros at odd positions are at least as many as at even positions.
- Else UTF-8 (one leading byte-order mark dropped); if the bytes aren't valid UTF-8: Windows-1252.
- Bad UTF-16 units, an odd last byte and Windows-1252's five unused bytes become U+FFFD.

## 2. Decimal commas (`text::fix_decimal_commas`)

Zero characters are removed. A line is a *data line* when, after optional white space and a sign, it starts with a
digit or a point and a digit. When at least half the data lines look like "20,5;85,3" (digits, comma, digits,
then a semicolon, tab or space, then a number), every comma between two digits on a data line becomes a point.
When that, or any data line has a semicolon, semicolons on data lines become tabs. Other lines stay as they are.
"White space" and "digit" here are Python's Unicode-wide classes (`char_tables.rs`).

## 3. Rows (`text::rows`)

The text is cut at every CR and every LF. Each line is trimmed of white space (here the browser's set: the Unicode
space separators, tab, vertical tab, form feed, the line breaks and U+FEFF). Empty lines and lines starting with
`*` are skipped. A line's fields are separated by runs of white space and commas; the first two fields are read as
numbers the way a browser's parseFloat reads them (the longest leading number: sign, digits, point, exponent, or
"Infinity"; nothing readable is not a number). A line counts when both are numbers. Infinity counts.

`count_points` is the number of different frequencies above 0 among the rows (the app asks for 32).

## 4. The frequency grid and resampling (`grid`)

The grid starts at 20 Hz and each point is the last one times 2^(1/48), until a point reaches 20 kHz (480
points, the last about 20.2 kHz).

A file's rows (in file order, not sorted) are read onto the grid with one cursor that only moves forward: for a
grid frequency below the first row's frequency, while the cursor is still on the first row, the first value; where
the frequency lies between the cursor's row and the next (from the first included, to the second not), the straight
line between them; else the cursor moves on. Past the last pair: the last row's value. One row: its value
everywhere. No rows: the file is refused.

## 5. Filters (`filters`)

Peak, low shelf and high shelf biquads from the Audio EQ Cookbook (R. Bristow-Johnson), divided by a0. Before the
formulas: frequency over sample rate held to 1e-6..1, Q to 1e-4..1000, gain to -40..40 dB. A filter whose
frequency, gain or Q is 0 or not a number does nothing, and so does a type other than PK, LSQ or HSQ. A sample rate
of 0 means 48 kHz.

The response in dB at a frequency f, with w = 2 pi f / rate and p = 4 sin^2(w/2), is
10 log10((b0+b1+b2)^2 + (b0 b2 p - (b1 (b0+b2) + 4 b0 b2)) p) minus the same with the a coefficients. Several
filters add their dB in order.

## 6. Target adjustments (`adjust`)

Five filters on the target: a low shelf (bass), a peak (ear gain), a high shelf (treble), a high shelf with Q 0.4
(half-tilt) and a high shelf (air), each with its own frequency, Q and gain; then tilt dB per octave times
log2(f) is added at each frequency.

## 7. Smoothing (`smooth`), used only to find a curve's level

A cubic smoothing spline over ln(f) (Reinsch's method): with h the steps between points, R the tridiagonal matrix
with (h_i + h_i+1)/3 on its diagonal and h_i+1/6 beside it, Q's columns the second differences
(1/h_i, -(1/h_i + 1/h_i+1), 1/h_i+1), and D the diagonal of point weights, solve (R + Q' D^2 Q) c = Q' y and the
smoothed curve is y - D^2 Q c. The weight of point i (of n) is s (1/80)^((i/n)^2), with s = level x 0.1 x scale.
Level 0: no smoothing.

## 8. Level (`level`)

Curves are averaged as sound pressure: the mean of 10^(dB/20) over the values that are numbers, back to dB, never
below 20 log10 of the smallest double step (2.2e-16). No values: not a number.

- "Hz~" (the app's): every smoothed channel's values from the grid point at f/4 to the one at f*4 (the first grid
  point above each, within the grid's first 479), averaged together; the offset is 60 dB minus that.
- "Hz": the same at the single grid point above f.
- "dB" (by loudness; the app itself never asks for it): the smoothed channels' pressure average (one channel: that
  channel) is given the total loudness of `norm_db` phon. For each grid frequency f the ISO 226 table (2023 or
  2003, `phon_table`) gives a_f, L_U and T_f, read off between its two neighbouring rows on a log-frequency line
  (a row cursor that moves on by one row each time f reaches the next row's frequency; outside the table, the end
  row). Then m = a_f (log10 4 - 10 + L_U/10), k = 0.005076 / 10^m - 10^(a_f T_f/10), and a weight
  c = 10^(9.4 + 4m) / (number of grid points). The free-field correction is the table value at
  floor(0.5 + 48 log2(f / 19.4806)), held to 0..479. With I = e^((ln 10/10)(dB + offset - correction)), the
  loudness sum is the sum of c (k + I^a_f)^4; Newton's method on ln(sum) = phon x ln 10/10 from offset 0, stopping
  after the first step of 0.01 dB or less; a step that isn't a number ends it with that, and none in 1000 steps
  gives not a number (the app's engine has no such limit; no real curve takes more than about 15). A curve that
  isn't on the grid has no loudness level here. The tables (src/loudness_tables.rs) are numbers copied from the
  app's current engine, with its offsets already taken off (13 dB from the 2023 free-field table, 7 dB from the
  2003 one): the one thing the library takes from it (the user allowed it, 2026-12-18). A table name other than
  "ISO 226:2003" means the 2023 table.

## 9. The curves for a fit (`load_curves`) and a preview (`preview_curve`)

Each measurement file and the target are read onto the grid; the target gets its adjustments. Each one's offset
comes from its smoothed channels. The measurement curve is the pressure average of the channels each shifted by the
measurement's offset (one channel: that channel shifted, not clamped); the target is the adjusted target shifted by
its offset. No measurement files, or a file with no rows: refused. A measurement or target value that isn't a finite
number afterwards: refused as invalid measurement or target data (the app's own check). A preview is the same for
one device's files, without a target and without that check.

## 10. GraphicEQ text (`graphic_eq_text`)

The filters' response on 963 frequencies 20 x 1.0072^i is averaged into the bands floor(20 x 1.0563^i) (127 tries,
duplicates once, sorted): each band takes the fine frequencies from where the band before it stopped (the first
band from 20 Hz) up to, not including, the geometric middle between it and the next band (the last band up to
20 kHz). A band with no fine frequency is not a number. The highest band is moved to 0 dB. Written "GraphicEQ: f g; f g; ..." with f to whole Hz and g to one
decimal, rounded the way a browser's toFixed does (exact value, a tie away from zero, -0 as 0).
