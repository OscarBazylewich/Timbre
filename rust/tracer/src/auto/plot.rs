//! The graph in the picture (trace_auto.find_plot, plot_with and their helpers): the grid of a CrinGraph graph, in a
//! picture of the graph alone or of the whole page. The website's 25 frequency grid lines (2, 3, 4, 5, 6, 8, 10, 15
//! in each decade, and 20 kHz) are found by their pattern, also when the grid has no line at 20 Hz and 20 kHz
//! (FAINT_ENDS) or only FEW_TICKS of them; the dB grid lines by their constant distance. The background is the colour
//! inside the grid (a second pass when that isn't the picture's most common colour, and other common colours when no
//! grid is found).
//!
//! Numbers follow NumPy's types: each pixel's distance from the background, the filters and the medians in float32,
//! the fits in float64.

use std::sync::Arc;

use super::ndimage::{
    f32_of, line_fit, median_f32, median_f64, median_filter, median_of_columns, median_of_rows, uniform_down,
};
use super::{ALL_ENDS, LOGT, Rules};
use crate::core_axes::py_max;
use crate::picture::Rgb;

/// Line positions found in a profile past this count: not a graph (the fit's time grows with the cube of the count).
pub const MAX_PEAKS: usize = 150;
/// A grid with a line at this many of the 25 ticks or more is a whole grid (auto_read's axes_grid; under it only a
/// grid of few lines passes).
pub const FULL_GRID: usize = 22;
/// heavy_fit weighs the lines by their heights only when a line is more than this many pixels from its place.
const HEAVY_ERR: f64 = 1.0;
/// other_backgrounds: a colour on this share of the picture or more.
const OTHER_BG_SHARE: f64 = 0.05;
/// weak_ticks: a weak peak this share of the 8th highest strong peak.
const WEAK_TICK: f64 = 0.1;

/// A line position in a profile: its place between pixels (the centroid of its peak) and its height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Peak {
    pub x: f64,
    pub h: f64,
}

/// The frequency ticks fitted to line positions: x = a + b × log10(f / 20) (a: the column of 20 Hz, 3b of 20 kHz
/// from it); `hits` ticks with a line, `extra` lines between the ends at no tick, the largest miss `err` and each
/// tick's miss `resid`; `few`: a grid with a line at some of the ticks only (few_lines).
#[derive(Clone, Debug, PartialEq)]
pub struct Fit {
    pub a: f64,
    pub b: f64,
    pub hits: usize,
    pub extra: i64,
    pub err: f64,
    pub resid: Vec<f64>,
    pub few: bool,
}

/// A grid found: the columns of 20 Hz and 20 kHz (x0, x1), the rows where the frequency grid lines start and end
/// (y0, y1), the fit, the column peaks (vx), the dB grid lines (hy: [(row, height)]), the background (the colour
/// inside the grid), the noise of the column profile, and each pixel's distance from the background (d, float32,
/// rows top first).
#[derive(Clone, Debug)]
pub struct Grid {
    pub x0: f64,
    pub x1: f64,
    pub y0: usize,
    pub y1: usize,
    pub fit: Fit,
    pub vx: Vec<Peak>,
    pub hy: Vec<(f64, f64)>,
    pub bg: [f64; 3],
    pub noise: f64,
    pub d: Arc<Vec<f32>>,
    pub width: usize,
    pub height: usize,
}

/// Why no grid was found: no grid of lines at all, or lines that don't make the website's ticks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    Grid,
    Ticks,
}

/// What find_plot found: the grid, or why none (`n`: the lines it had, for the record).
#[derive(Clone, Debug)]
pub enum Found {
    Grid(Box<Grid>),
    None { why: Why, n: usize },
}

impl Found {
    pub fn grid(&self) -> Option<&Grid> {
        match self {
            Found::Grid(g) => Some(g),
            Found::None { .. } => None,
        }
    }
}

/// What a test may put in place of a step's answer, as the Python tests replace a function (the app has none).
pub trait Steps: Send + Sync {
    /// The grid's fit as plot_with made it, each pass in turn.
    fn fit(&self, fit: Fit) -> Fit {
        fit
    }
    /// The dB grid lines as plot_with found them, each pass in turn.
    fn rows(&self, rows: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
        rows
    }
}

// ---------------------------------------------------------------- small parts

/// The every-second pixels (rows and columns) of a part of the picture, as NumPy's rgb[::2, ::2].
fn sampled(rgb: &Rgb, x0: usize, x1: usize, y0: usize, y1: usize) -> impl Iterator<Item = [u8; 3]> + '_ {
    (y0..y1).step_by(2).flat_map(move |y| (x0..x1).step_by(2).map(move |x| rgb.at(x, y)))
}

/// The mean of the pixels of one key (exact: whole numbers summed in float64, then divided).
fn mean_of(rgb: &Rgb, part: (usize, usize, usize, usize), key: impl Fn([u8; 3]) -> bool) -> [f64; 3] {
    let (mut sum, mut n) = ([0u64; 3], 0u64);
    for p in sampled(rgb, part.0, part.1, part.2, part.3).filter(|p| key(*p)) {
        for i in 0..3 {
            sum[i] += u64::from(p[i]);
        }
        n += 1;
    }
    sum.map(|s| s as f64 / n as f64)
}

/// The most common colour of a part of the picture (16 levels on each channel, every second pixel), as the average
/// of its pixels. The whole picture: `background(rgb, None)`.
pub fn background(rgb: &Rgb, part: Option<(usize, usize, usize, usize)>) -> [f64; 3] {
    let part = part.unwrap_or((0, rgb.width, 0, rgb.height));
    let key = |p: [u8; 3]| (usize::from(p[0] >> 4) << 8) | (usize::from(p[1] >> 4) << 4) | usize::from(p[2] >> 4);
    let mut count = vec![0u64; 4096];
    for p in sampled(rgb, part.0, part.1, part.2, part.3) {
        count[key(p)] += 1;
    }
    // (the first bin of the most pixels, as NumPy's argmax)
    let k = count.iter().enumerate().fold(0, |best, (i, &c)| if c > count[best] { i } else { best });
    mean_of(rgb, part, |p| key(p) == k)
}

/// The next most common colours of a picture (4 levels on each channel, every second pixel; at most OTHER_BGS of
/// them, each on OTHER_BG_SHARE of the pixels or more and over OWN_BG levels from bg and from each other), the most
/// common first.
pub fn other_backgrounds(rgb: &Rgb, bg: [f64; 3], rules: &Rules) -> Vec<[f64; 3]> {
    let key = |p: [u8; 3]| (usize::from(p[0] >> 2) << 12) | (usize::from(p[1] >> 2) << 6) | usize::from(p[2] >> 2);
    let mut count = vec![0u64; 1 << 18];
    let mut total = 0u64;
    for p in sampled(rgb, 0, rgb.width, 0, rgb.height) {
        count[key(p)] += 1;
        total += 1;
    }
    let mut order: Vec<usize> = (0..count.len()).filter(|&k| count[k] > 0).collect();
    // (most first; NumPy's argsort reversed puts the higher key first among equal counts)
    order.sort_by(|&a, &b| count[b].cmp(&count[a]).then(b.cmp(&a)));
    let mut out: Vec<[f64; 3]> = Vec::new();
    for &k in order.iter().take(8) {
        if (count[k] as f64) < OTHER_BG_SHARE * total as f64 || out.len() >= rules.other_bgs {
            break;
        }
        let c = mean_of(rgb, (0, rgb.width, 0, rgb.height), |p| key(p) == k);
        let far = |o: &[f64; 3]| (0..3).map(|i| (c[i] - o[i]).abs()).fold(f64::NEG_INFINITY, f64::max) > rules.own_bg;
        if far(&bg) && out.iter().all(far) {
            out.push(c);
        }
    }
    out
}

/// Each pixel's distance from colour c, in float32 as NumPy works it out (the channels' squares summed in turn).
pub fn distance(rgb: &Rgb, c: [f64; 3]) -> Vec<f32> {
    let c = c.map(|v| v as f32);
    rgb.data
        .as_chunks::<3>()
        .0
        .iter()
        .map(|p| {
            let (r, g, b) = (f32::from(p[0]) - c[0], f32::from(p[1]) - c[1], f32::from(p[2]) - c[2]);
            (r * r + g * g + b * b).sqrt()
        })
        .collect()
}

/// How much each pixel stands out from both neighbours 2 columns away (across a vertical line; NumPy's roll wraps
/// at the picture's sides).
fn ridge_across(d: &[f32], w: usize, h: usize) -> Vec<f32> {
    let mut out = vec![0f32; d.len()];
    for y in 0..h {
        let row = &d[y * w..y * w + w];
        for x in 0..w {
            let (a, b) = (row[(x + w - 2) % w], row[(x + 2) % w]);
            out[y * w + x] = row[x] - a.max(b);
        }
    }
    out
}

/// (start, end) of each run of true values (end not included).
pub fn runs(mask: &[bool]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, &m) in mask.iter().enumerate() {
        match (m, start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                out.push((s, i));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        out.push((s, mask.len()));
    }
    out
}

/// Local maxima of a profile at `thr` or over (compared in float32), each placed between pixels at the centroid of
/// its part over 0, `half` values each side.
pub fn peaks(p: &[f32], thr: f64, half: usize) -> Vec<Peak> {
    let thr = f32_of(thr);
    let n = p.len();
    let mut out = Vec::new();
    for i in 1..n.saturating_sub(1) {
        if p[i] >= thr && p[i] >= p[i - 1] && p[i] > p[i + 1] {
            let (a, b) = (i.saturating_sub(half), (i + half + 1).min(n));
            let (mut num, mut den) = (0f64, 0f32);
            for (j, &v) in p.iter().enumerate().take(b).skip(a) {
                let w = v.max(0.0);
                num += f64::from(w) * j as f64;
                den += w;
            }
            out.push(Peak { x: num / f64::from(den), h: f64::from(p[i]) });
        }
    }
    out
}

/// The noise of a profile (the median of its size, as a standard deviation).
fn noise_of(p: &[f32]) -> f64 {
    let mut abs: Vec<f32> = p.iter().map(|v| v.abs()).collect();
    f64::from(median_f32(&mut abs)) * 1.4826
}

/// The heights of peaks, highest first.
fn heights(px: &[Peak]) -> Vec<f64> {
    let mut hs: Vec<f64> = px.iter().map(|q| q.h).collect();
    hs.sort_by(|a, b| b.total_cmp(a));
    hs
}

/// The peaks of a profile that are grid lines: over the noise, and at least a quarter of the 8th highest.
pub fn strong_peaks(p: &[f32], floor: f64) -> (Vec<Peak>, f64) {
    let noise = noise_of(p);
    let mut px = peaks(p, py_max(floor, 4.0 * noise), 2);
    let hs = heights(&px);
    if hs.len() >= 8 {
        px.retain(|q| q.h >= 0.25 * hs[7]);
    }
    (px, noise)
}

/// The tick nearest each of `pred` among xs: (its index, the distance), the first nearest.
fn nearest(pred: f64, xs: &[f64]) -> (usize, f64) {
    let mut best = (0, f64::INFINITY);
    for (i, &x) in xs.iter().enumerate() {
        let d = (pred - x).abs();
        if d < best.1 {
            best = (i, d);
        }
    }
    best
}

/// The frequency ticks of a CrinGraph graph among line positions xs: x = a + b × log10(f / 20). ends: the ticks
/// (their places in TICKS) that the first and the last line of the grid may be. extra: the most lines between the
/// ends that are no tick (None: any number, each takes half a tick from the score). None with fewer than `least`
/// ticks, or under 2 of them when the fit is made finer.
pub fn tick_fit(xs: &[f64], min_span: f64, ends: &[(usize, usize)], least: usize, extra: Option<i64>) -> Option<Fit> {
    let mut xs = xs.to_vec();
    xs.sort_by(f64::total_cmp);
    let n = xs.len();
    // (score, hits, extra, a, b)
    let mut best: Option<(f64, usize, i64, f64, f64)> = None;
    let mut pred = [0f64; 25];
    for &(m, last) in ends {
        let part = (LOGT[last] - LOGT[m]) / 3.0;
        for i in 0..n {
            for j in (i + 1..n).rev() {
                let span = (xs[j] - xs[i]) / part;
                if span < min_span {
                    break;
                }
                let tol = py_max(1.5, span * 0.004);
                for (t, p) in pred.iter_mut().enumerate() {
                    *p = xs[i] + span / 3.0 * (LOGT[t] - LOGT[m]);
                }
                let hits = pred.iter().filter(|&&p| nearest(p, &xs).1 <= tol).count();
                let inside = xs.iter().filter(|&&x| x > xs[i] + tol && x < xs[j] - tol).count() as i64;
                let gone = inside - (hits as i64 - 2);
                if extra.is_some_and(|e| gone > e) {
                    continue;
                }
                let score = hits as f64 - 0.5 * gone.max(0) as f64;
                if best.is_none_or(|b| score > b.0) {
                    best = Some((score, hits, gone, pred[0], span / 3.0));
                }
            }
        }
    }
    let (_, hits, gone, mut a, mut b) = best?;
    if hits < least {
        return None;
    }
    let mut ok_x = Vec::new();
    let mut ok_t = Vec::new();
    for _ in 0..2 {
        ok_x.clear();
        ok_t.clear();
        for &lt in LOGT.iter() {
            let (k, d) = nearest(a + b * lt, &xs);
            if d <= py_max(1.5, b * 0.012) {
                ok_x.push(xs[k]);
                ok_t.push(lt);
            }
        }
        if ok_x.len() < 2 {
            return None;
        }
        (a, b) = line_fit(&ok_t, &ok_x, None)?;
    }
    let resid: Vec<f64> = ok_t.iter().zip(&ok_x).map(|(t, x)| (a + b * t - x).abs()).collect();
    let err = resid.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    Some(Fit { a, b, hits: ok_x.len(), extra: gone, err, resid, few: false })
}

/// The ticks of a fit within `tol` of a line among xs, for each line: whether one is, and which (the first nearest).
fn at_ticks(fit: &Fit, xs: &[f64], tol: f64) -> Vec<Option<usize>> {
    let ticks: Vec<f64> = LOGT.iter().map(|t| fit.a + fit.b * t).collect();
    xs.iter()
        .map(|&x| {
            let (k, d) = nearest(x, &ticks);
            (d <= tol).then_some(k)
        })
        .collect()
}

/// A grid with a line at some of the ticks only (under 22): FEW_TICKS or more of the line positions xs are at ticks
/// of the fit, and no other line is between the first and the last of those. (The website draws 11 to 16 of the 25
/// lines in a graph about 700 px wide, and one website draws 12 at every size.)
pub fn few_lines(fit: &Fit, xs: &[f64], rules: &Rules) -> bool {
    let mut xs = xs.to_vec();
    xs.sort_by(f64::total_cmp);
    if fit.hits >= FULL_GRID || xs.is_empty() {
        return false;
    }
    let tol = py_max(1.5, 3.0 * fit.b * 0.004);
    let at = at_ticks(fit, &xs, tol);
    let mut ticks: Vec<usize> = at.iter().flatten().copied().collect();
    ticks.sort_unstable();
    ticks.dedup();
    if ticks.len() < rules.few_ticks {
        return false;
    }
    let found: Vec<f64> = xs.iter().zip(&at).filter(|(_, a)| a.is_some()).map(|(x, _)| *x).collect();
    let (lo, hi) = (found[0], found[found.len() - 1]);
    !xs.iter().zip(&at).any(|(&x, a)| a.is_none() && x > lo && x < hi)
}

/// For each tick of a fit: the line nearest it among xs (first nearest) when within the fit's reach.
fn reach(fit: &Fit, xs: &[f64]) -> Vec<(usize, usize)> {
    LOGT.iter()
        .enumerate()
        .filter_map(|(t, lt)| {
            let (k, d) = nearest(fit.a + fit.b * lt, xs);
            (d <= py_max(1.5, fit.b * 0.012)).then_some((t, k))
        })
        .collect()
}

/// The fit with a and b from its lines once more, each line weighted by its height (px: the lines). (In a JPEG of a
/// real page the grid's light lines were found 1.5 to 3 px from their places and its heavy lines within 0.5 px.)
/// Only when a line is over HEAVY_ERR pixels from its place, with HEAVY_LINES lines or more over 2 decades; err and
/// resid stay those of the lines alike.
pub fn heavy_fit(fit: &Fit, px: &[Peak], rules: &Rules) -> Fit {
    if rules.heavy_lines == 0 || px.len() < 2 || fit.err <= HEAVY_ERR {
        return fit.clone();
    }
    let xs: Vec<f64> = px.iter().map(|q| q.x).collect();
    let ok = reach(fit, &xs);
    let ts: Vec<f64> = ok.iter().map(|&(t, _)| LOGT[t]).collect();
    let spread =
        ts.iter().copied().fold(f64::NEG_INFINITY, f64::max) - ts.iter().copied().fold(f64::INFINITY, f64::min);
    if ok.len() < rules.heavy_lines || spread < 2.0 {
        return fit.clone();
    }
    let hs: Vec<f64> = ok.iter().map(|&(_, k)| px[k].h).collect();
    let top = hs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let ws: Vec<f64> = hs.iter().map(|h| h / top).collect();
    let ys: Vec<f64> = ok.iter().map(|&(_, k)| xs[k]).collect();
    match line_fit(&ts, &ys, Some(&ws)) {
        Some((a, b)) => Fit { a, b, ..fit.clone() },
        None => fit.clone(),
    }
}

/// The fit with err and resid from each line's three columns when a line is off by more than the grid check's limit
/// and they are smaller so (peaks measures five columns: in a JPEG of a dark page a light line beside a noise peak
/// was found 2.9 px from its place, by its three columns 0.4 px). With fewer such lines than the fit has: the fit.
pub fn narrow_err(fit: &Fit, p: &[f32], thr: f64, rules: &Rules) -> Fit {
    if !rules.narrow || fit.err <= py_max(1.0, 0.002 * 3.0 * fit.b) {
        return fit.clone();
    }
    let xs: Vec<f64> = peaks(p, thr, 1).iter().map(|q| q.x).collect();
    if xs.is_empty() {
        return fit.clone();
    }
    let lim = py_max(1.5, 3.0 * fit.b * 0.004);
    let d: Vec<f64> = LOGT.iter().map(|t| nearest(fit.a + fit.b * t, &xs).1).filter(|&d| d <= lim).collect();
    let most = d.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if d.len() < fit.hits || most >= fit.err {
        return fit.clone();
    }
    Fit { err: most, resid: d, ..fit.clone() }
}

/// tick_fit once more with the weak peaks of the profile p at the fit's ticks: a peak over the noise and WEAK_TICK of
/// the 8th highest of the strong peaks px, 1 pixel or 0.2 % of the grid's width or nearer to a tick that has no
/// strong peak. The new fit when it has more ticks and its error is within that distance, else the fit.
pub fn weak_ticks(p: &[f32], px: &[Peak], noise: f64, fit: &Fit, min_span: f64, ends: &[(usize, usize)]) -> Fit {
    let hs = heights(px);
    if fit.hits >= LOGT.len() || hs.len() < 8 {
        return fit.clone();
    }
    let tol = py_max(1.0, 0.002 * 3.0 * fit.b);
    let ticks: Vec<f64> = LOGT.iter().map(|t| fit.a + fit.b * t).collect();
    let have: Vec<f64> = px.iter().map(|q| q.x).collect();
    let thr = py_max(py_max(1.0, 4.0 * noise), WEAK_TICK * hs[7]);
    let more: Vec<f64> = peaks(p, thr, 2)
        .into_iter()
        .map(|q| q.x)
        .filter(|&x| nearest(x, &ticks).1 <= tol && nearest(x, &have).1 > tol)
        .collect();
    if more.is_empty() {
        return fit.clone();
    }
    let all: Vec<f64> = have.iter().chain(&more).copied().collect();
    match tick_fit(&all, min_span, ends, 15, None) {
        Some(new) if new.hits > fit.hits && new.err <= py_max(tol, fit.err) => new,
        _ => fit.clone(),
    }
}

/// The dB grid lines among row peaks: the strong ones at one constant distance. [(row, height)] with the rows from a
/// straight-line fit (fitted again with the peaks near the median distance from the first fit only), or [] when
/// there is no such set. Peaks under 3 rows from the first of them are one line (a line of 3 rows in a JPEG gave 2
/// or 3 peaks of nearly one height).
pub fn uniform_rows(py: &[(f64, f64)], rules: &Rules) -> Vec<(f64, f64)> {
    let mut sorted = py.to_vec();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut groups: Vec<Vec<(f64, f64)>> = Vec::new();
    for q in sorted {
        match groups.last_mut() {
            Some(g) if q.0 - g[0].0 < 3.0 => g.push(q),
            _ => groups.push(vec![q]),
        }
    }
    let one: Vec<(f64, f64)> = groups
        .iter()
        .map(|g| {
            let (mut num, mut den) = (0.0, 0.0);
            for q in g {
                num += q.0 * q.1;
            }
            for q in g {
                den += q.1;
            }
            (num / den, g.iter().map(|q| q.1).fold(f64::NEG_INFINITY, py_max))
        })
        .collect();
    let mut hs: Vec<f64> = one.iter().map(|q| q.1).collect();
    hs.sort_by(|a, b| b.total_cmp(a));
    if hs.len() < 3 {
        return Vec::new();
    }
    let mut st: Vec<(f64, f64)> = one.iter().copied().filter(|q| q.1 >= 0.4 * hs[2]).collect();
    st.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    // (a weak line between two grid lines that is just strong enough: once more without the weakest peak, WEAK_ROWS
    // times at most)
    for _ in 0..=rules.weak_rows {
        let out = one_distance(&st);
        if !out.is_empty() || st.len() <= 3 {
            return out;
        }
        // (the first weakest, as Python's min)
        let weakest = st.iter().enumerate().fold(0, |best, (i, q)| if q.1 < st[best].1 { i } else { best });
        st.remove(weakest);
    }
    Vec::new()
}

/// uniform_rows for the peaks st, sorted by row.
fn one_distance(st: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let pos: Vec<f64> = st.iter().map(|q| q.0).collect();
    let mut diffs: Vec<f64> = pos.windows(2).map(|w| w[1] - w[0]).collect();
    let mut gap = median_f64(&mut diffs);
    if gap.is_nan() || gap < 4.0 {
        return Vec::new();
    }
    let mut idx: Vec<f64> = Vec::new();
    let mut p0 = 0.0;
    for _ in 0..2 {
        idx = pos.iter().map(|p| ((p - pos[0]) / gap).round_ties_even()).collect();
        let mut distinct = idx.clone();
        distinct.sort_by(f64::total_cmp);
        distinct.dedup();
        if distinct.len() < 2 {
            return Vec::new();
        }
        let Some((a, k)) = line_fit(&idx, &pos, None) else { return Vec::new() };
        (gap, p0) = (k, a);
    }
    if gap < 4.0 {
        return Vec::new();
    }
    // (a level line between two grid lines is a row peak too, and it moved all the rows: fit again with only the
    // peaks near the median distance from the first fit)
    let res: Vec<f64> = pos.iter().zip(&idx).map(|(p, i)| p - (p0 + gap * i)).collect();
    let mut sorted = res.clone();
    let mid = median_f64(&mut sorted);
    let inl: Vec<bool> = res.iter().map(|r| (r - mid).abs() <= py_max(1.0, 0.05 * gap)).collect();
    let n_in = inl.iter().filter(|&&b| b).count();
    let mut in_idx: Vec<f64> = idx.iter().zip(&inl).filter(|(_, b)| **b).map(|(i, _)| *i).collect();
    in_idx.sort_by(f64::total_cmp);
    in_idx.dedup();
    if n_in < inl.len() && n_in >= 3 && in_idx.len() >= 2 {
        let xi: Vec<f64> = idx.iter().zip(&inl).filter(|(_, b)| **b).map(|(i, _)| *i).collect();
        let yi: Vec<f64> = pos.iter().zip(&inl).filter(|(_, b)| **b).map(|(p, _)| *p).collect();
        if let Some((a, k)) = line_fit(&xi, &yi, None) {
            (gap, p0) = (k, a);
        }
        if gap < 4.0 {
            return Vec::new();
        }
    }
    let keep: Vec<(f64, f64)> = st
        .iter()
        .zip(&idx)
        .filter(|(q, i)| (p0 + gap * **i - q.0).abs() <= py_max(1.0, 0.1 * gap))
        .map(|(q, i)| (p0 + gap * i, q.1))
        .collect();
    if keep.len() < 3 { Vec::new() } else { keep }
}

// ---------------------------------------------------------------- the graph in the picture

/// plot_with, and when that finds no grid, plot_with for each of the picture's next most common colours as the
/// background (a small graph in a page of the website: the page was 249 and the graph 255, the background their mix,
/// and no grid was found).
pub fn find_plot(rgb: &Rgb, rules: &Rules) -> Found {
    let plot = plot_with(rgb, None, rules);
    if matches!(plot, Found::Grid(_)) || rgb.width.min(rgb.height) < 40 {
        return plot;
    }
    for c in other_backgrounds(rgb, background(rgb, None), rules) {
        let again = plot_with(rgb, Some(c), rules);
        if matches!(again, Found::Grid(_)) {
            return again;
        }
    }
    plot
}

/// The grid of a CrinGraph graph in a picture (the whole page, or the graph only), from the background `bg` when it
/// is known (plot_with calls itself with the colour inside the grid when that is not the picture's most common
/// colour). It never panics, for a picture of any size.
pub fn plot_with(rgb: &Rgb, bg: Option<[f64; 3]>, rules: &Rules) -> Found {
    let (w, h) = (rgb.width, rgb.height);
    let min_len = 40usize.max((h as f64 * 0.15) as usize);
    let no = |why, n| Found::None { why, n };
    if h < min_len || w < 40 {
        return no(Why::Grid, 0);
    }
    let own = bg.is_some();
    let bg = bg.unwrap_or_else(|| background(rgb, None));
    let d = distance(rgb, bg);
    let rv = ridge_across(&d, w, h);
    let smooth = 21;
    let m = uniform_down(&rv, w, h, smooth);
    let mut tmp = m.clone();
    let mid = median_f32(&mut tmp);
    for (t, v) in tmp.iter_mut().zip(&m) {
        *t = (v - mid).abs();
    }
    let noise = f64::from(median_f32(&mut tmp)) * 1.4826;
    let thr = f32_of(py_max(1.2, 4.0 * noise));
    let on: Vec<bool> = m.iter().map(|&v| v > thr).collect();
    let column = |x: usize, y0: usize, y1: usize| -> Vec<bool> { (y0..y1).map(|y| on[y * w + x]).collect() };
    let cols: Vec<usize> = (2..w.saturating_sub(2))
        .filter(|&x| {
            let c = column(x, 0, h);
            c.iter().filter(|&&b| b).count() >= min_len && runs(&c).iter().map(|r| r.1 - r.0).max() >= Some(min_len)
        })
        .collect();
    if cols.len() < 8 {
        return no(Why::Grid, cols.len());
    }
    let count: Vec<usize> = (0..h).map(|y| cols.iter().filter(|&&x| on[y * w + x]).count()).collect();
    let most = count.iter().copied().max().unwrap_or(0);
    let rows = runs(&count.iter().map(|&c| c as f64 >= py_max(6.0, 0.5 * most as f64)).collect::<Vec<_>>());
    // (the longest run, the first of them)
    let Some(&(ya, yb)) = rows.iter().reduce(|best, r| if r.1 - r.0 > best.1 - best.0 { r } else { best }) else {
        return no(Why::Grid, cols.len());
    };
    if yb - ya < min_len {
        return no(Why::Grid, cols.len());
    }
    let g: Vec<usize> = cols
        .iter()
        .copied()
        .filter(|&x| column(x, ya, yb).iter().filter(|&&b| b).count() as f64 / (yb - ya) as f64 >= 0.6)
        .collect();
    if g.len() < 8 {
        return no(Why::Grid, g.len());
    }
    // the frequency grid lines, from the median of each column over the rows where the grid surely is
    let mg = 2.max((yb - ya) / 20);
    let prof = median_of_columns(&d, w, 0, w, ya + mg, yb.saturating_sub(mg).max(ya + mg));
    let filt = median_filter(&prof, 31);
    let p: Vec<f32> = prof.iter().zip(&filt).map(|(a, b)| a - b).collect();
    let (mut px, noise) = strong_peaks(&p, 1.0);
    if px.len() > MAX_PEAKS {
        let mut by_height = px.clone();
        by_height.sort_by(|a, b| b.h.total_cmp(&a.h));
        by_height.truncate(MAX_PEAKS);
        by_height.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.h.total_cmp(&b.h)));
        px = by_height;
    }
    let min_span = w as f64 * 0.3;
    let xs_of = |px: &[Peak]| -> Vec<f64> { px.iter().map(|q| q.x).collect() };
    let mut fit = tick_fit(&xs_of(&px), min_span, ALL_ENDS, 15, None);
    let hs = heights(&px);
    if fit.is_none() && hs.len() >= 8 {
        // (fewer than 15 ticks among the strong peaks: with the weak peaks too)
        let weak = peaks(&p, py_max(py_max(1.0, 4.0 * noise), WEAK_TICK * hs[7]), 2);
        if weak.len() <= MAX_PEAKS {
            fit = tick_fit(&xs_of(&weak), min_span, ALL_ENDS, 15, None);
        }
    }
    let mut ends: &[(usize, usize)] = ALL_ENDS;
    if fit.is_none() {
        // (a page of the website: its own lines beside the graph were 6 to 60 times as high as the grid's light
        // lines; and two of six websites draw no line at 20 Hz and at 20 kHz)
        let faint = peaks(&p, py_max(1.0, 4.0 * noise), 2);
        if faint.len() <= MAX_PEAKS {
            ends = rules.faint_ends;
            fit = tick_fit(&xs_of(&faint), min_span, ends, 15, None)
                .or_else(|| tick_fit(&xs_of(&faint), min_span, ends, rules.few_ticks, Some(0)));
            if fit.is_some() {
                px = faint;
            }
            // (its 20 Hz or 20 kHz not in the picture: a screen copy cut into the grid)
            if fit
                .as_ref()
                .is_some_and(|f| !(0.0 <= f.a && f.a <= f.a + 3.0 * f.b && f.a + 3.0 * f.b <= w as f64 - 1.0))
            {
                fit = None;
            }
        }
    }
    let Some(fit) = fit else { return no(Why::Ticks, px.len()) };
    let mut fit = weak_ticks(&p, &px, noise, &fit, min_span, ends);
    let faint = peaks(&p, py_max(1.0, 4.0 * noise), 2);
    fit.few = faint.len() <= MAX_PEAKS && few_lines(&fit, &xs_of(&faint), rules);
    let fit = narrow_err(&heavy_fit(&fit, &faint, rules), &p, py_max(1.0, 4.0 * noise), rules);
    let fit = match &rules.steps {
        Some(s) => s.fit(fit),
        None => fit,
    };
    // the lines' ends: row by row, the share of the tick columns with a line where the line is there (a break of a
    // few rows allowed: a dB grid line or large text across the lines hides them)
    let tc: Vec<usize> =
        LOGT.iter().map(|t| ((fit.a + fit.b * t).round_ties_even() as i64).clamp(2, w as i64 - 3) as usize).collect();
    let r_at = |y: usize, c: usize| -> f32 {
        let row = &rv[y * w..y * w + w];
        row[c].max(row[c - 1].max(row[c + 1]))
    };
    let mut r: Vec<f32> = Vec::with_capacity(h * tc.len());
    for y in 0..h {
        r.extend(tc.iter().map(|&c| r_at(y, c)));
    }
    let nt = tc.len();
    let med = median_of_columns(&r, nt, 0, nt, ya, yb);
    let lim = f32_of(py_max(1.0, 2.0 * noise));
    let mut use_: Vec<bool> = med.iter().map(|&v| v > lim).collect();
    if use_.iter().filter(|&&u| u).count() < 6 {
        let mut sorted = med.clone();
        sorted.sort_by(f32::total_cmp);
        let sixth = sorted[sorted.len() - 6];
        use_ = med.iter().map(|&v| v >= sixth).collect();
    }
    let used: Vec<usize> = (0..nt).filter(|&i| use_[i]).collect();
    let over: Vec<bool> = (0..h)
        .map(|y| {
            let n = used
                .iter()
                .filter(|&&i| {
                    let v = r[y * nt + i];
                    v > 0.35f32 * med[i] && v < 2.5f32 * med[i] + 3.0f32
                })
                .count();
            n as f64 / used.len() as f64 >= 0.5
        })
        .collect();
    let brk = 2usize.max((0.012 * fit.b).ceil() as usize);
    let mut y0 = (ya + smooth).min(h - 1);
    while y0 > 0 && over[y0.saturating_sub(brk)..y0].iter().any(|&b| b) {
        y0 -= 1;
    }
    let mut y1 = yb.saturating_sub(smooth);
    while y1 < h - 1 && over[y1 + 1..(y1 + 1 + brk).min(h)].iter().any(|&b| b) {
        y1 += 1;
    }
    if (y1 as i64) - (y0 as i64) < 8 {
        return no(Why::Grid, cols.len());
    }
    let (x0, x1) = (fit.a, fit.a + 3.0 * fit.b);
    // the dB grid lines: rows between the lines' ends, from the median of each row between 20 Hz and 20 kHz
    let xa = (x0.round_ties_even() as i64 + 3).max(0);
    let xb = (x1.round_ties_even() as i64 - 3).min(w as i64);
    if xb - xa < 8 {
        return no(Why::Ticks, px.len());
    }
    let (xa, xb) = (xa as usize, xb as usize);
    let rp = median_of_rows(&d, w, xa, xb, y0, y1 + 1);
    let rf = median_filter(&rp, 31);
    let rr: Vec<f32> = rp.iter().zip(&rf).map(|(a, b)| a - b).collect();
    let (py, _) = strong_peaks(&rr, 1.0);
    let py: Vec<(f64, f64)> = py.iter().map(|q| (q.x + y0 as f64, q.h)).collect();
    let hy = uniform_rows(&py, rules);
    let hy = match &rules.steps {
        Some(s) => s.rows(hy),
        None => hy,
    };
    let grid = Grid { x0, x1, y0, y1, fit, vx: px, hy, bg, noise, d: Arc::new(d), width: w, height: h };
    if !own {
        // (a page of the website: the page was 250 and the graph 255, the most common colour their mix, and the dB
        // grid lines nearer to it than the graph's white: no dB grid line was found)
        let inner = background(rgb, Some((xa, xb, y0, y1 + 1)));
        if (0..3).map(|i| (inner[i] - bg[i]).abs()).fold(f64::NEG_INFINITY, f64::max) > rules.own_bg {
            let again = plot_with(rgb, Some(inner), rules);
            let full = |f: &Fit| f.hits >= FULL_GRID || f.few;
            if let Found::Grid(a) = &again {
                if a.hy.len() >= grid.hy.len()
                    && (full(&a.fit) || !full(&grid.fit))
                    && (a.fit.hits >= grid.fit.hits || !full(&grid.fit))
                {
                    return again;
                }
                // (a JPEG of a dark page: from the graph's own colour its light dB lines were lost in the noise and
                // its frequency lines were found; from the page's colour the dB lines)
                if rules.rows_kept
                    && full(&a.fit)
                    && !full(&grid.fit)
                    && a.hy.len() < grid.hy.len()
                    && grid.hy.len() >= 3
                    && ((a.y0 as f64 - y0 as f64).abs() + (a.y1 as f64 - y1 as f64).abs()) <= 0.05 * (y1 - y0) as f64
                {
                    let mut kept = a.clone();
                    kept.hy = grid.hy.clone();
                    return Found::Grid(kept);
                }
            }
        }
    }
    Found::Grid(Box::new(grid))
}
