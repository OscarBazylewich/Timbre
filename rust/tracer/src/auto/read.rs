//! The whole automatic read (trace_auto.read_once and auto_read): the axes (part 1), a Tracer on the part of the
//! picture with the graph (the crop) with the grid and the axis values put in, the measurement's curve and its checks
//! (part 2), the target line beside it or alone (`target`), and up to 9 more reads with looser limits when only the
//! curve's checks fail. Then what the window shows after the read (trace_window.take_read and auto_words): the tab,
//! the status line, the axes' note and 3 Save's note. The words are 1.7.17's.
//!
//! The axes and the Tracer on the crop are the same for every read of one picture, so they are made once
//! (`Prepared`); 1.7.17 made them again for each read, with the same result.

use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Instant;

use super::band::{COVER_OFF_WIDE, LOOSE_READS, Limits, Loose};
use super::band_checks::{MIN_TRACED, ONLY_GREY_LINE, curve_read, measured, no_curve_check, single_check};
use super::band_colour::PALE_AGAIN;
use super::digits::DrawnNumbers;
use super::labels::{Axes, Check, Want, axes, axes_words, db_range_check};
use super::strip::{Reading, Strips};
use super::target::{
    AloneGrid, KIND_NOT_TARGET, KIND_TARGET, KIND_TARGET_BESIDE, MORE_TARGETS, ONE_TARGET, TargetLine, find_target,
    line_alone, line_width, target_seeds, traced_range_words,
};
use super::{LOGT, Rules, TICKS};
use crate::core_axes::{Frame, GridLine, Line, Tracer, fmt_hz, sentences};
use crate::labels::Reader;
use crate::picture::Rgb;
use crate::save::{NBSP, short_words};

/// The status line while the read runs.
pub const READING: &str = "Analyzing graph…";
/// The start of the status line after a check that is not OK.
pub const READ_FAILED: &str = "Couldn't auto-trace this image.";
/// The picture is not a graph, or its curve is the other kind than the entry's: a new picture is needed. (The owner's
/// words of the whole message, with their end period; the message always shows them after the cause.)
pub const NOT_GRAPH: &str = "Copy a new graph image and paste it here (Ctrl+V).";

/// The instruction after a check of the automatic read that is not OK.
pub fn correct_step() -> String {
    format!("Fix this step, then go to 3{NBSP}Save.")
}

/// The status line when the read stopped with an error.
pub fn read_error() -> String {
    format!("Couldn't auto-trace this image. Complete 1{NBSP}Axes and 2{NBSP}Trace manually, then go to 3{NBSP}Save.")
}

impl Want {
    /// The kind of a website's entry as the read wants it: "target", "measurement", or any other (a picture of the
    /// user's: either kind).
    pub fn of_kind(kind: Option<&str>) -> Want {
        match kind {
            Some("target") => Want::Target,
            Some("measurement") => Want::Measurement,
            _ => Want::Any,
        }
    }
}

/// What one read gives (trace_auto.AutoRead): `ok` when every check passed; the Tracer on the crop (on the whole
/// picture when no grid was found); the checks in their order; the curve (an index of the tracer's curves: the
/// first, "Average", or the target line alone, "Target") when it has data; the target line beside it (marked
/// "target"), unless the curve is on less than MIN_TRACED of the grid and not out of the grid at its ends only; the
/// points [(Hz, dB)] of each (None when the dB axis is not known); the crop in the picture (x0, y0, x1, y1); the time
/// taken; `out_words`, the sentences of trace_curve about an end of the curve out of the grid, or for a target line
/// alone the first and the last traced frequency ("" when none); `target_only`, the curve is the target line alone.
#[derive(Clone, Debug)]
pub struct AutoRead {
    pub ok: bool,
    pub tracer: Tracer,
    pub checks: Vec<Check>,
    pub curve: Option<usize>,
    pub target: Option<usize>,
    pub points: Option<Vec<(f64, f64)>>,
    pub target_points: Option<Vec<(f64, f64)>>,
    pub plot: Option<(usize, usize, usize, usize)>,
    pub seconds: f64,
    pub out_words: String,
    pub target_only: bool,
}

/// How a read differs from the first one (auto_read's other reads): the band's and the steps' limits (`loose`: the
/// one of LOOSE_READS they loosen), and the measurement's paler limit (PALE_AGAIN).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Way {
    pub limits: Limits,
    pub pale: Option<(i64, f64)>,
    pub loose: Option<Loose>,
}

/// A target line find_target gave during a read: whether it looked for a line alone, the line width it used, and the
/// line (None: none found).
#[derive(Clone, Debug, PartialEq)]
pub struct TargetFound {
    pub alone: bool,
    pub lw: f64,
    pub line: Option<TargetLine>,
}

/// One read with the steps the checks compare with 1.7.17's: its way, the columns where its band lost a channel
/// (band()'s cut "lost"; None with no measurement or no grid) and each target line found, in order.
#[derive(Clone, Debug)]
pub struct Read {
    pub way: Way,
    pub result: AutoRead,
    pub lost: Option<usize>,
    pub targets: Vec<TargetFound>,
}

/// What every read of one picture shares: the picture, the axes, and the Tracer on the crop with the grid and the
/// axis values put in (None when no grid was found).
pub struct Prepared<'a> {
    pub rgb: &'a Rgb,
    pub axes: Axes,
    pub want: Want,
    tracer: Tracer,
    start: Instant,
}

/// The axes of the picture and the Tracer on its crop (read_once's first part). `strips`: the text reader's reads of
/// the picture's parts (None: no labels are read); `drawn`: the numbers drawn for labels the reader misses.
pub fn prepare<'a>(
    rgb: &'a Rgb,
    strips: Option<&dyn Strips>,
    jpeg: bool,
    name: &str,
    want: Want,
    rules: &Rules,
    drawn: Option<&DrawnNumbers>,
) -> Prepared<'a> {
    let start = Instant::now();
    let ax = axes(rgb, strips, want, rules, drawn);
    let mut t = Tracer::new();
    let (Some(grid), Some((cx0, cy0, cx1, cy1))) = (ax.found.grid(), ax.crop) else {
        // (not a graph: the Tracer has the whole picture, loaded as for any picture)
        if rgb.width > 0 && rgb.height > 0 {
            t.load(Arc::new(rgb.clone()), name, jpeg);
        }
        return Prepared { rgb, axes: ax, want, tracer: t, start };
    };
    let (cw, ch) = (cx1 - cx0, cy1 - cy0);
    let mut data = Vec::with_capacity(cw * ch * 3);
    for y in cy0..cy1 {
        data.extend_from_slice(&rgb.data[(y * rgb.width + cx0) * 3..(y * rgb.width + cx1) * 3]);
    }
    t.load(Arc::new(Rgb::new(cw, ch, data)), name, jpeg);
    let (dx, dy) = (cx0 as f64, cy0 as f64);
    let tick_px: Vec<f64> = LOGT.iter().map(|v| grid.fit.a + grid.fit.b * v - dx).collect();
    let line = |p: f64| Line { pos: p, a: p.floor() as i64, b: p.ceil() as i64 };
    t.v_lines = tick_px.iter().map(|&p| line(p)).collect();
    t.h_lines = ax.rows.iter().map(|&r| line(r - dy)).collect();
    t.grid_x = tick_px.iter().zip(TICKS).map(|(&p, f)| GridLine { p, v: f * ax.k10 }).collect();
    t.frame = Some(Frame {
        x0: tick_px[0].round_ties_even() as i64,
        x1: tick_px[24].round_ties_even() as i64,
        y0: grid.y0 as i64 - cy0 as i64,
        y1: grid.y1 as i64 - cy0 as i64,
    });
    (t.cal.x1, t.cal.x2) = (tick_px[0], tick_px[24]);
    let (f1, f2, d) = ax.values();
    (t.v.f1, t.v.f2, t.v.every) = (f1, f2, true);
    if let [first, .., last] = ax.rows.as_slice() {
        (t.cal.y1, t.cal.y2) = (first - dy, last - dy);
        if let Some((d1, d2)) = d {
            (t.v.d1, t.v.d2) = (d1, d2);
        }
    }
    // (the green boxes of the window: the labels that the app used, in the crop's coordinates)
    t.label_words = ax
        .label_words
        .iter()
        .map(|w| {
            let mut w = w.clone();
            (w.x0, w.x1, w.y0, w.y1) = (w.x0 - dx, w.x1 - dx, w.y0 - dy, w.y1 - dy);
            w
        })
        .collect();
    (t.axis_note, t.detect_note) = (ax.note.clone(), ax.note.clone());
    t.fit_settings();
    Prepared { rgb, axes: ax, want, tracer: t, start }
}

/// One read of a prepared picture in one way (read_once).
pub fn read_once(p: &Prepared, way: Way) -> Read {
    let ax = &p.axes;
    let mut checks = ax.checks.clone();
    let mut t = p.tracer.clone();
    let mut read = Read {
        way,
        result: AutoRead {
            ok: false,
            tracer: Tracer::new(),
            checks: Vec::new(),
            curve: None,
            target: None,
            points: None,
            target_points: None,
            plot: None,
            seconds: 0.0,
            out_words: String::new(),
            target_only: false,
        },
        lost: None,
        targets: Vec::new(),
    };
    let done = |read: &mut Read, t: Tracer, checks: Vec<Check>, curve: Option<usize>| {
        let r = &mut read.result;
        r.ok = checks.iter().all(|c| c.ok);
        let curve = curve.filter(|&i| t.curves.get(i).is_some_and(|c| c.has_data()));
        (r.tracer, r.checks, r.curve, r.plot, r.seconds) = (t, checks, curve, ax.crop, p.start.elapsed().as_secs_f64());
    };
    let (Some(grid), Some((cx0, _, _, _))) = (ax.found.grid(), ax.crop) else {
        done(&mut read, t, checks, None);
        return read;
    };
    let fit = &grid.fit;
    let pw = grid.x1 - grid.x0;
    let tick0 = fit.a + fit.b * LOGT[0] - cx0 as f64;
    let tick1 = fit.a + fit.b * LOGT[24] - cx0 as f64;
    let lo_c = (tick0.ceil() as i64).max(0);
    let hi_c = (t.width as i64).min(tick1.floor() as i64 + 1);
    let (k10, f1, f2) = (ax.k10, ax.f1, ax.f2);
    let hz_at = |c: usize| fmt_hz(20.0 * k10 * 10f64.powf(((c as i64 + lo_c + cx0 as i64) as f64 - fit.a) / fit.b));
    let frame = t.frame.expect("a grid's frame");
    let alone_grid = |t: &Tracer| AloneGrid {
        rows: t.h_lines.iter().map(|l| l.pos).collect(),
        y0: frame.y0 as f64,
        y1: frame.y1 as f64,
        lo_c,
        hi_c,
        pw,
        f1,
        hz_at: &hz_at,
    };
    // (the checks of the axes: the same for the target line alone)
    let n_axes = checks.len();
    // The result for the target line alone: the axes' checks, trace_kind, trace_single (find_target's "second": a
    // second target line), then line_alone's checks. `beside`: the picture has a measurement too (an entry of a
    // target: trace_kind's words).
    let as_target =
        |read: &mut Read, mut t: Tracer, mut checks: Vec<Check>, mut tg: TargetLine, lw: f64, beside: bool| {
            let mut got = line_alone(&tg, lw, &alone_grid(&t));
            t.curves.truncate(1);
            t.cur = 0;
            let width = t.width;
            let curve = &mut t.curves[0];
            curve.ys = vec![f64::NAN; width];
            for (&x, &y) in &tg.ys {
                if !got.drop.contains(&x) {
                    curve.ys[x as usize] = y;
                }
            }
            tg.hidden.extend(got.drop.iter().copied());
            // (the line as found last, which this is, keeps them too, as 1.7.17's one line did)
            if let Some(TargetFound { line: Some(l), .. }) = read.targets.last_mut() {
                l.hidden.extend(got.drop.iter().copied());
            }
            (curve.label, curve.colour, curve.target) = ("Target".to_owned(), Some(tg.colour), true);
            let mut points = None;
            if let Some(k) = t.calib() {
                // (no points where the band hides the line, or across a long part with no line: find_target)
                match t.points(&t.curves[0].ys, None) {
                    Ok((pts, _)) => {
                        let pts: Vec<(f64, f64)> = pts
                            .into_iter()
                            .filter(|&(f, _)| !tg.hidden.contains(&(k.x_at(f).round_ties_even() as i64)))
                            .collect();
                        points = (!pts.is_empty()).then_some(pts);
                    }
                    Err(e) => got.checks.push(Check { name: "trace_points", ok: false, reason: e }),
                }
            }
            checks.truncate(n_axes);
            if let Some((lo, hi)) = ax.db_axis {
                // (the dB axis of a graph of a target: also around 0 dB, DB_TARGET_LOWEST)
                for c in checks.iter_mut().filter(|c| c.name == "axes_db_range") {
                    *c = db_range_check(lo, hi, true);
                }
                let note = axes_words(&checks, ax.db_axis);
                (t.axis_note, t.detect_note) = (note.clone(), note);
            }
            let kind = if beside { KIND_TARGET_BESIDE } else { KIND_TARGET };
            checks.push(Check { name: "trace_kind", ok: true, reason: kind.to_owned() });
            let one = !tg.second;
            checks.push(Check {
                name: "trace_single",
                ok: one,
                reason: if one { ONE_TARGET } else { MORE_TARGETS }.to_owned(),
            });
            checks.extend(got.checks);
            // (an end out of the grid: its own words tell where the app traced the line)
            let words = if got.out_words.is_empty() {
                traced_range_words(points.as_deref().unwrap_or(&[]), f1, f2)
            } else {
                got.out_words
            };
            read.result.points = points;
            read.result.out_words = words;
            read.result.target_only = true;
            done(read, t, checks, Some(0));
        };

    // the measurement: the band of its colour, and the middle of the band
    let (mc, band) = measured(p.rgb, ax, &way.limits, way.pale);
    read.lost = band.as_ref().map(|b| b.cut.lost);
    let (Some(mc), Some(b)) = (mc, band.filter(|b| b.top.iter().any(|v| v.is_finite()))) else {
        // no measurement: a picture with only a target line (a target of the website), or no curve
        let nan = vec![f64::NAN; t.width];
        let seeds: Vec<(i64, f64)> = target_seeds(&t, &nan, &nan, 2.0).into_iter().take(40).collect();
        let lw = line_width(&t, &seeds);
        let tg = find_target(&mut t, &nan, &nan, lw, true);
        read.targets.push(TargetFound { alone: true, lw, line: tg.clone() });
        let grey = tg.as_ref().is_some_and(|g| !g.strong);
        // (an entry of a measurement: no line alone is the result, as before the target line alone. A gray line of a
        // measurement that the app cannot read was traced as "Target", and the words told that it had only a target)
        if let Some(tg) = tg.filter(|_| grey && p.want != Want::Measurement) {
            as_target(&mut read, t, checks, tg, lw, false);
            return read;
        }
        checks.push(no_curve_check(p.want, grey));
        // (an entry of a measurement and a gray line alone: the status line shows only the first failed check. For
        // the website's graph of a target, that was axes_db_range (-20 dB to 20 dB), and the user did not see that the
        // graph showed only a target: that check gets the sentence too. The owner approved this rule for now)
        if let Some(first) = checks.iter_mut().find(|c| !c.ok)
            && grey
            && first.name != "trace_curve"
        {
            first.reason = sentences(&[&first.reason, ONLY_GREY_LINE]);
        }
        done(&mut read, t, checks, None);
        return read;
    };
    let cr = curve_read(ax, &mc, &b, &way.limits).expect("a grid's curve");
    {
        let curve = &mut t.curves[0];
        (curve.ys, curve.colour, curve.label) = (cr.ys.clone(), Some(cr.colour), "Average".to_owned());
    }
    checks.extend(cr.checks.iter().cloned());
    // a second line: the target line (gray), or one more measurement (a strong colour: not one device)
    let tg = find_target(&mut t, &cr.full_top, &cr.full_bot, b.lw, false);
    read.targets.push(TargetFound { alone: false, lw: b.lw, line: tg.clone() });
    // (no target line when the curve is on less than MIN_TRACED of the grid, as before the parts out of the grid: a
    // dB axis of 55 to 85 dB, the curve out of the grid at 7.4 kHz, gave a target 6.6 dB off at 29 points that
    // followed its own name, known limit 9. But a target stays when the curve passes trace_curve (MIN_IN_GRID) and is
    // out of the grid only at its ends: a bass roll-off under the grid, 94 % of the width, lost targets 0.03 to 0.16
    // dB off. tg stays for trace_single: a strong line is one more measurement)
    let mut target = None;
    if let Some(g) = &tg
        && !g.strong
        && (cr.got >= MIN_TRACED || cr.curve_ok && cr.middle.is_empty())
    {
        let mut c = t.new_curve(1);
        (c.label, c.colour, c.target) = ("Target".to_owned(), Some(g.colour), true);
        for (&x, &y) in &g.ys {
            c.ys[x as usize] = y;
        }
        t.curves.push(c);
        target = Some(t.curves.len() - 1);
    }
    checks.push(single_check(mc.second, tg.as_ref().is_some_and(|g| g.strong), b.apart));
    let (mut points, mut target_points) = (None, None);
    if let Some(k) = t.calib() {
        match t.points(&t.curves[0].ys, None) {
            Ok((pts, _)) => points = Some(pts),
            Err(e) => checks.push(Check { name: "trace_points", ok: false, reason: e }),
        }
        if let (Some(i), Some(g)) = (target, &tg) {
            // (no points where the band hides the target line: points() would join its two sides with a straight
            // line there; the target is not a part of the checks)
            if let Ok((pts, _)) = t.points(&t.curves[i].ys, None) {
                let pts: Vec<(f64, f64)> = pts
                    .into_iter()
                    .filter(|&(f, _)| !g.hidden.contains(&(k.x_at(f).round_ties_even() as i64)))
                    .collect();
                target_points = (!pts.is_empty()).then_some(pts);
            }
        }
    }
    if p.want == Want::Target {
        // (an entry of a target: the target line alone is the result when its own checks pass, also beside the
        // measurement; else the user removes the measurement from the website's graph and makes a new picture. The
        // line found again as a line alone: its faded ends and its parts on a dB grid row keep their points; the band
        // hides it where it is near. Without the target curve of the tracer: follow() leaves out the runs on the other
        // curves)
        let kept = t.curves.clone();
        t.curves.retain(|c| !c.target);
        let mut ta = None;
        if tg.is_some() {
            // (the width of the target line itself, not of the measurement's line: band()'s lw)
            let seeds: Vec<(i64, f64)> =
                target_seeds(&t, &cr.full_top, &cr.full_bot, b.lw).into_iter().take(40).collect();
            let tw = line_width(&t, &seeds);
            let line = find_target(&mut t, &cr.full_top, &cr.full_bot, tw, true);
            read.targets.push(TargetFound { alone: true, lw: tw, line: line.clone() });
            ta = line.map(|l| (l, tw));
        }
        t.curves = kept;
        if let Some((ta, tw)) = ta
            && !ta.strong
            && line_alone(&ta, tw, &alone_grid(&t)).checks.iter().all(|c| c.ok)
        {
            as_target(&mut read, t, checks, ta, tw, true);
            return read;
        }
        checks.insert(n_axes, Check { name: "trace_kind", ok: false, reason: KIND_NOT_TARGET.to_owned() });
    }
    read.result.target = target;
    read.result.points = points;
    read.result.target_points = target_points;
    read.result.out_words = cr.out_words.clone();
    done(&mut read, t, checks, Some(0));
    read
}

/// The ways of auto_read's later reads after a first read (None: the first read is the result), from the limits of
/// the first read (`base`: the app's are Limits::default()). When only the curve's checks fail (trace_curve,
/// trace_gaps, trace_steps; not after a target line alone): with each of COVER_OFF_WIDE in place of COVER_OFF, then
/// with each limit of LOOSE_READS, then with each of those and COVER_OFF_WIDE's first value. When it is a target line
/// alone and only trace_single fails (a second line: a pale measurement): with each of PALE_AGAIN.
pub fn later_ways(first: &AutoRead, base: Limits) -> Option<Vec<Way>> {
    let failed: BTreeSet<&str> = first.checks.iter().filter(|c| !c.ok).map(|c| c.name).collect();
    if first.target_only && failed.len() == 1 && failed.contains("trace_single") {
        return Some(PALE_AGAIN.iter().map(|&v| Way { limits: base, pale: Some(v), loose: None }).collect());
    }
    if first.ok || first.target_only || failed.iter().any(|n| !["trace_curve", "trace_gaps", "trace_steps"].contains(n))
    {
        return None;
    }
    let wide = COVER_OFF_WIDE.iter().map(|&v| Way { limits: Limits { cover_off: v, ..base }, pale: None, loose: None });
    let loose = LOOSE_READS.iter().map(|&l| Way { limits: base.loosened(l), pale: None, loose: Some(l) });
    let both = LOOSE_READS.iter().map(|&l| Way {
        limits: Limits { cover_off: COVER_OFF_WIDE[0], ..base.loosened(l) },
        pale: None,
        loose: Some(l),
    });
    Some(wide.chain(loose).chain(both).collect())
}

/// A later read is the result when it passes all checks, has a measurement, and its band lost no channel (band()'s
/// cut "lost" 0: with a wide limit a channel lost at a steep part was not seen as lost, 1.4 dB off at 2 points with all
/// checks passed, 1200 px, JPEG 30).
pub fn takes_over(r: &Read) -> bool {
    r.result.ok && !r.result.target_only && r.lost == Some(0)
}

/// auto_read's choice: the first read, then a read in each of `ways` in turn (`later`) until one takes over; that read
/// is the result, else the first one. Returns every read made and which of them is the result.
pub fn choose(first: Read, ways: Option<Vec<Way>>, mut later: impl FnMut(Way) -> Read) -> (Vec<Read>, usize) {
    let mut reads = vec![first];
    for way in ways.unwrap_or_default() {
        let r = later(way);
        let ends = takes_over(&r);
        reads.push(r);
        if ends {
            let i = reads.len() - 1;
            return (reads, i);
        }
    }
    (reads, 0)
}

/// Every read of a picture that auto_read makes, and which of them is the result.
pub fn auto_reads(p: &Prepared) -> (Vec<Read>, usize) {
    auto_reads_with(p, Limits::default())
}

/// The same from other limits for every read (a check turns a rule off, as the Python tests change a limit).
pub fn auto_reads_with(p: &Prepared, base: Limits) -> (Vec<Read>, usize) {
    let first = read_once(p, Way { limits: base, ..Way::default() });
    let ways = later_ways(&first.result, base);
    choose(first, ways, |w| read_once(p, w))
}

/// The automatic read of a picture of a graph from a CrinGraph website (the whole page or the graph only, already
/// scaled to the tracer's largest size), with no help from the user: read_once, and more reads until one passes all
/// checks, has a measurement, and its band lost no channel; that read is the result, else the first one. `strips`:
/// the text reader's reads of the picture's parts (see `read_with`), None to read no label; `want`: the kind of the
/// website's entry. (A picture that fails is read up to 10 times: 2400 px took 10 s for 4 reads in 1.7.17, in place
/// of 4 s for one.)
pub fn auto_read(
    rgb: &Rgb,
    strips: Option<&dyn Strips>,
    jpeg: bool,
    name: &str,
    want: Want,
    rules: &Rules,
    drawn: Option<&DrawnNumbers>,
) -> AutoRead {
    let p = prepare(rgb, strips, jpeg, name, want, rules, drawn);
    let (mut reads, i) = auto_reads(&p);
    reads.swap_remove(i).result
}

/// auto_read with a text reader: each part of the picture the reads give it is read once for all of them.
pub fn read_with(
    rgb: &Rgb,
    reader: &dyn Reader,
    jpeg: bool,
    name: &str,
    want: Want,
    drawn: Option<&DrawnNumbers>,
) -> AutoRead {
    let reading = Reading::new(reader);
    auto_read(rgb, Some(&reading), jpeg, name, want, &Rules::default(), drawn)
}

// ---------------------------------------------------------------- what the window shows after the read

impl AutoRead {
    /// The first check that failed.
    pub fn first_failed(&self) -> Option<&Check> {
        self.checks.iter().find(|c| !c.ok)
    }

    /// The tab the window shows after the read: 1 Axes (0) for a failed check of the axes, 2 Trace (1) for a failed
    /// check of the curve, 3 Save (2) when all passed.
    pub fn tab(&self) -> usize {
        match self.first_failed() {
            None => 2,
            Some(c) if c.name.starts_with("axes") => 0,
            Some(_) => 1,
        }
    }

    /// The status line after the read: empty when all passed; else "Couldn't auto-trace this image." and the first
    /// failed check's reason, then on a new line the step to correct ("Fix this step, then go to 3 Save."), or for the
    /// other kind of curve than the entry's or two target lines in a target-only picture, the words to copy a new
    /// picture. Not a graph: the same on one line. (sentences: a cause with no end period gets one before the words
    /// that follow on its line.)
    pub fn status(&self) -> String {
        let Some(first) = self.first_failed() else { return String::new() };
        let not_graph = first.name == "axes_plot";
        let new = first.name == "trace_kind" || (self.target_only && first.name == "trace_single");
        let mut parts = vec![READ_FAILED, first.reason.as_str()];
        if not_graph {
            parts.push(NOT_GRAPH);
            return sentences(&parts);
        }
        let then = if new { NOT_GRAPH.to_owned() } else { correct_step() };
        format!("{}\n{then}", sentences(&parts))
    }

    /// 1 Axes' note after the read: the status line when the first failed check is a check of the axes (not a picture
    /// that is not a graph: its labels are then read as for any picture); else None (the tracer's own note stays).
    pub fn axes_note(&self) -> Option<String> {
        let first = self.first_failed()?;
        (first.name.starts_with("axes") && first.name != "axes_plot").then(|| self.status())
    }

    /// Whether the window reads the labels after the read, as for any picture (not a graph of the website).
    pub fn read_labels_after(&self) -> bool {
        self.first_failed().is_some_and(|c| c.name == "axes_plot")
    }

    /// The start of 3 Save's note after a read that passed (trace_window's auto_note), for the entry's name and site
    /// (each as the note shows a name: short_words; the page also cuts a word too wide for the note): "Traced graph for
    /// “<name>” from “<site>”." ("Traced target …" for a target line alone), the words of an end out of the grid with
    /// a new line after them, then "Verify it against the image, then click ".
    pub fn auto_note(&self, name: &str, site: &str) -> String {
        let what = if self.target_only { "target" } else { "graph for" };
        let from =
            if site.is_empty() { ".".to_owned() } else { format!(" from \u{201c}{}\u{201d}.", short_words(site)) };
        let out = if self.out_words.is_empty() { " ".to_owned() } else { format!(" {}\n", self.out_words) };
        format!(
            "Traced {what} \u{201c}{}\u{201d}{from}{out}Verify it against the image, then click ",
            short_words(name)
        )
    }

    /// The Tracer the window takes, with the target line beside the curve marked as the website's line (said when
    /// the user changes it).
    pub fn into_tracer(mut self) -> Tracer {
        if let Some(i) = self.target {
            self.tracer.curves[i].website_line = true;
        }
        self.tracer
    }
}

/// 3 Save's note after a read that passed (trace_window.auto_words): auto_note, then the name of the add button at
/// this moment (it follows "The graph shows": `as_target`) and, for a picture with a target line next to the
/// measurement (`line`), what the button of that line adds.
pub fn auto_words(auto_note: &str, as_target: bool, line: bool) -> String {
    if auto_note.is_empty() {
        return String::new();
    }
    let add = if as_target { "Add as target." } else { "Add as measurement." };
    let more = match (line, as_target) {
        (false, _) => "",
        (true, true) => {
            " A target line was also detected: use \u{201c}Add the target line as target\u{201d} to save it \
             instead of the Average curve."
        }
        (true, false) => {
            " A target line was also detected; use \u{201c}Add the target line as target\u{201d} to save it."
        }
    };
    format!("{auto_note}{add}{more}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A look-alike read once with no text reader, its dB axis typed in and "Save from" at 15 kHz.
    fn saved_from_15_khz(file: &str, want: Want) -> AutoRead {
        let path = testkit::project().join("rust/tracer/tests/fixtures").join(file);
        let img = image::open(&path).expect("a look-alike").to_rgb8();
        let rgb = Rgb::new(img.width() as usize, img.height() as usize, img.into_raw());
        let mut p = prepare(&rgb, None, false, "", want, &Rules::default(), None);
        (p.tracer.v.d1, p.tracer.v.d2) = ("90".into(), "40".into());
        p.tracer.v.fmin = "15000".into();
        read_once(&p, Way::default()).result
    }

    #[test]
    fn a_line_with_too_few_points_to_save_fails_the_read_with_the_save_s_own_words() {
        // (no picture found gives so few points, so the values of the read's Tracer are changed here: 48 points per
        // octave from 15 kHz up to 20 kHz, or to the line's end)
        let mut c = testkit::checks();
        for (what, file, want) in [
            ("a measurement", "auto/w1000.png", Want::Any),
            ("a target line alone", "read/alone-solid-1000.png", Want::Target),
        ] {
            let r = saved_from_15_khz(file, want);
            let said: Vec<&Check> = r.checks.iter().filter(|c| c.name == "trace_points").collect();
            let own = r.tracer.points(&r.tracer.curves[0].ys, None).err();
            c.check(
                &format!(
                    "automatic read: {what} with too few points to save fails trace_points with the save's own words \
                     (\"Only 20 points (32 min)…\"), and gives no points"
                ),
                !r.ok
                    && r.target_only == (want == Want::Target)
                    && r.points.is_none()
                    && matches!(said[..], [one] if !one.ok
                    && Some(&one.reason) == own.as_ref()
                    && one.reason.starts_with("Only ")
                    && one.reason.ends_with(
                        " points (32 min). Trace more of the curve or increase points per octave."
                    )),
                &(said, own, r.target_only),
            );
        }
        c.done();
    }
}
