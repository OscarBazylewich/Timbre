//! The axis labels read with a text reader (trace_core.Tracer.read_labels and use_labels, the window's read_labels):
//! the parts beside the plot (dB at its left and right, or just inside its left edge) and under it (Hz: the row
//! nearest the plot), each enlarged 4 times, then 2 times when a side read nothing; the numbers matched to the grid
//! lines (dB labels kept only when they lie on one straight line, Hz labels the longest rising run); then put into
//! the lines and values, unless typed or dragged meanwhile. The read runs off the window's thread on a copy of what it
//! reads (`LabelJob`); its answer is dropped when the picture changed, or another read started, meanwhile.

use std::sync::{Arc, OnceLock};

use base::text_reader::{ReadError, TextReader, Word};
use eqset::py::{float_of, fmt_g};
use regex::Regex;

use crate::core_axes::{
    CANT_READ_AXES, Frame, GridLine, Line, Tracer, fmt_db, fmt_hz, js_round, py_max, py_min, round_3_digits, sentences,
};
use crate::picture::Rgb;

/// The longest side given to Windows' text reader (it refuses more than 10,000 px: a page's copy 12,000 px high gave
/// its error in its own words, "Image dimensions are too large").
pub const OCR_SIDE: usize = 9000;
/// What 1 Axes' note says while the labels are read (after the grid's note).
pub const READING: &str = "Reading axis labels…";
/// 1 Axes' note, after the dB labels read, when no Hz labels were: the Hz values are then only the grid's guess.
pub const HZ_NOT_READ: &str = "Couldn't read the Hz labels: check the blue line values.";

/// A part of the picture given to the reader: where it is in the picture (pixels x0..x1, y0..y1), the enlargement
/// asked (`scale`) and the one made (`k`), and how (`treatment`: "linear", SciPy's zoom of order 1, for the labels
/// here). A stand-in reader of recorded words finds them by these, not by the pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    pub x0: usize,
    pub y0: usize,
    pub x1: usize,
    pub y1: usize,
    pub scale: f64,
    pub k: f64,
    pub treatment: &'static str,
}

/// What reads the words in a part of the picture: Windows' reader in the app (any TextReader, which sees the pixels
/// only), recorded words in tests.
pub trait Reader: Sync {
    /// The words in `rgb` (width × height pixels, 3 bytes each, rows top first: the part, enlarged), in its pixels.
    fn words(&self, part: &Part, rgb: &[u8], width: usize, height: usize) -> Result<Vec<Word>, ReadError>;
}

impl<T: TextReader + ?Sized> Reader for T {
    fn words(&self, _part: &Part, rgb: &[u8], width: usize, height: usize) -> Result<Vec<Word>, ReadError> {
        TextReader::words(self, rgb, width as u32, height as u32)
    }
}

/// A label matched to a grid line: the line's position p (or the label's middle), the label's value v, the label.
#[derive(Clone, Debug, PartialEq)]
pub struct Pair {
    pub p: f64,
    pub v: f64,
    pub w: Word,
}

/// What a label read found: Hz labels and dB labels matched to the grid (None: not enough), for the picture of
/// `token`.
#[derive(Clone, Debug, PartialEq)]
pub struct LabelsRead {
    pub token: u64,
    pub hz: Option<Vec<Pair>>,
    pub db: Option<Vec<Pair>>,
}

/// A label read about to run off the window's thread: a copy of what it reads (the picture is shared, not copied).
#[derive(Clone, Debug)]
pub struct LabelJob {
    pub token: u64,
    /// The grid's note, which the read's note starts from (not the last read's: it added up).
    pub before: String,
    /// 1 Axes' note while it reads.
    pub reading_note: String,
    px: Arc<Rgb>,
    frame: Frame,
    h_lines: Vec<Line>,
    v_lines: Vec<Line>,
}

impl Tracer {
    /// A label read starts (the window's read_labels): the lines dragged so far are no longer the user's, an older
    /// read is dropped. None with no picture.
    pub fn start_label_read(&mut self) -> Option<LabelJob> {
        let px = self.px.clone()?;
        let frame = self.frame?;
        self.moved = Default::default();
        self.label_token += 1;
        let before = self.detect_note.clone();
        Some(LabelJob {
            token: self.label_token,
            reading_note: sentences(&[&before, READING]),
            before,
            px,
            frame,
            h_lines: self.h_lines.clone(),
            v_lines: self.v_lines.clone(),
        })
    }

    /// What a read found, into the lines and values (unless typed or dragged meanwhile), the default values fitted
    /// again. Returns 1 Axes' note, or None when the picture changed, or another read started, meanwhile.
    pub fn use_labels(&mut self, res: &LabelsRead, before: &str) -> Option<String> {
        if res.token != self.label_token {
            return None;
        }
        let (hz, db) = (&res.hz, &res.db);
        if hz.is_none() && before == CANT_READ_AXES && self.v.f1.is_empty() && self.v.f2.is_empty() {
            // (dB labels alone are then most likely numbers of a page's menu: not used, nor boxed in green)
            self.label_words = Vec::new();
            self.axis_note = before.to_owned();
            return Some(self.axis_note.clone());
        }
        self.label_words = db.iter().chain(hz).flatten().map(|p| p.w.clone()).collect();
        let mut parts = Vec::new();
        if let Some(db) = db.as_ref().filter(|_| !self.typed.d && !self.moved.d) {
            let (a, b) = (&db[0], &db[db.len() - 1]);
            (self.cal.y1, self.cal.y2) = (a.p, b.p);
            (self.v.d1, self.v.d2) = (fmt_g(a.v), fmt_g(b.v));
            parts.push(format!("dB {} to {}", fmt_db(a.v), fmt_db(b.v)));
        }
        if let Some(hz) = hz.as_ref().filter(|_| !self.typed.f && !self.moved.f) {
            parts.push(self.use_hz_labels(hz));
        }
        self.fit_settings();
        self.axis_note = if !parts.is_empty() {
            let read = format!("Detected labels: {}. Verify the green boxes against the image.", parts.join("; "));
            let hz_guessed = hz.is_none() && !self.typed.f && !self.moved.f;
            sentences(&[&read, if hz_guessed { HZ_NOT_READ } else { "" }])
        } else {
            // (sentences: before can be the automatic read's note, which has no end period)
            let none = "Couldn't read axis labels. Enter the red and blue line values manually.";
            // (CANT_READ_AXES says so already)
            let said = db.is_some() || hz.is_some() || before == CANT_READ_AXES;
            sentences(&[before, if said { "" } else { none }])
        };
        Some(self.axis_note.clone())
    }

    /// A read that the reader couldn't make (no text reader in Windows, or its error): 1 Axes' note says so and why,
    /// the reason's own end period not doubled. Nothing when the picture changed, or another read started, meanwhile.
    pub fn labels_unread(&mut self, token: u64, before: &str, reason: &str) -> Option<String> {
        if token != self.label_token {
            return None;
        }
        let why = format!("Couldn't read axis labels: {}.", reason.trim_end_matches('.'));
        let then = if before == CANT_READ_AXES { "" } else { "Enter the values manually." };
        self.axis_note = sentences(&[before, &why, then]);
        Some(self.axis_note.clone())
    }

    /// Labels confirm the grid lines' frequencies (and fix the power of ten if the guess was off), or replace them and
    /// move the blue lines. Returns the note's part.
    pub fn use_hz_labels(&mut self, hz: &[Pair]) -> String {
        let ratios: Vec<f64> = hz
            .iter()
            .filter_map(|pr| self.grid_x.iter().find(|a| (a.p - pr.p).abs() < 1.5).map(|g| pr.v / g.v))
            .collect();
        if self.grid_x.len() >= 2 && !ratios.is_empty() {
            let mut sorted = ratios.clone();
            sorted.sort_by(f64::total_cmp);
            let r = sorted[sorted.len() >> 1];
            let agree = ratios.iter().filter(|x| (*x / r).log10().abs() < 0.01).count();
            if agree as f64 >= py_max(2.0, ratios.len() as f64 * 0.6) {
                if r.log10().abs() > 0.004 {
                    for a in &mut self.grid_x {
                        a.v = round_3_digits(a.v * r);
                    }
                }
                let at = |x: f64| self.grid_x.iter().find(|g| (g.p - x).abs() < 1.5).copied();
                let (a, b) = (at(self.cal.x1), at(self.cal.x2));
                if let Some(a) = a {
                    self.v.f1 = fmt_g(a.v);
                }
                if let Some(b) = b {
                    self.v.f2 = fmt_g(b.v);
                }
                return format!("{agree} frequency labels match the grid");
            }
        }
        self.grid_x = hz.iter().map(|pr| GridLine { p: pr.p, v: pr.v }).collect();
        let (a, b) = (self.grid_x[0], self.grid_x[self.grid_x.len() - 1]);
        (self.cal.x1, self.cal.x2) = (a.p, b.p);
        (self.v.f1, self.v.f2) = (fmt_g(a.v), fmt_g(b.v));
        format!("frequency {} to {}", fmt_hz(a.v), fmt_hz(b.v))
    }
}

impl LabelJob {
    /// The axis labels read (blocking: run it off the window's thread). `wanted` says whether the read is still
    /// wanted (its token the tracer's): the second try at 2× is skipped when it isn't. Apply the answer with
    /// Tracer::use_labels on the window's thread, or say the error with Tracer::labels_unread.
    pub fn read(&self, reader: &dyn Reader, wanted: &dyn Fn() -> bool) -> Result<LabelsRead, ReadError> {
        let (mut hz, mut db) = self.read_at(reader, 4.0)?;
        if (hz.is_none() || db.is_none()) && wanted() {
            let (hz2, db2) = self.read_at(reader, 2.0)?;
            hz = hz.or(hz2);
            db = db.or(db2);
        }
        Ok(LabelsRead { token: self.token, hz, db })
    }

    #[allow(clippy::type_complexity)]
    fn read_at(&self, reader: &dyn Reader, scale: f64) -> Result<(Option<Vec<Pair>>, Option<Vec<Pair>>), ReadError> {
        let (b, px) = (self.frame, &self.px);
        let (w, h) = (px.width as i64, px.height as i64);
        let pad = js_round(w.min(h) as f64 * 0.03) as i64;
        let left = read_region(px, reader, 0, b.y0 - pad, b.x0 - 2, b.y1 + pad, scale)?;
        let right = read_region(px, reader, b.x1 + 2, b.y0 - pad, w, b.y1 + pad, scale)?;
        let below = read_region(px, reader, b.x0 - pad * 3, b.y1 + 2, b.x1 + pad * 3, h, scale)?;
        // the row of labels nearest the plot (not a title further down)
        let rows: Vec<Word> =
            join_words(&below).into_iter().filter(|w| hz_num(&w.text).is_some_and(|v| v != 0.0)).collect();
        let top = rows.iter().map(|w| w.y0).reduce(py_min).unwrap_or(0.0);
        let row_h = rows.iter().map(|w| w.y1 - w.y0).reduce(py_max).unwrap_or(0.0);
        let mut db = db_pairs(&left, true, &self.h_lines, b).or_else(|| db_pairs(&right, false, &self.h_lines, b));
        if db.is_none() {
            // labels printed just inside the plot, along its left edge
            let inside = read_region(
                px,
                reader,
                b.x0,
                b.y0 - pad,
                b.x0 + js_round((b.x1 - b.x0) as f64 * 0.06) as i64,
                b.y1 + pad,
                scale,
            )?;
            db = db_pairs(&inside, false, &self.h_lines, b);
        }
        let near: Vec<Word> = rows.into_iter().filter(|w| w.y0 < top + row_h * 1.2).collect();
        Ok((hz_pairs(&near, &self.v_lines), db))
    }
}

/// The words in part of the picture (x0..x1, y0..y1, kept on the picture), in picture pixels: the part enlarged
/// first (small labels read better), `scale` times but to 4,000 px at most, and made smaller when it is larger than
/// the reader takes (OCR_SIDE). A part under 8 px either way reads nothing.
pub fn read_region(
    px: &Rgb,
    reader: &dyn Reader,
    x0: i64,
    y0: i64,
    x1: i64,
    y1: i64,
    scale: f64,
) -> Result<Vec<Word>, ReadError> {
    let (x0, y0) = (x0.max(0) as usize, y0.max(0) as usize);
    let (x1, y1) = ((x1.max(0) as usize).min(px.width), (y1.max(0) as usize).min(px.height));
    if x1 < x0 + 8 || y1 < y0 + 8 {
        return Ok(Vec::new());
    }
    let side = (x1 - x0).max(y1 - y0);
    let k =
        if side > OCR_SIDE { OCR_SIDE as f64 / side as f64 } else { py_max(1.0, py_min(scale, 4000.0 / side as f64)) };
    let (pw, ph) = (x1 - x0, y1 - y0);
    let mut part = Vec::with_capacity(pw * ph * 3);
    for y in y0..y1 {
        part.extend_from_slice(&px.data[(y * px.width + x0) * 3..(y * px.width + x1) * 3]);
    }
    let (big, bw, bh) = if k != 1.0 { zoom_linear(&part, pw, ph, k) } else { (part, pw, ph) };
    let (ky, kx) = (bh as f64 / ph as f64, bw as f64 / pw as f64);
    let at = Part { x0, y0, x1, y1, scale, k, treatment: "linear" };
    Ok(reader
        .words(&at, &big, bw, bh)?
        .into_iter()
        .map(|w| Word {
            x0: x0 as f64 + w.x0 / kx,
            x1: x0 as f64 + w.x1 / kx,
            y0: y0 as f64 + w.y0 / ky,
            y1: y0 as f64 + w.y1 / ky,
            text: w.text,
        })
        .collect())
}

/// An RGB picture enlarged (or made smaller) k times as SciPy's ndimage.zoom(part, (k, k, 1), order=1) makes it:
/// each side round(side × k) (a tie to the even number), output pixel o at input position o × (n - 1) / (out - 1),
/// the four neighbours weighted linearly, summed in SciPy's order, then rounded half up to a byte.
pub fn zoom_linear(rgb: &[u8], w: usize, h: usize, k: f64) -> (Vec<u8>, usize, usize) {
    let (ow, oh) = ((w as f64 * k).round_ties_even() as usize, (h as f64 * k).round_ties_even() as usize);
    let xs = axis_weights(w, ow);
    let ys = axis_weights(h, oh);
    let mut out = vec![0u8; ow * oh * 3];
    for (oy, ya) in ys.iter().enumerate() {
        for (ox, xa) in xs.iter().enumerate() {
            for c in 0..3 {
                let o = &mut out[(oy * ow + ox) * 3 + c];
                let (Some((y0, y1, wy0, wy1)), Some((x0, x1, wx0, wx1))) = (ya, xa) else {
                    *o = 0;
                    continue;
                };
                let v = |y: usize, x: usize| f64::from(rgb[(y * w + x) * 3 + c]);
                let mut t = 0.0;
                t += v(*y0, *x0) * wy0 * wx0 * 1.0;
                t += v(*y0, *x1) * wy0 * wx1 * 1.0;
                t += v(*y1, *x0) * wy1 * wx0 * 1.0;
                t += v(*y1, *x1) * wy1 * wx1 * 1.0;
                *o = if t > 0.0 { (t + 0.5).min(255.0) as u8 } else { 0 };
            }
        }
    }
    (out, ow, oh)
}

/// For each output index along an axis of n input pixels and `out` output pixels: the two input pixels and their
/// weights (SciPy's spline weights of order 1: 1 - t, and 1 less that), or None where the position falls past the
/// input (SciPy's constant mode: 0 there).
#[allow(clippy::type_complexity)]
fn axis_weights(n: usize, out: usize) -> Vec<Option<(usize, usize, f64, f64)>> {
    let zoom = if out > 1 { (n as f64 - 1.0) / (out as f64 - 1.0) } else { 1.0 };
    (0..out)
        .map(|o| {
            let cc = o as f64 * zoom;
            if cc > n as f64 - 1.0 {
                return None;
            }
            let start = cc.floor();
            let t = cc - start;
            let w0 = 1.0 - t;
            let w1 = 1.0 - w0;
            let i0 = start as usize;
            // (past the last pixel SciPy's edge reads a mirrored one; its weight is 0 there)
            let i1 = if i0 + 1 < n { i0 + 1 } else { i0.saturating_sub(1) };
            Some((i0, i1, w0, w1))
        })
        .collect()
}

// ---------------------------------------------------------------- the words

/// Pieces of one label ("-" "10") that sit side by side, joined (in reading order: by the middle of their rows, then
/// from the left).
pub fn join_words(ws: &[Word]) -> Vec<Word> {
    let mut ws = ws.to_vec();
    // (total_cmp: a reader's position that is not a number goes last, where partial_cmp gave no order at all)
    ws.sort_by(|a, b| (a.y0 + a.y1).total_cmp(&(b.y0 + b.y1)).then(a.x0.total_cmp(&b.x0)));
    let mut out: Vec<Word> = Vec::new();
    for w in ws {
        let h = w.y1 - w.y0;
        if let Some(p) = out.last_mut()
            && ((p.y0 + p.y1) / 2.0 - (w.y0 + w.y1) / 2.0).abs() < h * 0.5
            && w.x0 - p.x1 < h * 0.8
            && w.x0 >= p.x0
        {
            p.text.push_str(&w.text);
            p.x1 = py_max(p.x1, w.x1);
            p.y0 = py_min(p.y0, w.y0);
            p.y1 = py_max(p.y1, w.y1);
        } else {
            out.push(w);
        }
    }
    out
}

fn regex(cell: &'static OnceLock<Regex>, pattern: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pattern).expect("a pattern of the tracer"))
}

/// A dB label's number: "-10", "+5", "−10 dB" (any dash), up to 6 digits each side of the point (a "label" of 300
/// nines read by the text reader set the axis to 1e300); None for anything else.
pub fn db_num(s: &str) -> Option<f64> {
    static DASH: OnceLock<Regex> = OnceLock::new();
    static UNIT: OnceLock<Regex> = OnceLock::new();
    static NUMBER: OnceLock<Regex> = OnceLock::new();
    let s = regex(&DASH, "[\u{2212}\u{2013}\u{2014}]").replace_all(s, "-");
    let s = regex(&UNIT, r"(?i)d?B$").replace(&s, "");
    regex(&NUMBER, r"^[+-]?\d{1,6}(\.\d{1,6})?$").is_match(&s).then(|| float_of(&s)).flatten()
}

/// An Hz label's number: "20", "1k", "1.5 kHz" (up to 6 digits each side of the point); None for anything else.
pub fn hz_num(s: &str) -> Option<f64> {
    static UNIT: OnceLock<Regex> = OnceLock::new();
    static NUMBER: OnceLock<Regex> = OnceLock::new();
    let s = regex(&UNIT, r"(?i)Hz$").replace(s, "");
    let m = regex(&NUMBER, r"^(\d{1,6}(?:\.\d{1,6})?)([kK]?)$").captures(&s)?;
    Some(float_of(&m[1])? * if m[2].is_empty() { 1.0 } else { 1000.0 })
}

/// The largest set of labels on one straight line (value against position), at least 2; None for fewer.
pub fn pairs_on_one_line(pairs: &[Pair]) -> Option<Vec<Pair>> {
    if pairs.len() < 2 {
        return None;
    }
    let gaps: Vec<f64> = pairs
        .windows(2)
        .map(|w| {
            let g = (w[1].p - w[0].p).abs();
            if g == 0.0 { f64::INFINITY } else { g }
        })
        .collect();
    let least = gaps.iter().copied().reduce(py_min).expect("2 pairs or more");
    let mut best: Option<Vec<Pair>> = None;
    for (i, a) in pairs.iter().enumerate() {
        for b in &pairs[i + 1..] {
            if a.v == b.v || a.p == b.p {
                continue;
            }
            let k = (b.v - a.v) / (b.p - a.p);
            let step = k.abs() * least;
            let tol = py_max(0.05, 0.2 * if step.is_finite() { step } else { (b.v - a.v).abs() });
            let inl: Vec<Pair> = pairs.iter().filter(|p| (a.v + k * (p.p - a.p) - p.v).abs() <= tol).cloned().collect();
            if best.as_ref().is_none_or(|b| inl.len() > b.len()) {
                best = Some(inl);
            }
        }
    }
    best.filter(|b| b.len() >= 2)
}

/// The dB labels beside the plot, matched to horizontal grid lines (the one nearest the plot on that side for each
/// line), keeping the largest set on one straight line.
pub fn db_pairs(words: &[Word], left: bool, h_lines: &[Line], frame: Frame) -> Option<Vec<Pair>> {
    let labs: Vec<(Word, f64, f64)> = join_words(words)
        .into_iter()
        .filter_map(|w| db_num(&w.text).map(|v| (v, w)))
        .map(|(v, w)| {
            let yc = (w.y0 + w.y1) / 2.0;
            (w, v, yc)
        })
        .collect();
    let hl = h_lines;
    let pairs: Vec<Pair> = if hl.len() >= 2 {
        let mut gaps: Vec<f64> = hl.windows(2).map(|l| l[1].pos - l[0].pos).collect();
        gaps.sort_by(f64::total_cmp);
        let gap = gaps[gaps.len() >> 1];
        let mut pairs = Vec::new();
        for l in hl {
            let mut c: Vec<&(Word, f64, f64)> =
                labs.iter().filter(|(_, _, yc)| (yc - l.pos).abs() < gap * 0.4).collect();
            if c.is_empty() {
                continue;
            }
            let key = |w: &Word| if left { frame.x0 as f64 - w.x1 } else { w.x0 - frame.x1 as f64 };
            c.sort_by(|a, b| key(&a.0).partial_cmp(&key(&b.0)).unwrap_or(std::cmp::Ordering::Equal));
            pairs.push(Pair { p: l.pos, v: c[0].1, w: c[0].0.clone() });
        }
        pairs
    } else {
        labs.into_iter().map(|(w, v, yc)| Pair { p: yc, v, w }).collect()
    };
    pairs_on_one_line(&pairs)
}

/// The frequency labels under the plot, matched to vertical grid lines (by centre, or by an end for labels shifted
/// inwards at the frame), keeping the longest run that increases left to right.
pub fn hz_pairs(words: &[Word], v_lines: &[Line]) -> Option<Vec<Pair>> {
    let labs: Vec<(Word, f64)> =
        join_words(words).into_iter().filter_map(|w| hz_num(&w.text).filter(|v| *v > 0.0).map(|v| (w, v))).collect();
    let vl = v_lines;
    let mut pairs: Vec<Pair> = Vec::new();
    if vl.len() >= 3 {
        // (the first nearest, as Python's min)
        let near = |x: f64| -> Line {
            *vl.iter().reduce(|best, l| if (l.pos - x).abs() < (best.pos - x).abs() { l } else { best }).expect("lines")
        };
        for (w, v) in labs {
            let xc = (w.x0 + w.x1) / 2.0;
            let mut l = Some(near(xc));
            if l.is_some_and(|l| (l.pos - xc).abs() > py_max(6.0, (w.x1 - w.x0) * 0.35)) {
                let (a, b) = (near(w.x0), near(w.x1));
                l = if (a.pos - w.x0).abs() < 6.0 {
                    Some(a)
                } else if (b.pos - w.x1).abs() < 6.0 {
                    Some(b)
                } else {
                    None
                };
            }
            if let Some(l) = l
                && !pairs.iter().any(|p| p.p == l.pos)
            {
                pairs.push(Pair { p: l.pos, v, w });
            }
        }
    } else {
        pairs = labs.into_iter().map(|(w, v)| Pair { p: (w.x0 + w.x1) / 2.0, v, w }).collect();
    }
    pairs.sort_by(|a, b| a.p.partial_cmp(&b.p).unwrap_or(std::cmp::Ordering::Equal));
    let n = pairs.len();
    let (mut len, mut prev) = (vec![1usize; n], vec![usize::MAX; n]);
    for i in 0..n {
        for j in 0..i {
            if pairs[j].v < pairs[i].v && len[j] + 1 > len[i] {
                (len[i], prev[i]) = (len[j] + 1, j);
            }
        }
    }
    // (the first longest, as Python's index of the max)
    let most = len.iter().copied().max()?;
    let mut i = len.iter().position(|&l| l == most)?;
    let mut run = Vec::new();
    loop {
        run.insert(0, pairs[i].clone());
        if prev[i] == usize::MAX {
            break;
        }
        i = prev[i];
    }
    (run.len() >= 2).then_some(run)
}
