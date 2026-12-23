//! The Tracer's state and its axes (ui\trace_core.py's Tracer and the functions of its frequency axis and
//! calibration): one picture and what is traced on it. Everything is in picture pixels, x a column, y a row; a trace
//! is a number per column, NaN where there is none.
//!
//! What a new picture gets here: its background colour and every pixel's colour distance from it, the grid lines (rows
//! and columns mostly drawn), the plot's frame from the outer lines, the frequency of each vertical grid line (its
//! log pattern: 2, 3 … 9 a decade, or 1-2-5 and the like, the power of ten nearest 20 Hz to 20 kHz), the red lines
//! on the top and bottom grid lines and the blue ones on the first and last grid line of known frequency. Then the
//! calibration: pixels to Hz (log) and dB between the four lines, piece by piece along every known grid line when
//! "Follow all grid lines" is ticked; a line dragged snaps onto a grid line within 8 screen pixels, one moved with an
//! arrow key doesn't.
//!
//! JavaScript's rounding is kept where AutoEQ Local's tracer used it (`js_round`: floor(v + 0.5);
//! `round_3_digits`: toPrecision(3)), so the values match 1.7.17's to the last digit.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::Arc;

use base::text_reader::Word;
use base::words;
use eqset::py::{float_of, fmt_g};

use crate::picture::Rgb;
use crate::values::{Auto, Values, hz_allowed};

/// How far from the background colour a pixel must be to count as drawn.
pub const INK: u32 = 60;
/// Pale grid lines that run unbroken across most of the picture count too: this far from the background.
pub const FAINT: u32 = 16;
/// The curves' names in the order they come (Add a curve gives the first free one), then numbers.
pub const LABELS: [&str; 6] = ["L", "R", "L2", "R2", "L3", "R3"];
/// Trace automatically stops at this many curves.
pub const MAX_CURVES: usize = LABELS.len();
/// The name of a picture that has none (a pasted one).
pub const NO_NAME: &str = "Traced graph";
/// The grid's note when a frequency comes out beyond what the blue lines' boxes take: the picture is most likely a
/// whole web page, whose menus and buttons were taken for grid lines.
pub const CANT_READ_AXES: &str =
    "Couldn't read the axes. Crop the image to the graph and its labels, or enter the values manually.";
/// The round values of grid lines within a decade (NICE is their log10).
const NICE_VALUES: [f64; 13] = [1.0, 1.2, 1.5, 2.0, 2.5, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];

/// A grid line: the rows (or columns) a..=b drawn, its middle `pos`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub pos: f64,
    pub a: i64,
    pub b: i64,
}

/// A vertical grid line whose frequency is known: its column p and its Hz v.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridLine {
    pub p: f64,
    pub v: f64,
}

/// The plot's frame: its first and last column and row inside the outer grid lines (the whole picture when they
/// aren't found).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub x0: i64,
    pub x1: i64,
    pub y0: i64,
    pub y1: i64,
}

/// The four calibration lines: the red ones at rows y1 (top) and y2 (bottom), the blue ones at columns x1 (left) and
/// x2 (right), in picture pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cal {
    pub y1: f64,
    pub y2: f64,
    pub x1: f64,
    pub x2: f64,
}

/// One of the four calibration lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CalLine {
    Y1,
    Y2,
    X1,
    X2,
}

/// An arrow key, for the selected calibration line (Tracer::arrow_key).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrow {
    Up,
    Down,
    Left,
    Right,
}

/// Values typed by hand (`typed`) and lines dragged or moved with the arrow keys (`moved`): d for the red lines' dB, f
/// for the blue lines' Hz. A label read doesn't write over them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Marks {
    pub d: bool,
    pub f: bool,
}

/// A curve: its name, the colour it was traced in, its row per column (NaN: none), and the automatic read's marks:
/// `target`, the target line it found; `website_line`, a curve that was that line (said when the user changes it).
#[derive(Clone, Debug, PartialEq)]
pub struct Curve {
    pub label: String,
    pub colour: Option<[u8; 3]>,
    pub ys: Vec<f64>,
    pub target: bool,
    pub website_line: bool,
}

impl Curve {
    /// Whether the curve has a traced column.
    pub fn has_data(&self) -> bool {
        self.ys.iter().any(|y| y.is_finite())
    }
}

/// The curves at one moment, for Undo and Redo.
#[derive(Clone, Debug, PartialEq)]
pub struct Snapshot {
    pub cur: usize,
    pub curves: Vec<Curve>,
}

/// What a later step works out once per picture and frame and keeps for its next call (Trace's colour matches): any
/// type, one of each, emptied with each new picture, each Find axes again and each picture taken from another
/// tracer. A copy of the tracer starts with it empty.
#[derive(Default)]
pub struct Cache(HashMap<TypeId, Box<dyn Any + Send + Sync>>);

impl Cache {
    /// The kept value of this type, made at the first ask.
    pub fn get<T: Any + Send + Sync + Default>(&mut self) -> &mut T {
        self.0
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Box::new(T::default()))
            .downcast_mut::<T>()
            .expect("a kept value of its own type")
    }

    pub fn clear(&mut self) {
        self.0.clear();
    }
}

impl Clone for Cache {
    fn clone(&self) -> Self {
        Cache::default()
    }
}

impl std::fmt::Debug for Cache {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Cache({} kept)", self.0.len())
    }
}

/// One picture and what is traced on it (trace_core.Tracer). The window shows it and passes clicks in; tests drive it
/// directly.
#[derive(Clone, Debug)]
pub struct Tracer {
    /// The automatic settings (`ta`): on or off, the user's own values, how each default was set.
    pub ta: Auto,
    /// The values of the boxes (`v`).
    pub v: Values,
    /// The picture, at most MAX_PIXELS (None: no picture).
    pub px: Option<Arc<Rgb>>,
    pub width: usize,
    pub height: usize,
    pub h_lines: Vec<Line>,
    pub v_lines: Vec<Line>,
    pub grid_x: Vec<GridLine>,
    /// The plot's frame (`box`).
    pub frame: Option<Frame>,
    /// The axis labels read, as the green boxes show them.
    pub label_words: Vec<Word>,
    /// The picture's name, as the traced file's first line has it.
    pub src_name: String,
    pub curves: Vec<Curve>,
    /// The selected curve.
    pub cur: usize,
    pub undo_stack: Vec<Snapshot>,
    pub redo_stack: Vec<Snapshot>,
    pub cal: Cal,
    /// The background colour.
    pub bg: [u8; 3],
    /// Each pixel's squared colour distance from the background, rows top first (`dbg`).
    pub dbg: Option<Arc<Vec<u32>>>,
    /// 1 Axes' gray note.
    pub axis_note: String,
    /// The grid's note, which each label read's note starts from.
    pub detect_note: String,
    /// What later steps keep per picture (`_match`).
    pub cache: Cache,
    pub typed: Marks,
    pub moved: Marks,
    /// A label read whose token is no longer this one is dropped (a new picture, or another read, came meanwhile).
    pub label_token: u64,
}

impl Default for Tracer {
    fn default() -> Self {
        Self::new()
    }
}

impl Tracer {
    pub fn new() -> Tracer {
        Tracer {
            ta: Auto::default(),
            v: Values::default(),
            px: None,
            width: 0,
            height: 0,
            h_lines: Vec::new(),
            v_lines: Vec::new(),
            grid_x: Vec::new(),
            frame: None,
            label_words: Vec::new(),
            src_name: String::new(),
            curves: Vec::new(),
            cur: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            cal: Cal { y1: 0.0, y2: 0.0, x1: 0.0, x2: 0.0 },
            bg: [255, 255, 255],
            dbg: None,
            axis_note: String::new(),
            detect_note: String::new(),
            cache: Cache::default(),
            typed: Marks::default(),
            moved: Marks::default(),
            label_token: 1,
        }
    }

    // ---------------------------------------------------------------- the picture

    /// No picture: what describes the picture goes; the values and the automatic settings stay. The typed values and
    /// the moved lines were for the picture before: they go with it, and a label read still running is dropped.
    pub fn unload(&mut self) {
        self.px = None;
        (self.width, self.height) = (0, 0);
        (self.h_lines, self.v_lines, self.grid_x, self.frame) = (Vec::new(), Vec::new(), Vec::new(), None);
        self.label_words = Vec::new();
        self.src_name = String::new();
        (self.curves, self.cur) = (Vec::new(), 0);
        (self.undo_stack, self.redo_stack) = (Vec::new(), Vec::new());
        self.cal = Cal { y1: 0.0, y2: 0.0, x1: 0.0, x2: 0.0 };
        self.bg = [255, 255, 255];
        self.dbg = None;
        // (detect() sets them; take() copies them, also from a tracer with no picture)
        (self.axis_note, self.detect_note) = (String::new(), String::new());
        self.cache.clear();
        (self.typed, self.moved) = (Marks::default(), Marks::default());
        self.label_token += 1;
    }

    /// Remove image, once the user said yes (the window's remove_image): the picture and its curves go, with the axis
    /// values, the name and how each default was set; the user's own values stay theirs, and Dashed or dotted line goes
    /// back off unless it is the user's.
    pub fn remove_picture(&mut self) {
        self.unload();
        (self.v.d1, self.v.d2, self.v.f1, self.v.f2, self.v.name) = Default::default();
        (self.ta.notes, self.ta.auto, self.ta.dashed_found) = Default::default();
        if self.ta.enabled && !self.is_your_value(crate::values::Setting::Dashed) {
            self.v.dashed = false;
        }
    }

    pub fn has_image(&self) -> bool {
        self.px.is_some()
    }

    /// The selected curve's rows (None: no curve).
    pub fn ys(&self) -> Option<&Vec<f64>> {
        self.curves.get(self.cur).map(|c| &c.ys)
    }

    /// A picture (already scaled to MAX_PIXELS at most), with its name and JPEG mark: the grid found, the colour
    /// noise measured, the automatic settings fitted. Returns the axis note.
    pub fn load(&mut self, rgb: Arc<Rgb>, name: &str, jpeg: bool) -> String {
        self.unload();
        (self.width, self.height) = (rgb.width, rgb.height);
        self.px = Some(rgb);
        // (no format character: a right-to-left override in a file's name showed it, and the traced file's first
        // line, in reverse)
        let clean: String = name.chars().filter(|&c| !words::is_format(c)).collect();
        let clean = words::strip(&clean);
        self.src_name = if clean.is_empty() { NO_NAME.to_owned() } else { clean.to_owned() };
        self.v.name = self.src_name.clone();
        self.ta.jpeg = jpeg;
        self.ta.notes = Default::default();
        self.ta.dashed_found = false;
        self.ta.manual.clear();
        self.curves = vec![self.new_curve(0)];
        self.cur = 0;
        let note = self.detect();
        self.ta.noise = self.colour_noise();
        if self.ta.enabled {
            self.v.dashed = false;
        }
        self.fit_settings();
        note
    }

    /// The slow part of a load, made off the window's thread (trace_window.prepared): a new tracer with this one's
    /// values and automatic settings, which loaded the picture. The window's tracer then takes it (`take`).
    pub fn prepared(&self, rgb: Arc<Rgb>, name: &str, jpeg: bool) -> Tracer {
        let mut t = Tracer { v: self.v.clone(), ta: self.ta.clone(), ..Tracer::new() };
        t.load(rgb, name, jpeg);
        t
    }

    /// The state of another tracer (the automatic read's result, or a picture that it loaded) taken on the window's
    /// thread: the picture, its axes and curves are copied, the user's selections stay, Undo and Redo start again.
    /// The caller then shows the new picture (the automatic read's is a crop), its name and the values.
    pub fn take(&mut self, other: Tracer) {
        // (every part of the state, by name: a new one can't be left out of what take() does)
        let Tracer {
            ta,
            v,
            px,
            width,
            height,
            h_lines,
            v_lines,
            grid_x,
            frame,
            label_words,
            src_name,
            curves,
            cur,
            undo_stack: _,
            redo_stack: _,
            cal,
            bg,
            dbg,
            axis_note,
            detect_note,
            cache: _,
            typed: _,
            moved: _,
            label_token: _,
        } = other;
        // copied: what describes the picture and what was read from it
        (self.px, self.width, self.height) = (px, width, height);
        (self.h_lines, self.v_lines, self.grid_x, self.frame) = (h_lines, v_lines, grid_x, frame);
        (self.label_words, self.src_name, self.curves, self.cur) = (label_words, src_name, curves, cur);
        (self.cal, self.bg, self.dbg, self.axis_note, self.detect_note) = (cal, bg, dbg, axis_note, detect_note);
        self.ta.take_from(ta);
        self.v.take_from(v);
        // reset: what records the user's work on the picture before
        (self.undo_stack, self.redo_stack) = (Vec::new(), Vec::new());
        self.cache.clear();
        self.ta.manual.clear();
        (self.typed, self.moved) = (Marks::default(), Marks::default());
        self.label_token += 1;
        if self.ta.enabled {
            self.v.dashed = self.ta.dashed_found;
        }
        self.fit_settings();
    }

    /// A new empty curve with the name of place i.
    pub fn new_curve(&self, i: usize) -> Curve {
        let label = LABELS.get(i).map_or_else(|| (i + 1).to_string(), |l| (*l).to_owned());
        Curve { label, colour: None, ys: vec![f64::NAN; self.width], target: false, website_line: false }
    }

    /// The pixel at column x, row y.
    pub fn pixel(&self, x: usize, y: usize) -> [u8; 3] {
        self.px.as_ref().map_or([255, 255, 255], |p| p.at(x, y))
    }

    /// The squared colour distance of every pixel from colour c, rows top first.
    pub fn distances(&self, c: [u8; 3]) -> Vec<u32> {
        let Some(px) = &self.px else { return Vec::new() };
        px.data.as_chunks::<3>().0.iter().map(|p| distance(p, c)).collect()
    }

    /// The most common colour (in coarse bins of 4 bits a channel), as the average of the pixels in that bin, each
    /// channel rounded as JavaScript does (not the bin's middle: white would be read as 248 gray, and every picture
    /// as noisier than it is).
    pub fn background(&self) -> [u8; 3] {
        let Some(px) = &self.px else { return [255, 255, 255] };
        let (w, h) = (self.width, self.height);
        let step = ((w * h) as f64 / 250_000.0).sqrt().max(1.0) as usize;
        let mut count = vec![0u64; 4096];
        let key = |p: [u8; 3]| (usize::from(p[0] >> 4) << 8) | (usize::from(p[1] >> 4) << 4) | usize::from(p[2] >> 4);
        for y in (0..h).step_by(step) {
            for x in (0..w).step_by(step) {
                count[key(px.at(x, y))] += 1;
            }
        }
        // (the first bin of the most pixels, as NumPy's argmax)
        let (k, &n) = count.iter().enumerate().fold((0, &0), |best, item| if item.1 > best.1 { item } else { best });
        if n == 0 {
            return [255, 255, 255];
        }
        let mut sum = [0u64; 3];
        for y in (0..h).step_by(step) {
            for x in (0..w).step_by(step) {
                let p = px.at(x, y);
                if key(p) == k {
                    for i in 0..3 {
                        sum[i] += u64::from(p[i]);
                    }
                }
            }
        }
        sum.map(|s| js_round(s as f64 / n as f64) as u8)
    }

    /// Rows (or columns) mostly covered by drawn pixels, grouped into lines; also pale ones that run unbroken across
    /// most of the picture (soft, blurred grid lines are too pale to count as drawn). A group 12 rows thick or more
    /// is a filled area, not a line.
    pub fn find_lines(&self, horizontal: bool) -> Vec<Line> {
        let Some(dbg) = &self.dbg else { return Vec::new() };
        let (w, h) = (self.width, self.height);
        let (n, length) = if horizontal { (h, w) } else { (w, h) };
        let (ink2, faint2) = (INK * INK, FAINT * FAINT);
        // (for each row, or column: its drawn pixels, and its longest run of pale ones)
        let mut ink = vec![0usize; n];
        let mut longest = vec![0usize; n];
        let mut run = vec![0usize; n];
        for y in 0..h {
            for x in 0..w {
                let d = dbg[y * w + x];
                let (i, _) = if horizontal { (y, x) } else { (x, y) };
                if d > ink2 {
                    ink[i] += 1;
                }
                if d > faint2 {
                    run[i] += 1;
                    longest[i] = longest[i].max(run[i]);
                } else {
                    run[i] = 0;
                }
            }
            if horizontal {
                run[y] = 0;
            }
        }
        let cover: Vec<f64> = (0..n)
            .map(|i| if longest[i] as f64 >= length as f64 * 0.5 { 1.0 } else { ink[i] as f64 / length as f64 })
            .collect();
        let mut out = Vec::new();
        let mut a = 0;
        while a < n {
            if cover[a] < 0.3 {
                a += 1;
                continue;
            }
            let mut b = a;
            while b + 1 < n && cover[b + 1] >= 0.3 {
                b += 1;
            }
            if b - a < 12 {
                out.push(Line { pos: (a + b) as f64 / 2.0, a: a as i64, b: b as i64 });
            }
            a = b + 1;
        }
        out
    }

    /// The grid lines, the plot's frame, the calibration lines on grid lines and the grid lines' frequencies. Returns
    /// the note of the grid, which 1 Axes shows; the dB values are emptied (read or typed after), and the Hz values too
    /// when the frequencies come out impossible (CANT_READ_AXES; 1.7.17 put them in the boxes).
    pub fn detect(&mut self) -> String {
        let (w, h) = (self.width as i64, self.height as i64);
        self.bg = self.background();
        self.dbg = self.px.as_ref().map(|_| Arc::new(self.distances(self.bg)));
        self.cache.clear();
        self.h_lines = self.find_lines(true);
        self.v_lines = self.find_lines(false);
        let (hl, vl) = (&self.h_lines, &self.v_lines);
        let whole = Frame { x0: 0, x1: w - 1, y0: 0, y1: h - 1 };
        let mut frame = if hl.len() >= 2 && vl.len() >= 2 {
            Frame { x0: vl[0].b + 1, x1: vl[vl.len() - 1].a - 1, y0: hl[0].b + 1, y1: hl[hl.len() - 1].a - 1 }
        } else {
            whole
        };
        if ((frame.x1 - frame.x0) as f64) < w as f64 * 0.2 || ((frame.y1 - frame.y0) as f64) < h as f64 * 0.2 {
            frame = whole;
        }
        self.frame = Some(frame);
        // the dB lines: the top and bottom grid lines (their values are read or typed)
        let two = hl.len() >= 2;
        self.cal.y1 = if two { hl[0].pos } else { h as f64 * 0.1 };
        self.cal.y2 = if two { hl[hl.len() - 1].pos } else { h as f64 * 0.9 };
        let vals = freq_values(&vl.iter().map(|l| l.pos).collect::<Vec<_>>());
        self.grid_x = match &vals {
            Some(vals) => vl.iter().zip(vals).filter_map(|(l, v)| v.map(|v| GridLine { p: l.pos, v })).collect(),
            None => Vec::new(),
        };
        // (a page's menus and buttons give lines too: a frequency that no graph has means that none of them is right)
        let ends = [self.grid_x.first(), self.grid_x.last()];
        let impossible = self.grid_x.len() >= 2 && ends.iter().flatten().any(|g| !hz_allowed(g.v));
        if impossible {
            self.grid_x.clear();
        }
        let gx = &self.grid_x;
        let note = if gx.len() >= 2 {
            let (a, b) = (gx[0], gx[gx.len() - 1]);
            (self.cal.x1, self.cal.x2) = (a.p, b.p);
            (self.v.f1, self.v.f2) = (fmt_g(a.v), fmt_g(b.v));
            let even = gx
                .iter()
                .all(|g| (g.v.log10() - (a.v.log10() + (g.p - a.p) / (b.p - a.p) * (b.v / a.v).log10())).abs() < 0.01);
            format!(
                "Detected {} frequency grid lines ({}\u{2013}{}){} Verify against the image labels.",
                gx.len(),
                fmt_hz(a.v),
                fmt_hz(b.v),
                if even {
                    "."
                } else {
                    ". Irregular spacing: using all grid lines (keep \u{201c}Follow all grid lines\u{201d} checked)."
                }
            )
        } else {
            let two = vl.len() >= 2;
            self.cal.x1 = if two { vl[0].pos } else { w as f64 * 0.1 };
            self.cal.x2 = if two { vl[vl.len() - 1].pos } else { w as f64 * 0.9 };
            if impossible {
                (self.v.f1, self.v.f2) = (String::new(), String::new());
                CANT_READ_AXES.to_owned()
            } else {
                if self.v.f1.is_empty() {
                    self.v.f1 = "20".to_owned();
                }
                if self.v.f2.is_empty() {
                    self.v.f2 = "20000".to_owned();
                }
                "Couldn't read the frequency axis. Align the blue lines to two labeled grid lines and enter their Hz values."
                    .to_owned()
            }
        };
        (self.v.d1, self.v.d2) = (String::new(), String::new());
        self.label_words = Vec::new();
        // (detect_note: each label read's note starts from it, not from the last one)
        (self.axis_note, self.detect_note) = (note.clone(), note.clone());
        note
    }

    // ---------------------------------------------------------------- calibration

    /// The two blue lines, plus (with "Follow all grid lines") every grid line with a known frequency between them:
    /// values in between are interpolated from the nearest grid lines, so unevenly drawn axes are read correctly.
    pub fn anchors_x(&self, f1: f64, f2: f64) -> Vec<GridLine> {
        let (cal, gx) = (&self.cal, &self.grid_x);
        let base = vec![GridLine { p: cal.x1, v: f1 }, GridLine { p: cal.x2, v: f2 }];
        if !self.v.every || gx.len() < 3 {
            return base;
        }
        let at = |p: f64| gx.iter().find(|a| (a.p - p).abs() < 1.5);
        let (Some(a1), Some(a2)) = (at(cal.x1), at(cal.x2)) else { return base };
        // (the typed values may use another power of ten than the guess)
        let k = f1 / a1.v;
        if (f2 / (a2.v * k) - 1.0).abs() > 0.01 {
            return base;
        }
        let (lo, hi) = (py_min(cal.x1, cal.x2) + 1.5, py_max(cal.x1, cal.x2) - 1.5);
        let mut out = base;
        out.extend(gx.iter().filter(|a| lo < a.p && a.p < hi).map(|a| GridLine { p: a.p, v: a.v * k }));
        out
    }

    /// The two red lines, plus (with "Follow all grid lines") the grid lines between them when they are evenly
    /// spaced (each within a quarter of a gap of its place), each with its share of the dB.
    pub fn anchors_y(&self, d1: f64, d2: f64) -> Vec<GridLine> {
        let cal = &self.cal;
        let base = vec![GridLine { p: cal.y1, v: d1 }, GridLine { p: cal.y2, v: d2 }];
        if !self.v.every {
            return base;
        }
        let (lo, hi) = (py_min(cal.y1, cal.y2), py_max(cal.y1, cal.y2));
        let mut mid: Vec<f64> = self.h_lines.iter().map(|l| l.pos).filter(|&p| lo + 2.0 < p && p < hi - 2.0).collect();
        mid.sort_by(f64::total_cmp);
        if mid.is_empty() {
            return base;
        }
        let n = (mid.len() + 1) as f64;
        let gap = (hi - lo) / n;
        if mid.iter().enumerate().any(|(i, p)| (p - (lo + (i + 1) as f64 * gap)).abs() > gap * 0.25) {
            return base;
        }
        let (top, bot) = if cal.y1 < cal.y2 { (d1, d2) } else { (d2, d1) };
        let mut out = base;
        out.extend(mid.iter().enumerate().map(|(i, &p)| GridLine { p, v: top + (bot - top) * (i + 1) as f64 / n }));
        out
    }

    /// Pixels to Hz and dB and back, or None while a value is missing (or the two of a pair are the same, or their
    /// lines 2 px apart or less).
    pub fn calib(&self) -> Option<Calib> {
        let (v, cal) = (&self.v, &self.cal);
        let (d1, d2, f1, f2) = (num(&v.d1)?, num(&v.d2)?, num(&v.f1)?, num(&v.f2)?);
        let ok = f1 > 0.0
            && f2 > 0.0
            && f1 != f2
            && d1 != d2
            && (cal.x2 - cal.x1).abs() > 2.0
            && (cal.y2 - cal.y1).abs() > 2.0;
        if !ok {
            return None;
        }
        let two_x = [GridLine { p: cal.x1, v: f1 }, GridLine { p: cal.x2, v: f2 }];
        let two_y = [GridLine { p: cal.y1, v: d1 }, GridLine { p: cal.y2, v: d2 }];
        let fx =
            Piecewise::make(&self.anchors_x(f1, f2), Scale::Log).or_else(|| Piecewise::make(&two_x, Scale::Log))?;
        let dy =
            Piecewise::make(&self.anchors_y(d1, d2), Scale::Lin).or_else(|| Piecewise::make(&two_y, Scale::Lin))?;
        Some(Calib { fx, dy })
    }

    /// A dragged line's place: the nearest grid line within 8 screen pixels (`scale`: screen pixels a picture pixel,
    /// more than 0) while "Align with grid lines" is ticked, else where it was dropped.
    pub fn snap_to(&self, lines: &[Line], v: f64, scale: f64) -> f64 {
        if !self.v.snap {
            return v;
        }
        let (mut best, mut dist) = (v, 8.0 / scale);
        for l in lines {
            if (l.pos - v).abs() < dist {
                (dist, best) = ((l.pos - v).abs(), l.pos);
            }
        }
        best
    }

    /// A calibration line dragged (snapped onto grid lines, kept on the picture); a blue one dropped on a grid line of
    /// known frequency takes its value (with "Follow all grid lines"). The line is the user's: a label read running
    /// doesn't move it.
    pub fn move_line(&mut self, key: CalLine, value: f64, scale: f64) {
        match key {
            CalLine::Y1 | CalLine::Y2 => {
                let p = self.snap_to(&self.h_lines, py_min(py_max(value, 0.0), self.height as f64), scale);
                *self.cal_mut(key) = p;
                self.moved.d = true;
            }
            CalLine::X1 | CalLine::X2 => {
                let p = self.snap_to(&self.v_lines, py_min(py_max(value, 0.0), self.width as f64), scale);
                *self.cal_mut(key) = p;
                self.moved.f = true;
                let g = self.grid_x.iter().find(|a| (a.p - p).abs() < 1.5).copied();
                if let Some(g) = g.filter(|_| self.v.every) {
                    *if key == CalLine::X1 { &mut self.v.f1 } else { &mut self.v.f2 } = fmt_g(g.v);
                }
            }
        }
    }

    /// An arrow key with a red or blue line selected (trace_window's keyPressEvent): Up and Down move a red line, Left
    /// and Right a blue one, by 1 screen pixel (10 with Shift) when zoomed in, by 1 picture pixel (10) when not
    /// (`zoom`: screen pixels a picture pixel); another arrow does nothing (false). Unlike a drag, the line doesn't
    /// snap onto a grid line, isn't kept on the picture and takes no grid line's frequency. The line is the user's (a
    /// label read running doesn't move it) and the default values follow it. True when it moved: 1 Axes then shows.
    pub fn arrow_key(&mut self, line: CalLine, arrow: Arrow, shift: bool, zoom: f64) -> bool {
        let red = matches!(line, CalLine::Y1 | CalLine::Y2);
        if !self.has_image() || red != matches!(arrow, Arrow::Up | Arrow::Down) {
            return false;
        }
        let step = if shift { 10.0 } else { 1.0 } / py_max(1.0, zoom);
        *self.cal_mut(line) += if matches!(arrow, Arrow::Up | Arrow::Left) { -step } else { step };
        if red {
            self.moved.d = true;
        } else {
            self.moved.f = true;
        }
        self.fit_settings();
        true
    }

    fn cal_mut(&mut self, key: CalLine) -> &mut f64 {
        match key {
            CalLine::Y1 => &mut self.cal.y1,
            CalLine::Y2 => &mut self.cal.y2,
            CalLine::X1 => &mut self.cal.x1,
            CalLine::X2 => &mut self.cal.x2,
        }
    }
}

/// The squared colour distance of an RGB pixel from colour c (the sum of the channels' squares, exact).
pub fn distance(p: &[u8; 3], c: [u8; 3]) -> u32 {
    (0..3).map(|i| (i32::from(p[i]) - i32::from(c[i])).pow(2) as u32).sum()
}

// ---------------------------------------------------------------- numbers and words as the tracer writes them

/// JavaScript's Math.round: floor(v + 0.5) (trace_core._js_round; Python stops at an infinity or NaN, which no caller
/// gives).
pub fn js_round(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// JavaScript's +v.toPrecision(3): three significant digits, an exact half to the even digit (Python's .3g).
pub fn round_3_digits(v: f64) -> f64 {
    format!("{v:.2e}").parse().unwrap_or(v)
}

/// A frequency in words: "20 Hz", "1.5 kHz" (three significant digits).
pub fn fmt_hz(f: f64) -> String {
    if f >= 1000.0 {
        format!("{} kHz", fmt_g(round_3_digits(f / 1000.0)))
    } else {
        format!("{} Hz", fmt_g(round_3_digits(f)))
    }
}

/// A dB value in words: "+5", "-10", "0".
pub fn fmt_db(v: f64) -> String {
    format!("{}{}", if v > 0.0 { "+" } else { "" }, fmt_g(v))
}

/// A box's text as a number (trace_core._num: Python's float(), finite only), or None.
pub fn num(text: &str) -> Option<f64> {
    float_of(text).filter(|x| x.is_finite())
}

/// The tracer's messages joined with one space (trace_core.sentences): a part with no end period gets one when
/// another follows; empty parts are left out.
pub fn sentences(parts: &[&str]) -> String {
    words::tracer_sentences(parts)
}

/// Python's min(a, b) of two numbers: b only when b < a (a NaN in a stays).
pub fn py_min(a: f64, b: f64) -> f64 {
    if b < a { b } else { a }
}

/// Python's max(a, b) of two numbers: b only when b > a.
pub fn py_max(a: f64, b: f64) -> f64 {
    if b > a { b } else { a }
}

// ---------------------------------------------------------------- the frequency axis

/// The nearest round grid line value (log10, within a decade), if within `tol` of it.
pub fn nice_log(u: f64, tol: f64) -> Option<f64> {
    let k = u.floor();
    let fr = u - k;
    let (mut best, mut bd) = (None, tol);
    for m in NICE_VALUES.map(f64::log10) {
        if (fr - m).abs() <= bd {
            bd = (fr - m).abs();
            best = Some(k + m);
        }
    }
    best
}

/// Axes with grid lines at 2, 3 … 9 in each decade, even when drawn unevenly (common in makers' sheets): a decade
/// line (100, 1k …) is followed by a much bigger gap than the one before it. Lines in a whole decade are counted;
/// lines past the first or last decade line are counted too if that fits the neighbouring decade's length, else
/// measured with it. log10 of each line's frequency within its decades (None: unknown), or None.
pub fn sequence_axis(xs: &[f64]) -> Option<Vec<Option<f64>>> {
    let n = xs.len();
    if n < 6 {
        return None;
    }
    let g: Vec<f64> = (0..n - 1).map(|i| xs[i + 1] - xs[i]).collect();
    let dec: Vec<usize> = (1..n - 1).filter(|&i| g[i] > 2.2 * g[i - 1]).collect();
    if dec.is_empty() {
        return None;
    }
    let mut u: Vec<Option<f64>> = vec![None; n];
    let mut lengths = Vec::new();
    for (k, &i) in dec.iter().enumerate() {
        u[i] = Some(k as f64);
    }
    for k in 0..dec.len() - 1 {
        let (a, b) = (dec[k], dec[k + 1]);
        let c = b - a - 1;
        lengths.push(xs[b] - xs[a]);
        for (i, slot) in u.iter_mut().enumerate().take(b).skip(a + 1) {
            *slot = if c == 8 {
                Some(k as f64 + ((i - a + 1) as f64).log10())
            } else {
                nice_log(k as f64 + (xs[i] - xs[a]) / (xs[b] - xs[a]), 0.015)
            };
        }
    }
    for first in [true, false] {
        let d = if first { dec[0] } else { dec[dec.len() - 1] };
        let k = if first { 0.0 } else { (dec.len() - 1) as f64 };
        let idx: Vec<usize> = if first { (0..d).rev().collect() } else { (d + 1..n).collect() };
        if idx.is_empty() {
            continue;
        }
        let ladj = if lengths.is_empty() {
            None
        } else if first {
            Some(lengths[0])
        } else {
            Some(lengths[lengths.len() - 1])
        };
        // (more lines than a decade holds: measured, not counted; 9 - r would reach 0)
        let mut ok = idx.len() <= 8;
        let rank: Vec<f64> = if ok {
            (0..idx.len())
                .map(|r| if first { k - 1.0 + ((9 - r) as f64).log10() } else { k + ((r + 2) as f64).log10() })
                .collect()
        } else {
            Vec::new()
        };
        if let Some(ladj) = ladj.filter(|l| ok && *l != 0.0) {
            let span = (xs[idx[idx.len() - 1]] - xs[d]).abs();
            let lr = span / (rank[rank.len() - 1] - k).abs();
            ok = ladj * 0.7 < lr && lr < ladj * 1.3;
        }
        for (r, &i) in idx.iter().enumerate() {
            u[i] = if ok {
                Some(rank[r])
            } else {
                match ladj.filter(|l| *l != 0.0) {
                    Some(ladj) => nice_log(k + (xs[i] - xs[d]) / ladj, 0.015),
                    None => None,
                }
            };
        }
    }
    let mut last = f64::NEG_INFINITY;
    for slot in u.iter_mut() {
        if let Some(x) = *slot {
            if x <= last {
                *slot = None;
            } else {
                last = x;
            }
        }
    }
    (u.iter().filter(|x| x.is_some()).count() >= 4).then_some(u)
}

/// Evenly drawn log axes with any grid line pattern (1-2-5 …): the decade length and offset that put the most lines
/// on 1, 2 … 9 × 10^n (the fewest pixels off on a tie, the first such one kept: AutoEQ Local's order). log10 of each
/// line's frequency (None: off the pattern), or None.
pub fn uniform_axis(xs: &[f64]) -> Option<Vec<Option<f64>>> {
    if xs.len() < 4 {
        return None;
    }
    let span = xs[xs.len() - 1] - xs[0];
    let mut combos = Vec::with_capacity(180);
    for ma in 1..10u32 {
        for mb in 1..11u32 {
            for k in [0.0, 1.0] {
                combos.push(((f64::from(mb) / f64::from(ma)).log10() + k, f64::from(ma).log10()));
            }
        }
    }
    let log_digits: [f64; 10] = std::array::from_fn(|i| ((i + 1) as f64).log10());
    let mut best: Option<(usize, f64, f64, f64)> = None;
    let mut dm = vec![0.0; xs.len()];
    for i in 0..xs.len() {
        for j in i + 1..xs.len().min(i + 4) {
            for &(dl, lma) in &combos {
                let d = (xs[j] - xs[i]) / dl;
                if !(dl > 0.03 && d >= span / 8.0 && d <= span * 3.0) {
                    continue;
                }
                let phase = xs[i] - lma * d;
                let tol = 1.5f64.max(d * 0.006);
                let mut hits = 0;
                for (slot, &x) in dm.iter_mut().zip(xs) {
                    let u = (x - phase) / d;
                    let fr = u - u.floor();
                    let near = log_digits
                        .iter()
                        .map(|&l| (fr - l).abs().min((fr - l + 1.0).abs()))
                        .fold(f64::INFINITY, f64::min)
                        * d;
                    let hit = near <= tol;
                    hits += usize::from(hit);
                    *slot = if hit { near } else { 0.0 };
                }
                let err = np_sum(&dm);
                if best.is_none_or(|b| hits > b.0 || (hits == b.0 && err < b.1)) {
                    best = Some((hits, err, d, phase));
                }
            }
        }
    }
    let (hits, _, d, phase) = best?;
    if (hits as f64) < 4f64.max(xs.len() as f64 * 0.7) {
        return None;
    }
    Some(
        xs.iter()
            .map(|&xv| {
                let u = (xv - phase) / d;
                let k = u.floor();
                let m = js_round(10f64.powf(u - k));
                (m > 0.0 && (u - k - m.log10()).abs() * d <= py_max(1.5, d * 0.006)).then(|| k + m.log10())
            })
            .collect(),
    )
}

/// Hz for each vertical grid line (None: unknown), three significant digits, choosing the power of ten that puts the
/// axis nearest 20 Hz to 20 kHz; None when the lines show no log pattern.
pub fn freq_values(xs: &[f64]) -> Option<Vec<Option<f64>>> {
    let u = sequence_axis(xs).or_else(|| uniform_axis(xs))?;
    let known: Vec<f64> = u.iter().flatten().copied().collect();
    let (first, last) = (*known.first()?, *known.last()?);
    let (mut e, mut score) = (0i32, f64::INFINITY);
    for t in -3..7 {
        let s = (first + f64::from(t) - 20f64.log10()).abs() + (last + f64::from(t) - 20000f64.log10()).abs();
        if s < score {
            (score, e) = (s, t);
        }
    }
    Some(u.iter().map(|v| v.map(|v| round_3_digits(10f64.powf(v + f64::from(e))))).collect())
}

/// NumPy's sum of float64 numbers (np.add.reduce from 0.0): pairwise in blocks of 128, 8 running sums in a block, so a
/// tie between two candidates is decided as 1.7.17 decided it.
pub fn np_sum(a: &[f64]) -> f64 {
    0.0 + pairwise_sum(a)
}

fn pairwise_sum(a: &[f64]) -> f64 {
    let n = a.len();
    if n < 8 {
        let mut res = 0.0;
        for &x in a {
            res += x;
        }
        res
    } else if n <= 128 {
        let mut r: [f64; 8] = a[..8].try_into().expect("8 numbers");
        let mut i = 8;
        while i < n - n % 8 {
            for (j, rj) in r.iter_mut().enumerate() {
                *rj += a[i + j];
            }
            i += 8;
        }
        let mut res = ((r[0] + r[1]) + (r[2] + r[3])) + ((r[4] + r[5]) + (r[6] + r[7]));
        for &x in &a[i..] {
            res += x;
        }
        res
    } else {
        let mut n2 = n / 2;
        n2 -= n2 % 8;
        pairwise_sum(&a[..n2]) + pairwise_sum(&a[n2..])
    }
}

// ---------------------------------------------------------------- calibration

/// How a calibration's values are spaced: Hz on a log scale, dB on a linear one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scale {
    Log,
    Lin,
}

impl Scale {
    fn on_scale(self, v: f64) -> f64 {
        match self {
            Scale::Log => v.ln(),
            Scale::Lin => v,
        }
    }

    /// Back from the scale (log: exp, kept at e^700 at most, as JavaScript's Math.exp gives a huge number, never an
    /// error).
    fn off_scale(self, u: f64) -> f64 {
        match self {
            Scale::Log => py_min(u, 700.0).exp(),
            Scale::Lin => u,
        }
    }
}

/// An anchor of a calibration: its pixel position p, its value v and that value on the scale u.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    pub p: f64,
    pub u: f64,
    pub v: f64,
}

/// Values between anchors, interpolated on the scale (log for Hz) segment by segment (trace_core.Piecewise).
#[derive(Clone, Debug, PartialEq)]
pub struct Piecewise {
    pub anchors: Vec<Anchor>,
    pub scale: Scale,
    dir: f64,
}

impl Piecewise {
    /// The anchors in order of position, or None when the values don't only rise or only fall, or two anchors are
    /// less than 0.5 px apart.
    pub fn make(anchors: &[GridLine], scale: Scale) -> Option<Piecewise> {
        let mut a: Vec<Anchor> = anchors.iter().map(|x| Anchor { p: x.p, u: scale.on_scale(x.v), v: x.v }).collect();
        a.sort_by(|m, n| m.p.partial_cmp(&n.p).unwrap_or(std::cmp::Ordering::Equal));
        let (first, last) = (a.first()?.u, a.last()?.u);
        let sign = |x: f64| if x != 0.0 { 1f64.copysign(x) } else { 0.0 };
        let d = if last != first { 1f64.copysign(last - first) } else { 0.0 };
        for i in 0..a.len() - 1 {
            if sign(a[i + 1].u - a[i].u) != d || a[i + 1].p - a[i].p < 0.5 {
                return None;
            }
        }
        Some(Piecewise { anchors: a, scale, dir: 1f64.copysign(last - first) })
    }

    /// The value at position p.
    pub fn val(&self, p: f64) -> f64 {
        let a = &self.anchors;
        let mut i = 0;
        while i + 2 < a.len() && p > a[i + 1].p {
            i += 1;
        }
        self.scale.off_scale(a[i].u + (p - a[i].p) / (a[i + 1].p - a[i].p) * (a[i + 1].u - a[i].u))
    }

    /// The position of value v.
    pub fn pos(&self, v: f64) -> f64 {
        let (a, u) = (&self.anchors, self.scale.on_scale(v));
        let mut i = 0;
        while i + 2 < a.len() && (u - a[i + 1].u) * self.dir > 0.0 {
            i += 1;
        }
        a[i].p + (u - a[i].u) / (a[i + 1].u - a[i].u) * (a[i + 1].p - a[i].p)
    }
}

/// Pixels to Hz and dB (trace_core.Calib): Hz by column, the column of a frequency, dB by row.
#[derive(Clone, Debug, PartialEq)]
pub struct Calib {
    pub fx: Piecewise,
    pub dy: Piecewise,
}

impl Calib {
    pub fn hz_at(&self, p: f64) -> f64 {
        self.fx.val(p)
    }

    /// The column of frequency f (f more than 0).
    pub fn x_at(&self, f: f64) -> f64 {
        self.fx.pos(f)
    }

    pub fn db_at(&self, p: f64) -> f64 {
        self.dy.val(p)
    }
}
