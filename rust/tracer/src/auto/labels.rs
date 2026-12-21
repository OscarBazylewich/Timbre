//! The labels of the automatic read (trace_auto's labels part): the frequency labels under the grid and the dB labels
//! inside it at its left edge, read with the text reader in several treatments, each reading voting; the grid gives
//! the positions, the labels the values (the power of ten of the frequency axis, the dB of each grid line). dB labels
//! too small for the reader are read by comparing drawn numbers with the picture (drawn_labels). Then the six checks
//! of the axes and their words (read_once's first part, `axes`), and 1 Axes' note.

use std::sync::{Arc, OnceLock};

use base::text_reader::{ReadError, Word};
use eqset::py::{fmt_g, round_places};
use rayon::prelude::*;
use regex::Regex;
use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};

use super::digits::DrawnNumbers;
use super::ndimage::{line_fit, median_f64, percentile_f32, zoom_cubic};
use super::plot::{FULL_GRID, Found, Grid, find_plot};
use super::strip::{Strip, StripWord, Strips, Treatment};
use super::{
    DB_HIGHEST, DB_LOWEST, DB_MIN_SPAN, DB_STEPS, DB_TARGET_LOWEST, LABEL_COPIES, LABEL_TREATMENTS, LOGT, MIN_LABELS,
    Rules, SHARP_TREATMENTS, TICKS, TREATMENTS,
};
use crate::core_axes::{fmt_hz, py_max, sentences};
use crate::labels::{db_num, hz_num, join_words};
use crate::picture::Rgb;

/// drawn_labels' fonts (trace_auto.DRAWN_FONTS).
pub const DRAWN_FONTS: [&str; 4] = ["Arial", "Segoe UI", "Verdana", "Tahoma"];

/// One check of the automatic read: its name ("axes_…" or "trace_…": the tab where the user can correct it), whether
/// it passed, and the words the user reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    pub name: &'static str,
    pub ok: bool,
    pub reason: String,
}

impl Check {
    fn new(name: &'static str, ok: bool, reason: impl Into<String>) -> Check {
        Check { name, ok, reason: reason.into() }
    }
}

/// The kind of the website's entry the picture is for (auto_read's want): any (a picture of the user), a target or a
/// measurement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    Any,
    Target,
    Measurement,
}

// ---------------------------------------------------------------- the labels' numbers

/// Letters the text reader gives for digits of the website's font (a zero with a line through it, and 5, 1, 8).
fn loose(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'e' | 'o' | 'O' | 'Q' | '@' | 'ø' | 'Ø' => '0',
            's' | 'S' => '5',
            't' | 'l' | 'I' | 'i' | '|' => '1',
            'B' => '8',
            other => other,
        })
        .collect()
}

/// hz_num, and when that fails the same with the letters the text reader gives for the website's digits put back as
/// digits ("Ht" or "H2" at the end: "Hz"). (value, strict); a value of 0 counts as none, as in 1.7.17.
pub fn hz_loose(s: &str) -> (Option<f64>, bool) {
    if let Some(v) = hz_num(s).filter(|v| *v != 0.0) {
        return (Some(v), true);
    }
    static PARTS: OnceLock<Regex> = OnceLock::new();
    let parts = PARTS.get_or_init(|| Regex::new(r"^(.+?)([kK]?)((?:H[zZt2])?)$").expect("a pattern of the tracer"));
    let Some(m) = parts.captures(s) else { return (None, false) };
    (hz_num(&format!("{}{}", loose(&m[1]), &m[2])).filter(|v| *v != 0.0), false)
}

/// db_num, else the same with the loose letters as digits.
pub fn db_loose(s: &str) -> Option<f64> {
    db_num(s).or_else(|| db_num(&loose(s)))
}

/// join_words for each copy of a part by itself (the copies are at one place).
pub fn join_copies(ws: &[StripWord]) -> Vec<Word> {
    let mut copies: Vec<usize> = ws.iter().map(|w| w.copy).collect();
    copies.sort_unstable();
    copies.dedup();
    let mut out = Vec::new();
    for i in copies {
        let one: Vec<Word> = ws.iter().filter(|w| w.copy == i).map(|w| w.word.clone()).collect();
        out.extend(join_words(&one));
    }
    out
}

pub fn labels_ok(agree: usize, against: usize) -> bool {
    agree >= MIN_LABELS && against as f64 <= agree as f64 / 3.0
}

// ---------------------------------------------------------------- the frequency labels

/// A frequency label read: its value, the middle of its box, how many readings gave it, the word, whether it read
/// as a number with no loose letter, and (in a vote) the tick it voted at.
#[derive(Clone, Debug, PartialEq)]
pub struct HzLabel {
    pub v: f64,
    pub x: f64,
    pub n: usize,
    pub w: Word,
    pub strict: bool,
    pub tick: Option<f64>,
}

/// The frequency labels' vote: the power of ten that won (`shift`; None: no label near a tick), its ticks, the ticks
/// of the other powers (`against`), its labels, the labels at no tick, and the treatments read.
#[derive(Clone, Debug, PartialEq)]
pub struct HzVotes {
    pub shift: Option<i64>,
    pub agree: Vec<f64>,
    pub against: usize,
    pub words: Vec<HzLabel>,
    pub other: Vec<HzLabel>,
    pub tries: usize,
}

/// The distinct ticks of labels.
fn ticks_of(ls: &[HzLabel]) -> Vec<f64> {
    let mut t: Vec<f64> = ls.iter().filter_map(|q| q.tick).collect();
    t.sort_by(f64::total_cmp);
    t.dedup();
    t
}

/// The frequency labels against the ticks: each label near a tick votes for the power of ten that its value gives
/// against that tick (`seen` in the order the labels were first read).
pub fn votes(seen: &[HzLabel], a: f64, b: f64, rules: &Rules) -> HzVotes {
    // (the powers in the order they were first voted for: the first of the most ticks wins)
    let mut agree: Vec<(i64, Vec<HzLabel>)> = Vec::new();
    let mut other = Vec::new();
    let tol_px = py_max(3.0, 0.012 * 3.0 * b);
    for s in seen {
        // the tick nearest the label's centre ("20Hz" and "20kHz" sit inside the grid's ends: their own tolerance)
        let lf = (s.x - a) / b;
        let i = LOGT
            .iter()
            .enumerate()
            .fold(0, |best, (t, l)| if (l - lf).abs() < (LOGT[best] - lf).abs() { t } else { best });
        let off = (lf - LOGT[i]).abs() * b;
        let lim = tol_px * if i == 0 || i == TICKS.len() - 1 { 4.0 } else { 1.0 };
        let ratio = (s.v / TICKS[i]).log10();
        if off <= lim && (ratio - ratio.round_ties_even()).abs() < 0.02 {
            let k = ratio.round_ties_even() as i64;
            let q = HzLabel { tick: Some(TICKS[i]), ..s.clone() };
            match agree.iter_mut().find(|(p, _)| *p == k) {
                Some((_, v)) => v.push(q),
                None => agree.push((k, vec![q])),
            }
        } else {
            other.push(s.clone());
        }
    }
    if agree.is_empty() {
        return HzVotes { shift: None, agree: Vec::new(), against: 0, words: Vec::new(), other, tries: 0 };
    }
    // (the "k" of a label not read: "1k" to "20k" were read as "1" to "20" and voted for a thousandth, a real dark
    // page as JPEG 60. They are labels of the vote three powers higher when that has K_LOST ticks or more and they
    // are all at 1 kHz or higher)
    let mut powers: Vec<i64> = agree.iter().map(|(p, _)| *p).collect();
    powers.sort_unstable_by(|a, b| b.cmp(a));
    for k in powers {
        let Some(lo) = agree.iter().position(|(p, _)| *p == k - 3) else { continue };
        let Some(hi) = agree.iter().position(|(p, _)| *p == k) else { continue };
        if rules.k_lost > 0
            && ticks_of(&agree[hi].1).len() >= rules.k_lost
            && agree[lo].1.iter().all(|q| q.tick.is_some_and(|t| t >= 1000.0))
        {
            let (_, low) = agree.remove(lo);
            let hi = agree.iter().position(|(p, _)| *p == k).expect("the higher vote");
            agree[hi].1.extend(low);
        }
    }
    let win = agree
        .iter()
        .enumerate()
        .fold(0, |best, (i, (_, v))| if ticks_of(v).len() > ticks_of(&agree[best].1).len() { i } else { best });
    let against = agree.iter().enumerate().filter(|(i, _)| *i != win).map(|(_, (_, v))| ticks_of(v).len()).sum();
    let (shift, words) = agree.swap_remove(win);
    HzVotes { shift: Some(shift), agree: ticks_of(&words), against, words, other, tries: 0 }
}

/// The frequency labels under the grid, compared with the ticks (votes): each treatment in turn until 4 ticks
/// agree, then once more from LABELS_UP of the grid's width higher (light gray labels 4 rows under light lines were
/// taken for the lines' ends, a real page).
pub fn read_hz(rgb: &Rgb, strips: &dyn Strips, grid: &Grid, rules: &Rules) -> Result<HzVotes, ReadError> {
    let (a, b) = (grid.fit.a, grid.fit.b);
    let h = py_max(16.0, 0.07 * 3.0 * b);
    let mut seen: Vec<((i64, u64), HzLabel)> = Vec::new();
    let labels = |seen: &[((i64, u64), HzLabel)]| -> Vec<HzLabel> { seen.iter().map(|(_, l)| l.clone()).collect() };
    let mut good = votes(&[], a, b, rules);
    let mut tries = 0;
    for up in [0.0, rules.labels_up * 3.0 * b] {
        for (k, how) in TREATMENTS {
            tries += 1;
            let k = k * 600.0 / py_max(rules.small_grid, 3.0 * b);
            let y1 = grid.y1 as f64;
            let strip = Strip {
                x0: a - 0.12 * b,
                y0: y1 + 1.0 - up,
                x1: a + 3.12 * b,
                y1: y1 + h - up,
                k: py_max(1.0, k),
                how,
                copies: 1,
            };
            let ws: Vec<Word> = strips.read(rgb, strip)?.into_iter().map(|w| w.word).collect();
            for w in join_words(&ws) {
                let (Some(v), strict) = hz_loose(&w.text) else { continue };
                let xc = (w.x0 + w.x1) / 2.0;
                let key = ((xc / 4.0).round_ties_even() as i64, v.to_bits());
                match seen.iter_mut().find(|(k, _)| *k == key) {
                    Some((_, l)) => l.n += 1,
                    None => seen.push((key, HzLabel { v, x: xc, n: 1, w, strict, tick: None })),
                }
            }
            good = votes(&labels(&seen), a, b, rules);
            good.tries = tries;
            if good.agree.len() >= 4 {
                return Ok(good);
            }
        }
        if good.shift.is_some() {
            break;
        }
    }
    Ok(good)
}

// ---------------------------------------------------------------- the dB labels

/// A dB label read at a grid row: the row (p), its value, the word, whether it read as a number with no loose
/// letter, and how many readings gave it.
#[derive(Clone, Debug, PartialEq)]
pub struct Cand {
    pub p: f64,
    pub v: f64,
    pub w: Word,
    pub strict: bool,
    pub n: usize,
}

/// The dB axis the labels give: dB = v0 + k × row, from the rows that agree (`pairs`, one reading each, at least 2),
/// `step` dB a grid line; `against`: rows whose reading doesn't agree; `rows`: the rows read. With fewer than 2 rows
/// that agree, `pairs` is empty and `single` the reading of the one row read (None for none, or rows that don't agree).
/// `drawn`: the drawn numbers' score and lead, for an axis read from them.
#[derive(Clone, Debug, PartialEq)]
pub struct DbFit {
    pub pairs: Vec<Cand>,
    pub step: f64,
    pub against: usize,
    pub k: f64,
    pub v0: f64,
    pub rows: usize,
    pub single: Option<Cand>,
    pub wrong: Vec<Cand>,
    pub tries: usize,
    pub drawn: Option<(f64, f64)>,
}

/// The vote of each dB grid row: the values read there the most times (a strict reading before a loose one with the
/// same count), the rows in the order first read.
pub fn row_votes(cands: &[Cand]) -> Vec<Vec<usize>> {
    let mut rows: Vec<(i64, Vec<usize>)> = Vec::new();
    for (i, q) in cands.iter().enumerate() {
        let r = q.p.round_ties_even() as i64;
        match rows.iter_mut().find(|(k, _)| *k == r) {
            Some((_, v)) => v.push(i),
            None => rows.push((r, vec![i])),
        }
    }
    rows.into_iter()
        .map(|(_, qs)| {
            let top = qs.iter().map(|&i| cands[i].n).max().unwrap_or(0);
            let mut win: Vec<usize> = qs.into_iter().filter(|&i| cands[i].n == top).collect();
            if win.len() > 1 && win.iter().any(|&i| cands[i].strict) {
                win.retain(|&i| cands[i].strict);
            }
            win
        })
        .collect()
}

/// dB = v0 + step × (rows from a label): the step (DB_STEPS: always falling downwards, a label read wrongly must not
/// make a rising axis) and start that the most grid rows agree with. Each row has one vote (row_votes): it agrees when
/// all of its vote agrees, it is against when its vote has a strict reading that does not agree (a reading only the
/// loose letters make a number is never against: the reader gave "oos" for "65"; rows against with one and the same
/// value count once: the reader gave "64" at two rows under four right labels, a real page at 75 % size).
pub fn db_fit(cands: &[Cand], gap: f64, rules: &Rules) -> DbFit {
    let rows = row_votes(cands);
    // (pairs, step, against)
    let mut best: Option<(Vec<usize>, f64, usize)> = None;
    for win in &rows {
        for &c in win {
            let c = &cands[c];
            for step in DB_STEPS {
                let f = |p: f64| c.v + step * (p - c.p) / gap;
                let (mut agree, mut wrong) = (Vec::new(), Vec::<f64>::new());
                for qs in &rows {
                    let ok: Vec<usize> = qs
                        .iter()
                        .copied()
                        .filter(|&i| (f(cands[i].p) - cands[i].v).abs() < 0.26 * step.abs())
                        .collect();
                    if ok.len() == qs.len() {
                        // (the first of the most readings)
                        agree.push(ok.iter().copied().fold(ok[0], |b, i| if cands[i].n > cands[b].n { i } else { b }));
                    } else if qs.iter().any(|i| !ok.contains(i) && cands[*i].strict) {
                        let v = qs
                            .iter()
                            .filter(|i| !ok.contains(i) && cands[**i].strict)
                            .map(|&i| cands[i].v)
                            .fold(f64::INFINITY, |m, v| if v < m { v } else { m });
                        wrong.push(v);
                    }
                }
                let against = if rules.same_once {
                    let mut d: Vec<u64> = wrong.iter().map(|v| (v + 0.0).to_bits()).collect();
                    d.sort_unstable();
                    d.dedup();
                    d.len()
                } else {
                    wrong.len()
                };
                let better = match &best {
                    None => true,
                    Some((p, _, a)) => (agree.len(), -(against as i64)) > (p.len(), -(*a as i64)),
                };
                if better {
                    agree.sort_by(|&x, &y| cands[x].p.total_cmp(&cands[y].p));
                    best = Some((agree, step, against));
                }
            }
        }
    }
    let nan = f64::NAN;
    match best {
        Some((pairs, step, against)) if pairs.len() >= 2 => {
            let ps: Vec<f64> = pairs.iter().map(|&i| cands[i].p).collect();
            let vs: Vec<f64> = pairs.iter().map(|&i| cands[i].v).collect();
            let (v0, k) = line_fit(&ps, &vs, None).unwrap_or((nan, nan));
            let pr: Vec<Cand> = pairs.iter().map(|&i| cands[i].clone()).collect();
            DbFit {
                wrong: cands.iter().filter(|q| !pr.contains(q)).cloned().collect(),
                pairs: pr,
                step,
                against,
                k,
                v0,
                rows: rows.len(),
                single: None,
                tries: 0,
                drawn: None,
            }
        }
        _ => {
            let one = if rows.len() == 1 && rows[0].len() == 1 { Some(cands[rows[0][0]].clone()) } else { None };
            DbFit {
                pairs: Vec::new(),
                step: nan,
                against: 0,
                k: nan,
                v0: nan,
                rows: rows.len(),
                single: one,
                wrong: cands.to_vec(),
                tries: 0,
                drawn: None,
            }
        }
    }
}

/// The dB labels inside the grid at its left edge (each one just above its grid line). First the strip of all labels
/// (TREATMENTS); when that does not give labels that pass (labels_ok), each label's part by itself (LABEL_TREATMENTS,
/// LABEL_COPIES copies side by side), then each label's part with its grid line in its middle (some websites write the
/// label on its line), then both with the edges made stronger. All readings vote, for each grid row (db_fit). When
/// the reader's labels still don't pass: the numbers drawn (drawn_labels), unless the reader read a number that
/// differs from their axis. None when the grid has fewer than 3 dB grid lines.
pub fn read_db(
    rgb: &Rgb,
    strips: &dyn Strips,
    grid: &Grid,
    rules: &Rules,
    drawn: Option<&DrawnNumbers>,
) -> Result<Option<DbFit>, ReadError> {
    let mut lines: Vec<f64> = grid.hy.iter().map(|q| q.0).collect();
    lines.sort_by(f64::total_cmp);
    if lines.len() < 3 {
        return Ok(None);
    }
    let mut diffs: Vec<f64> = lines.windows(2).map(|w| w[1] - w[0]).collect();
    let gap = median_f64(&mut diffs);
    let (x0, x1) = (grid.x0, grid.x1);
    let xb = x0 + 0.07 * (x1 - x0);
    // (each value read at a row, in the order first read, with its count)
    let mut seen: Vec<((i64, u64), Cand)> = Vec::new();
    let take = |seen: &mut Vec<((i64, u64), Cand)>, ws: Vec<StripWord>| {
        // (one reading of the text reader: each value read at a row counts once)
        let mut got: Vec<((i64, u64), Cand)> = Vec::new();
        for w in join_copies(&ws) {
            let Some(v) = db_loose(&w.text) else { continue };
            let yc = (w.y0 + w.y1) / 2.0;
            let below: Vec<f64> = lines.iter().copied().filter(|r| -0.2 * gap < r - yc && r - yc < 0.6 * gap).collect();
            let Some(&r) = below.iter().reduce(|best, r| if (r - yc).abs() < (best - yc).abs() { r } else { best })
            else {
                continue;
            };
            let strict = db_num(&w.text).is_some();
            // (+ 0.0: "-0" and "0" are one reading, as 1.7.17's dict keys count them)
            let key = (r.round_ties_even() as i64, (v + 0.0).to_bits());
            match got.iter_mut().find(|(k, _)| *k == key) {
                Some((_, q)) => q.strict = q.strict || strict,
                None => got.push((key, Cand { p: r, v, w, strict, n: 0 })),
            }
        }
        for (key, q) in got {
            match seen.iter_mut().find(|(k, _)| *k == key) {
                Some((_, s)) => {
                    s.n += 1;
                    s.strict = s.strict || q.strict;
                }
                None => seen.push((key, Cand { n: 1, ..q })),
            }
        }
    };
    let cands = |seen: &[((i64, u64), Cand)]| -> Vec<Cand> { seen.iter().map(|(_, c)| c.clone()).collect() };
    let done = |b: &DbFit| labels_ok(b.pairs.len(), b.against);
    let scale = |k: f64| py_max(1.0, k * 600.0 / py_max(rules.small_grid, x1 - x0));
    let mut tries = 0;
    let mut best = None;
    for (k, how) in TREATMENTS {
        tries += 1;
        let strip = Strip { x0: x0 + 1.0, y0: grid.y0 as f64, x1: xb, y1: grid.y1 as f64, k: scale(k), how, copies: 1 };
        take(&mut seen, strips.read(rgb, strip)?);
        let b = db_fit(&cands(&seen), gap, rules);
        let ok = done(&b);
        best = Some(b);
        if ok {
            break;
        }
    }
    let mut best = best.expect("a reading of each treatment");
    if !done(&best) {
        let sharp: &[(f64, Treatment)] = if rules.sharp { &SHARP_TREATMENTS } else { &[] };
        'parts: for (lo, hi, ways) in
            [(0.7, 0.0, &LABEL_TREATMENTS[..]), (0.5, 0.5, &LABEL_TREATMENTS[..]), (0.7, 0.0, sharp), (0.5, 0.5, sharp)]
        {
            for &(k, how) in ways {
                tries += 1;
                for &r in &lines {
                    let strip = Strip {
                        x0: x0 + 1.0,
                        y0: r - lo * gap,
                        x1: xb,
                        y1: r + hi * gap,
                        k: scale(k),
                        how,
                        copies: LABEL_COPIES,
                    };
                    take(&mut seen, strips.read(rgb, strip)?);
                }
                best = db_fit(&cands(&seen), gap, rules);
                if done(&best) {
                    break 'parts;
                }
            }
        }
    }
    if !done(&best)
        && let Some(d) = drawn_labels(grid, &lines, gap, rules, drawn)
    {
        // (one number of the reader that differs from the drawn axis: the drawn axis is not taken. Its own labels
        // are no second opinion, so labels_ok's one against for each three would let it win against the reader)
        let differs = seen.iter().any(|(_, q)| q.strict && (d.v0 + d.k * q.p - q.v).abs() >= 0.26 * d.step.abs());
        if !differs {
            best = d;
        }
    }
    best.tries = tries;
    Ok(Some(best))
}

// ---------------------------------------------------------------- the drawn numbers

/// SciPy's next_fast_len(n, real=True): the smallest number of 2, 3 and 5 only, n or more.
fn next_fast_len(n: usize) -> usize {
    let mut m = n.max(1);
    loop {
        let mut r = m;
        for p in [2, 3, 5] {
            while r.is_multiple_of(p) {
                r /= p;
            }
        }
        if r == 1 {
            return m;
        }
        m += 1;
    }
}

/// A 2-D FFT of fh × fw complex values, one way.
struct Fft2 {
    fh: usize,
    fw: usize,
    rows: Arc<dyn Fft<f64>>,
    cols: Arc<dyn Fft<f64>>,
}

impl Fft2 {
    fn new(fh: usize, fw: usize, inverse: bool) -> Fft2 {
        let mut planner = FftPlanner::new();
        let (rows, cols) = if inverse {
            (planner.plan_fft_inverse(fw), planner.plan_fft_inverse(fh))
        } else {
            (planner.plan_fft_forward(fw), planner.plan_fft_forward(fh))
        };
        Fft2 { fh, fw, rows, cols }
    }

    fn columns(&self, data: &mut [Complex<f64>]) {
        let mut col = vec![Complex::new(0.0, 0.0); self.fh];
        for x in 0..self.fw {
            for y in 0..self.fh {
                col[y] = data[y * self.fw + x];
            }
            self.cols.process(&mut col);
            for y in 0..self.fh {
                data[y * self.fw + x] = col[y];
            }
        }
    }

    /// Of values that are 0 past their first `rows` rows: the rows, then the columns.
    fn forward(&self, data: &mut [Complex<f64>], rows: usize) {
        self.rows.process(&mut data[..rows * self.fw]);
        self.columns(data);
    }

    /// The columns, then only the first `rows` rows (the others aren't needed).
    fn inverse(&self, data: &mut [Complex<f64>], rows: usize) {
        self.columns(data);
        self.rows.process(&mut data[..rows * self.fw]);
    }
}

/// The parts above each grid line, ready to be compared with drawn numbers: their FFTs, two parts in one (the first
/// as the real values, the second as the imaginary ones: their correlations with a real number come back as the real
/// and imaginary parts), and their sums for each box.
struct Parts {
    r: usize,
    h: usize,
    w: usize,
    fh: usize,
    fw: usize,
    spectra: Vec<Vec<Complex<f64>>>,
    /// The sums of each part's values and of their squares from its top left corner (a row and a column of zeros
    /// first).
    i1: Vec<Vec<f64>>,
    i2: Vec<Vec<f64>>,
    forward: Fft2,
    inverse: Fft2,
}

/// NumPy's float32 sum (pairwise, in blocks of 8 running sums).
fn f32_sum(a: &[f32]) -> f32 {
    let n = a.len();
    if n < 8 {
        let mut res = -0.0f32;
        for &x in a {
            res += x;
        }
        res
    } else if n <= 128 {
        let mut r: [f32; 8] = a[..8].try_into().expect("8 numbers");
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
        f32_sum(&a[..n2]) + f32_sum(&a[n2..])
    }
}

impl Parts {
    fn new(stack: &[Vec<f32>], h: usize, w: usize) -> Parts {
        let (fh, fw) = (next_fast_len(h), next_fast_len(w));
        let forward = Fft2::new(fh, fw, false);
        let inverse = Fft2::new(fh, fw, true);
        let integral = |a: &[f32], square: bool| -> Vec<f64> {
            let mut s = vec![0f64; (h + 1) * (w + 1)];
            for y in 0..h {
                for x in 0..w {
                    let v = if square { f64::from(a[y * w + x] * a[y * w + x]) } else { f64::from(a[y * w + x]) };
                    s[(y + 1) * (w + 1) + x + 1] = v;
                }
            }
            // (the sums down, then across, as NumPy's cumsum(1).cumsum(2))
            for y in 1..=h {
                for x in 0..=w {
                    s[y * (w + 1) + x] += s[(y - 1) * (w + 1) + x];
                }
            }
            for y in 0..=h {
                for x in 1..=w {
                    s[y * (w + 1) + x] += s[y * (w + 1) + x - 1];
                }
            }
            s
        };
        let spectra = stack
            .chunks(2)
            .map(|two| {
                let mut c = vec![Complex::new(0.0, 0.0); fh * fw];
                for y in 0..h {
                    for x in 0..w {
                        let im = two.get(1).map_or(0.0, |b| f64::from(b[y * w + x]));
                        c[y * fw + x] = Complex::new(f64::from(two[0][y * w + x]), im);
                    }
                }
                forward.forward(&mut c, h);
                c
            })
            .collect();
        Parts {
            r: stack.len(),
            h,
            w,
            fh,
            fw,
            spectra,
            i1: stack.iter().map(|a| integral(a, false)).collect(),
            i2: stack.iter().map(|a| integral(a, true)).collect(),
            forward,
            inverse,
        }
    }

    /// The correlation of one drawn number (`t`, th × tw) at each place of each part: (rows of places down, places
    /// across) for each part. A place with next to no ink has 0 (there the division made a high score of rounding
    /// errors, and a graph with no dB labels got an axis).
    fn matches(&self, t: &[f32], th: usize, tw: usize) -> Vec<Vec<f64>> {
        let size = t.len();
        // (the number less its mean, and its energy, in float32 as NumPy works them out)
        let mean = f32_sum(t) / size as f32;
        let t0: Vec<f32> = t.iter().map(|v| v - mean).collect();
        let sq: Vec<f32> = t0.iter().map(|v| v * v).collect();
        let energy = f64::from(f32_sum(&sq));
        let mut ft = vec![Complex::new(0.0, 0.0); self.fh * self.fw];
        for y in 0..th {
            for x in 0..tw {
                ft[y * self.fw + x] = Complex::new(f64::from(t0[y * tw + x]), 0.0);
            }
        }
        self.forward.forward(&mut ft, th);
        let (ph, pw) = (self.h - th + 1, self.w - tw + 1);
        let norm = (self.fh * self.fw) as f64;
        let ww = self.w + 1;
        let mut out = Vec::with_capacity(self.r);
        for (k, spectrum) in self.spectra.iter().enumerate() {
            let mut prod: Vec<Complex<f64>> = spectrum.iter().zip(&ft).map(|(a, b)| a * b.conj()).collect();
            self.inverse.inverse(&mut prod, ph);
            for (half, i) in [2 * k, 2 * k + 1].into_iter().enumerate().filter(|(_, i)| *i < self.r) {
                let (i1, i2) = (&self.i1[i], &self.i2[i]);
                let boxed = |s: &[f64], y: usize, x: usize| {
                    s[(y + th) * ww + x + tw] - s[y * ww + x + tw] - s[(y + th) * ww + x] + s[y * ww + x]
                };
                let mut m = vec![0f64; ph * pw];
                for y in 0..ph {
                    for x in 0..pw {
                        let b1 = boxed(i1, y, x);
                        let var = boxed(i2, y, x) - b1 * b1 / size as f64;
                        let c = prod[y * self.fw + x];
                        let num = if half == 0 { c.re } else { c.im } / norm;
                        m[y * pw + x] = if var < 0.0025 * size as f64 { 0.0 } else { num / (var * energy).sqrt() };
                    }
                }
                out.push(m);
            }
        }
        out
    }
}

/// A possible dB axis of drawn_labels and its score: its top line's dB, the dB a grid line, the rows that have a
/// label, the dB at each row, and the look (font and size) of its labels (None: each label its own best one).
struct Mark<'a> {
    score: f64,
    top: i64,
    step: i64,
    rows: &'a [usize],
    vals: &'a [i64],
    look: Option<usize>,
}

/// The dB axis read with no text reader, for labels too small for it (6 px high on a real page at 75 % size: the
/// reader gave "EPZ" and "ss"): numbers drawn in DRAWN_FONTS are compared with the part above each grid line (the
/// largest normalized correlation at any place in the part), and each possible axis has the mean of its labels'
/// scores. The axes: 5 or 10 dB for each grid line, the top line at 10 to 140 dB, a label at each line or at each
/// second one, nothing under -40 dB. The best axis is taken when DRAWN allows it. None without drawn numbers, or when
/// a label of the best axis is not drawn or is larger than its part.
pub fn drawn_labels(
    grid: &Grid,
    lines: &[f64],
    gap: f64,
    rules: &Rules,
    drawn: Option<&DrawnNumbers>,
) -> Option<DbFit> {
    let (limit_score, limit_lead) = rules.drawn?;
    if lines.len() < 3 {
        return None;
    }
    let drawer = drawn?.drawer()?;
    let (x0, x1) = (grid.x0, grid.x1);
    let high = 5i64.max((0.011 * (x1 - x0)).round_ties_even() as i64);
    let up: usize = if high <= 10 {
        3
    } else if high <= 16 {
        2
    } else {
        1
    };
    let (px0, ph, pw) = ((x0 as i64) + 2, (1.25 * gap) as i64, (x0 + 0.07 * (x1 - x0)) as i64 - (x0 as i64) - 2);
    if ph < 6 || pw < 8 {
        return None;
    }
    let (ph, pw) = (ph as usize, pw as usize);
    let at: Vec<i64> = lines.iter().map(|l| ((l - lines[0]) / gap).round_ties_even() as i64).collect();
    let off = lines.iter().zip(&at).map(|(l, k)| ((l - lines[0]) / gap - *k as f64).abs()).fold(0.0, f64::max);
    let mut distinct = at.clone();
    distinct.sort_unstable();
    distinct.dedup();
    if off > 0.15 || distinct.len() < at.len() {
        return None; // (a line between two grid lines: the parts of two lines would hold the same label)
    }
    let d = &grid.d;
    let (w, h) = (grid.width as i64, grid.height as i64);
    let tops: Vec<i64> = lines.iter().map(|r| (r - 0.75 * gap) as i64).collect();
    let mut stack = Vec::with_capacity(tops.len());
    for &t in &tops {
        let mut a = vec![0f32; ph * pw];
        for yy in 0..ph as i64 {
            let y = t + yy;
            if y < 0 || y >= h {
                continue;
            }
            for xx in 0..pw as i64 {
                let x = px0 + xx;
                if x >= 0 && x < w {
                    a[(yy * pw as i64 + xx) as usize] = d[(y * w + x) as usize];
                }
            }
        }
        let top = py_max(30.0, f64::from(percentile_f32(&mut a.clone(), 99.5))) as f32;
        let a: Vec<f32> = a.iter().map(|v| (v / top).clamp(0.0, 1.0)).collect();
        let (z, _, _) = zoom_cubic(&a, pw, ph, up as f64);
        stack.push(z.iter().map(|v| v.clamp(0.0, 1.0)).collect::<Vec<f32>>());
    }
    let (hh, ww) =
        ((ph as f64 * up as f64).round_ties_even() as usize, (pw as f64 * up as f64).round_ties_even() as usize);
    let parts = Parts::new(&stack, hh, ww);
    let r = parts.r;
    // (top, step, rows, values)
    let mut axes: Vec<(i64, i64, Vec<usize>, Vec<i64>)> = Vec::new();
    for step in [5i64, 10] {
        for top in (10..=140).step_by(5) {
            let vals: Vec<i64> = at.iter().map(|k| top - step * k).collect();
            if vals.iter().copied().min().unwrap_or(0) < -40 {
                continue;
            }
            for (every, first) in [(1i64, 0i64), (2, 0), (2, 1)] {
                let rows: Vec<usize> = (0..r).filter(|&i| at[i] % every == first).collect();
                if rows.len() >= 3 {
                    axes.push((top, step, rows, vals.clone()));
                }
            }
        }
    }
    let mut values: Vec<i64> = axes.iter().flat_map(|(_, _, rows, vals)| rows.iter().map(|&i| vals[i])).collect();
    values.sort_unstable();
    values.dedup();
    let sizes: Vec<u32> = ((6.max(high - 2))..(high + 9)).map(|n| (up as i64 * n) as u32).collect();
    let looks: Vec<(&str, u32)> = DRAWN_FONTS.iter().flat_map(|f| sizes.iter().map(move |&px| (*f, px))).collect();
    // score[value][look][row]
    let score: Vec<Vec<Vec<f64>>> = values
        .par_iter()
        .map(|v| {
            looks
                .iter()
                .map(|&(font, px)| match drawer.number(&v.to_string(), font, px) {
                    Some(t) if t.height <= hh && t.width <= ww => parts
                        .matches(&t.values(), t.height, t.width)
                        .iter()
                        .map(|m| m.iter().copied().fold(f64::NEG_INFINITY, f64::max))
                        .collect(),
                    _ => vec![0.0; r],
                })
                .collect()
        })
        .collect();
    if score.iter().flatten().flatten().all(|&s| s == 0.0) {
        return None;
    }
    let col = |v: i64| values.binary_search(&v).expect("a value of an axis");
    let mut marks: Vec<Mark> = Vec::new();
    for (top, step, rows, vals) in &axes {
        let nl = looks.len();
        let mut by = vec![0f64; nl];
        for &i in rows {
            for (n, b) in by.iter_mut().enumerate() {
                *b += score[col(vals[i])][n][i];
            }
        }
        for b in &mut by {
            *b /= rows.len() as f64;
        }
        if rules.drawn_one_look {
            let best = by.iter().enumerate().fold(0, |b, (n, v)| if *v > by[b] { n } else { b });
            marks.push(Mark { score: by[best], top: *top, step: *step, rows, vals, look: Some(best) });
        } else {
            let mut sum = 0.0;
            for &i in rows {
                sum += score[col(vals[i])].iter().map(|l| l[i]).fold(f64::NEG_INFINITY, f64::max);
            }
            marks.push(Mark { score: sum / rows.len() as f64, top: *top, step: *step, rows, vals, look: None });
        }
    }
    marks.sort_by(|a, b| b.score.total_cmp(&a.score));
    let best = &marks[0];
    let lead = best.score - marks.iter().find(|q| (q.top, q.step) != (best.top, best.step)).map_or(0.0, |q| q.score);
    if best.score < limit_score || lead < limit_lead {
        return None;
    }
    let mut pairs = Vec::new();
    for &i in best.rows {
        let v = best.vals[i];
        // (without one look for the axis: each label in its own best look)
        let look = best.look.unwrap_or_else(|| {
            let s = &score[col(v)];
            (0..looks.len()).fold(0, |b, n| if s[n][i] > s[b][i] { n } else { b })
        });
        let (font, px) = looks[look];
        // (a number larger than the part, as the scores leave out: no drawn axis, as for a number not drawn. 1.7.17's
        // NumPy raised an error there, and the dB label check said "Couldn't read dB labels. Windows OCR returned an
        // error")
        let t = drawer.number(&v.to_string(), font, px).filter(|t| t.height <= hh && t.width <= ww)?;
        let m = &parts.matches(&t.values(), t.height, t.width)[i];
        let pw_places = ww - t.width + 1;
        let first = m.iter().enumerate().fold(0, |b, (j, s)| if *s > m[b] { j } else { b });
        let (y, x) = ((first / pw_places) as f64, (first % pw_places) as f64);
        let upf = up as f64;
        let w = Word {
            text: v.to_string(),
            x0: px0 as f64 + x / upf,
            x1: px0 as f64 + (x + t.width as f64) / upf,
            y0: tops[i] as f64 + y / upf,
            y1: tops[i] as f64 + (y + t.height as f64) / upf,
        };
        pairs.push(Cand { p: lines[i], v: v as f64, w, strict: true, n: 1 });
    }
    let ps: Vec<f64> = pairs.iter().map(|q| q.p).collect();
    let vs: Vec<f64> = pairs.iter().map(|q| q.v).collect();
    let (v0, k) = line_fit(&ps, &vs, None)?;
    Some(DbFit {
        pairs,
        step: -(best.step as f64),
        against: 0,
        k,
        v0,
        rows: lines.len(),
        single: None,
        wrong: Vec::new(),
        tries: 0,
        drawn: Some((best.score, lead)),
    })
}

// ---------------------------------------------------------------- the checks of the axes

fn count(n: usize, one: &str, more: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { more })
}

/// "3 frequency labels match the grid, and 1 doesn't." (a count of one in the singular; `more`: words after "the
/// grid"). Not ok (labels_ok): "Only 2 ... Need at least 3 matching labels.", or with too many against, "... Too many
/// mismatched labels."
pub fn agree_words(n: usize, m: usize, what: &str, more: &str, ok: bool) -> String {
    let mut s = count(n, &format!("{what} label matches"), &format!("{what} labels match")) + " the grid" + more;
    if m > 0 {
        s += &format!(", and {m} {}'t.", if m == 1 { "doesn" } else { "don" });
    } else {
        s += ".";
    }
    if ok {
        s
    } else if n < MIN_LABELS {
        format!("Only {s} Need at least {MIN_LABELS} matching labels.")
    } else {
        s + " Too many mismatched labels."
    }
}

/// axes_db_range for the dB axis lo to hi: usual for a graph of an IEM or headphone (DB_LOWEST to DB_HIGHEST), or
/// with `target`, for a graph of a target (from DB_TARGET_LOWEST: a website shows a target around 0 dB).
pub fn db_range_check(lo: f64, hi: f64, target: bool) -> Check {
    let lowest = if target { DB_TARGET_LOWEST } else { DB_LOWEST };
    let usual = DB_MIN_SPAN <= hi - lo && lowest <= lo && hi <= DB_HIGHEST;
    let more = if usual {
        ""
    } else if target {
        " Unusual range for a target graph."
    } else {
        " Unusual range for an IEM or headphone graph."
    };
    Check::new("axes_db_range", usual, format!("Detected dB range is {} to {} dB.{more}", fmt_g(lo), fmt_g(hi)))
}

/// 1 Axes' note after the automatic read: with both range checks passed and the dB axis (lo, hi), "Axes: 20 Hz to
/// 20 kHz, -10 to 30 dB"; else the reasons of the two checks.
pub fn axes_words(checks: &[Check], db_axis: Option<(f64, f64)>) -> String {
    let got: Vec<&Check> = checks.iter().filter(|c| c.name == "axes_hz_range" || c.name == "axes_db_range").collect();
    match db_axis {
        Some((lo, hi)) if got.len() == 2 && got.iter().all(|c| c.ok) => {
            format!("Axes: 20 Hz to 20 kHz, {} to {} dB", fmt_g(lo), fmt_g(hi))
        }
        _ => sentences(&got.iter().map(|c| c.reason.as_str()).collect::<Vec<_>>()),
    }
}

/// Why labels weren't read, as the words after "Couldn't read … labels." (_read_labels' why_not): "" with no text
/// reader at all; the reader's "unavailable" words as a sentence of their own; a fixed sentence for its other errors.
pub fn why_not(e: &ReadError) -> String {
    match e {
        ReadError::Unavailable(words) => {
            let why = base::words::strip(words);
            if why.is_empty() {
                return String::new();
            }
            let mut chars = why.chars();
            let first: String = chars.next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
            let end = if why.ends_with(['.', '!', '?']) { "" } else { "." };
            format!(" {first}{}{end}", chars.as_str())
        }
        ReadError::Failed(_) => " Windows OCR returned an error".to_owned(),
    }
}

/// dB at a row of the picture: from the labels' fit (v0 + k × row), or from one label and 5 dB a grid line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DbAt {
    Fit { v0: f64, k: f64 },
    One { v: f64, p: f64, slope: f64 },
}

impl DbAt {
    pub fn at(&self, p: f64) -> f64 {
        match *self {
            DbAt::Fit { v0, k } => v0 + k * p,
            DbAt::One { v, p: at, slope } => v + slope * (p - at),
        }
    }

    /// dB a picture row.
    pub fn slope(&self) -> f64 {
        match *self {
            DbAt::Fit { k, .. } => k,
            DbAt::One { slope, .. } => slope,
        }
    }
}

/// What the automatic read found of the axes (read_once's first part): the grid (or why none), the checks of the
/// axes, the crop to keep (the grid with its labels below and a small margin: x0, y0, x1, y1), the labels read, the
/// frequency axis (f1, f2 at the first and last tick, the power of ten k10), the dB grid rows (sorted), the dB at a
/// row, the dB axis (lo, hi) at the bottom and top rows, the labels used (the green boxes, in the picture's
/// coordinates), and 1 Axes' note.
#[derive(Clone, Debug)]
pub struct Axes {
    pub found: Found,
    pub checks: Vec<Check>,
    pub crop: Option<(usize, usize, usize, usize)>,
    pub hz: Option<HzVotes>,
    pub db: Option<DbFit>,
    pub k10: f64,
    pub f1: f64,
    pub f2: f64,
    pub rows: Vec<f64>,
    pub db_at: Option<DbAt>,
    pub db_axis: Option<(f64, f64)>,
    pub label_words: Vec<Word>,
    pub note: String,
}

impl Axes {
    /// The axis values as the read puts them in the boxes: f1, f2 and, with a dB axis, d1 (top row) and d2 (bottom).
    pub fn values(&self) -> (String, String, Option<(String, String)>) {
        let d = match (self.db_at, self.rows.as_slice()) {
            (Some(at), [first, .., last]) => {
                Some((fmt_g(round_places(at.at(*first), 2)), fmt_g(round_places(at.at(*last), 2))))
            }
            _ => None,
        };
        (fmt_g(self.f1), fmt_g(self.f2), d)
    }
}

/// The axes of a picture of a graph from a CrinGraph website: the grid found, the labels read (`strips`: None, no
/// text reader), the checks axes_plot, axes_grid, axes_hz_labels, axes_hz_range, axes_db_labels and axes_db_range
/// with their words (only axes_plot when no grid is found), and 1 Axes' note. `want`: the kind of the website's
/// entry (a target: the dB axis of a graph of a target).
pub fn axes(rgb: &Rgb, strips: Option<&dyn Strips>, want: Want, rules: &Rules, drawn: Option<&DrawnNumbers>) -> Axes {
    let found = find_plot(rgb, rules);
    let mut out = Axes {
        found: found.clone(),
        checks: Vec::new(),
        crop: None,
        hz: None,
        db: None,
        k10: 1.0,
        f1: 20.0,
        f2: 20000.0,
        rows: Vec::new(),
        db_at: None,
        db_axis: None,
        label_words: Vec::new(),
        note: String::new(),
    };
    let Found::Grid(grid) = &found else {
        let why = match found {
            Found::None { why: super::Why::Grid, .. } => "No graph grid found",
            _ => "Grid lines don't match the expected graph layout",
        };
        out.checks.push(Check::new("axes_plot", false, why));
        return out;
    };
    let (w, h) = (rgb.width as i64, rgb.height as i64);
    let fit = &grid.fit;
    let pw = grid.x1 - grid.x0;
    let (mx, below) = (0.05 * pw, py_max(18.0, 0.07 * pw));
    let cx0 = ((grid.x0 - mx) as i64).max(0);
    let cy0 = ((grid.y0 as f64 - 0.04 * pw) as i64).max(0);
    let cx1 = w.min((grid.x1 + mx).ceil() as i64 + 1);
    let cy1 = h.min((grid.y1 as f64 + below).ceil() as i64 + 1);
    out.crop = Some((cx0 as usize, cy0 as usize, cx1 as usize, cy1 as usize));
    let checks = &mut out.checks;
    checks.push(Check::new(
        "axes_plot",
        true,
        format!("The app found the graph in the image. Its grid is {} pixels wide.", pw.round_ties_even()),
    ));
    let lim = py_max(1.0, 0.002 * pw);
    let good_lines = fit.resid.iter().filter(|&&e| e <= lim).count();
    let grid_ok = (fit.hits >= FULL_GRID || fit.few) && fit.err <= lim;
    checks.push(Check::new(
        "axes_grid",
        grid_ok,
        if grid_ok {
            format!("{} of 25 frequency grid lines are in the positions of a graph from the website.", fit.hits)
        } else {
            format!("Found only {good_lines} of 25 expected frequency grid lines")
        },
    ));

    // the labels (on the whole picture: the positions are those of find_plot), each axis in its own try: an error at
    // the dB labels does not lose the frequency labels
    let (hz, hz_not) = match strips.map(|s| read_hz(rgb, s, grid, rules)) {
        None => (None, Some(String::new())),
        Some(Ok(v)) => (Some(v), None),
        Some(Err(e)) => (None, Some(why_not(&e))),
    };
    let (db, db_not) = match strips.map(|s| read_db(rgb, s, grid, rules, drawn)) {
        None => (None, Some(String::new())),
        Some(Ok(v)) => (v, None),
        Some(Err(e)) => (None, Some(why_not(&e))),
    };
    let shift = hz.as_ref().and_then(|v| v.shift);
    let (n_agree, n_against) = match (&hz, shift) {
        (Some(v), Some(_)) => (v.agree.len(), v.against),
        _ => (0, 0),
    };
    let hz_ok = labels_ok(n_agree, n_against);
    if let Some(why) = &hz_not {
        checks.push(Check::new("axes_hz_labels", false, format!("Couldn't read frequency labels.{why}")));
    } else if n_agree == 0 {
        checks.push(Check::new("axes_hz_labels", false, "Couldn't read frequency labels. Try a larger image."));
    } else {
        checks.push(Check::new("axes_hz_labels", hz_ok, agree_words(n_agree, n_against, "frequency", "", hz_ok)));
    }
    let k10 = match shift {
        Some(s) if hz_ok => 10f64.powf(s as f64),
        _ => 1.0,
    };
    let (f1, f2) = (20.0 * k10, 20000.0 * k10);
    if !hz_ok {
        // (no words: the check fails only with axes_hz_labels, which fails before it and gives the cause)
        checks.push(Check::new("axes_hz_range", false, ""));
    } else if shift == Some(0) {
        checks.push(Check::new("axes_hz_range", true, "The frequency axis is 20 Hz to 20 kHz."));
    } else {
        checks.push(Check::new(
            "axes_hz_range",
            false,
            format!("Detected frequency range is {} to {}; expected 20 Hz to 20 kHz", fmt_hz(f1), fmt_hz(f2)),
        ));
    }

    let mut rows: Vec<f64> = grid.hy.iter().map(|q| q.0).collect();
    rows.sort_by(f64::total_cmp);
    let mut db_at = None;
    let mut db_words: Vec<Word> = Vec::new();
    match &db {
        Some(d) if d.pairs.len() >= 2 => {
            db_at = Some(DbAt::Fit { v0: d.v0, k: d.k });
            db_words = d.pairs.iter().map(|q| q.w.clone()).collect();
            let ok = labels_ok(d.pairs.len(), d.against);
            let more = format!(" ({} dB per grid line)", fmt_g(d.step.abs()));
            checks.push(Check::new("axes_db_labels", ok, agree_words(d.pairs.len(), d.against, "dB", &more, ok)));
        }
        Some(DbFit { single: Some(q), .. }) if rows.len() >= 2 => {
            let mut diffs: Vec<f64> = rows.windows(2).map(|w| w[1] - w[0]).collect();
            let gap = median_f64(&mut diffs);
            db_at = Some(DbAt::One { v: q.v, p: q.p, slope: -5.0 / gap });
            db_words = vec![q.w.clone()];
            checks.push(Check::new("axes_db_labels", false, "Only one dB label read; assumed 5 dB per grid line"));
        }
        Some(d) if d.rows >= 2 => {
            checks.push(Check::new("axes_db_labels", false, "Detected dB labels don't match each other"));
        }
        _ => match &db_not {
            Some(why) => checks.push(Check::new("axes_db_labels", false, format!("Couldn't read dB labels.{why}"))),
            None => checks.push(Check::new("axes_db_labels", false, "Couldn't read dB labels. Try a larger image.")),
        },
    }
    let mut db_axis = None;
    match db_at {
        Some(at) if rows.len() >= 2 => {
            // (+ 0.0: no "-0")
            let lo = round_places(at.at(rows[rows.len() - 1]), 2) + 0.0;
            let hi = round_places(at.at(rows[0]), 2) + 0.0;
            db_axis = Some((lo, hi));
            checks.push(db_range_check(lo, hi, want == Want::Target));
        }
        _ => {
            db_at = None;
            // (no words: the check fails only with axes_db_labels, which fails before it and gives the cause)
            checks.push(Check::new("axes_db_range", false, ""));
        }
    }
    out.label_words = hz.iter().flat_map(|v| v.words.iter().map(|q| q.w.clone())).chain(db_words).collect();
    out.note = axes_words(&out.checks, db_axis);
    out.hz = hz;
    out.db = db;
    (out.k10, out.f1, out.f2) = (k10, f1, f2);
    out.rows = rows;
    out.db_at = db_at;
    out.db_axis = db_axis;
    out
}
