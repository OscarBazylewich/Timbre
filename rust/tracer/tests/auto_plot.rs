//! The graph in the picture (find_plot and its helpers) against python-final: each recorded look-alike's grid
//! (fixtures\auto, and fixtures\local on this PC), the first pass's distances and filters, the helpers on seeded
//! inputs (record_auto_fixtures.py); and the grid's checks of tests\tracer\test_trace_real_page.py and
//! test_trace_website.py, their names kept. (Their checks of a whole read, "read within 0.5 dB", are R24's.)

mod auto_kit;
mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use auto_kit::*;
use base::pyjson::Value;
use common::{field, list, number, text};
use testkit::checks;
use tracer::Rgb;
use tracer::auto::plot::{
    Peak, Steps, background, distance, few_lines, heavy_fit, narrow_err, other_backgrounds, tick_fit, uniform_rows,
};
use tracer::auto::{ALL_ENDS, FAINT_ENDS, Fit, Found, LOGT, Rules, Want, axes, find_plot};

fn fit_of(v: &Value) -> Option<Fit> {
    (!v.is_null()).then(|| Fit {
        a: number(field(v, "a")),
        b: number(field(v, "b")),
        hits: int(field(v, "hits")) as usize,
        extra: int(field(v, "extra")),
        err: number(field(v, "err")),
        resid: list(field(v, "resid")).iter().map(number).collect(),
        few: field(v, "few").as_bool() == Some(true),
    })
}

/// How two fits differ (empty: none): counts exactly, numbers within 1e-6 (1.7.17's lines are LAPACK's).
fn fit_diff(a: &Option<Fit>, b: &Option<Fit>) -> Vec<String> {
    match (a, b) {
        (None, None) => Vec::new(),
        (Some(a), Some(b)) => {
            let mut d = Vec::new();
            if (a.hits, a.extra, a.few) != (b.hits, b.extra, b.few) {
                d.push(format!(
                    "hits, extra, few {:?} against {:?}",
                    (a.hits, a.extra, a.few),
                    (b.hits, b.extra, b.few)
                ));
            }
            if !near(a.a, b.a) || !near(a.b, b.b) || !near(a.err, b.err) {
                d.push(format!("a, b, err {:?} against {:?}", (a.a, a.b, a.err), (b.a, b.b, b.err)));
            }
            if a.resid.len() != b.resid.len() || a.resid.iter().zip(&b.resid).any(|(x, y)| !near(*x, *y)) {
                d.push("resid".into());
            }
            d
        }
        _ => vec![format!("{} against {}", a.is_some(), b.is_some())],
    }
}

/// How a grid found here differs from the recorded one (empty: none).
fn plot_diff(found: &Found, want: &Value) -> Vec<String> {
    match found {
        Found::None { why, n } => {
            let ok = field(want, "ok").as_bool() == Some(false)
                && text(field(want, "why")) == if *why == tracer::auto::Why::Grid { "grid" } else { "ticks" }
                && int(field(want, "n")) == *n as i64;
            if ok { Vec::new() } else { vec![format!("no grid ({why:?}, {n})")] }
        }
        Found::Grid(g) => {
            if field(want, "ok").as_bool() != Some(true) {
                return vec![format!("a grid here, none in 1.7.17 ({})", text(field(want, "why")))];
            }
            let mut d = fit_diff(&Some(g.fit.clone()), &fit_of(field(want, "fit")));
            if !near(g.x0, number(field(want, "x0"))) || !near(g.x1, number(field(want, "x1"))) {
                d.push(format!("x0, x1 {} {}", g.x0, g.x1));
            }
            if (g.y0 as i64, g.y1 as i64) != (int(field(want, "y0")), int(field(want, "y1"))) {
                d.push(format!("y0, y1 {} {}", g.y0, g.y1));
            }
            let hy = list(field(want, "hy"));
            if hy.len() != g.hy.len()
                || hy.iter().zip(&g.hy).any(|(r, q)| {
                    let r = list(r);
                    !near(number(&r[0]), q.0) || !near(number(&r[1]), q.1)
                })
            {
                d.push(format!("hy {:?}", g.hy));
            }
            let vx = list(field(want, "vx"));
            if vx.len() != g.vx.len()
                || vx.iter().zip(&g.vx).any(|(r, q)| {
                    let r = list(r);
                    !near(number(&r[0]), q.x) || !near(number(&r[1]), q.h)
                })
            {
                d.push(format!("vx: {} peaks", g.vx.len()));
            }
            let bg: Vec<f64> = list(field(want, "bg")).iter().map(number).collect();
            if bg != g.bg || number(field(want, "noise")).to_bits() != g.noise.to_bits() {
                d.push(format!("bg {:?}, noise {}", g.bg, g.noise));
            }
            let bytes: Vec<u8> = g.d.iter().flat_map(|v| v.to_le_bytes()).collect();
            if i64::from(crc32fast::hash(&bytes)) != int(field(want, "d")) {
                d.push("each pixel's distance from the background".into());
            }
            d
        }
    }
}

/// The failed checks' names of the axes read with the true words and these rules.
fn failed_axes(rgb: &Rgb, c: &Value, rules: &Rules) -> Vec<&'static str> {
    let truth = Truth::new(true_words(c));
    axes(rgb, Some(&truth), Want::Any, rules, None).checks.iter().filter(|k| !k.ok).map(|k| k.name).collect()
}

#[test]
fn each_look_alike_s_grid_as_1_7_17_found_it() {
    let mut c = checks();
    let rules = rules();
    let mut wrong = Vec::new();
    for case in cases() {
        let rgb = picture(text(field(case, "name")));
        let d = plot_diff(&find_plot(&rgb, &rules), field(case, "plot"));
        if !d.is_empty() {
            wrong.push((text(field(case, "name")), d));
        }
    }
    c.check(
        "automatic read: find_plot finds each recorded look-alike's grid as 1.7.17 did (the columns of 20 Hz and 20 \
         kHz, the rows of the lines' ends, the fit, the line peaks, the dB grid rows, the background and the noise; 14 \
         look-alikes: the graph, pages, pale and light grids, no lines at 20 Hz and 20 kHz, few lines, 450 px)",
        wrong.is_empty(),
        &wrong,
    );
    let t = part("text_only");
    let text_page = png_in(&auto_dir(), text(field(t, "file")));
    let d = plot_diff(&find_plot(&text_page, &rules), field(t, "plot"));
    c.check("automatic read: find_plot finds no grid in a page of text only, as 1.7.17", d.is_empty(), &d);
    let names = ["automatic read: find_plot finds the grid of each look-alike kept on this PC as 1.7.17 did (JPEG \
                  forms, 600 to 2,400 px, a page as JPEG 50, few lines, labels ten times off)"];
    match local() {
        None => c.skipped(NO_LOCAL, &names),
        Some(l) => {
            let mut wrong = Vec::new();
            for case in list(field(l, "cases")) {
                let rgb = png_in(&local_dir(), text(field(case, "file")));
                let d = plot_diff(&find_plot(&rgb, &rules), field(case, "plot"));
                if !d.is_empty() {
                    wrong.push((text(field(case, "name")), d));
                }
            }
            c.check(names[0], wrong.is_empty(), &wrong);
        }
    }
}

#[test]
fn the_first_pass_step_by_step() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for case in cases() {
        let rgb = picture(text(field(case, "name")));
        let first = field(case, "first");
        let bg = background(&rgb, None);
        let want: Vec<f64> = list(field(first, "bg")).iter().map(number).collect();
        let d = distance(&rgb, bg);
        let crc = |a: &[f32]| i64::from(crc32fast::hash(&a.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>()));
        if want != bg || crc(&d) != int(field(first, "d")) {
            wrong.push(text(field(case, "name")));
        }
    }
    c.check(
        "automatic read: the picture's most common colour and each pixel's distance from it (float32) are 1.7.17's to \
         the last bit, on each look-alike",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn the_grid_s_helpers_as_1_7_17() {
    let mut c = checks();
    let grid = part("grid");
    let rules = Rules::default();
    let mut wrong = Vec::new();
    for (i, f) in list(field(grid, "tick_fit")).iter().enumerate() {
        let xs: Vec<f64> = list(field(f, "xs")).iter().map(number).collect();
        let ends: Vec<(usize, usize)> =
            list(field(f, "ends")).iter().map(|e| (int(&list(e)[0]) as usize, int(&list(e)[1]) as usize)).collect();
        let extra = field(f, "extra").as_i64();
        let got = tick_fit(&xs, number(field(f, "min_span")), &ends, int(field(f, "least")) as usize, extra);
        let mut d = fit_diff(&got, &fit_of(field(f, "fit")));
        if let Some(g) = &got
            && field(f, "few").as_bool() != Some(few_lines(g, &xs, &rules))
        {
            d.push("few_lines".into());
        }
        if !d.is_empty() {
            wrong.push((i, d));
        }
    }
    c.check(
        "automatic read: tick_fit and few_lines give 1.7.17's grid on 50 seeded line lists (lines missing, lines at no \
         tick, the ends of a faint grid, few lines)",
        wrong.is_empty(),
        &wrong,
    );
    let mut wrong = Vec::new();
    for (i, r) in list(field(grid, "uniform_rows")).iter().enumerate() {
        let py: Vec<(f64, f64)> =
            list(field(r, "py")).iter().map(|q| (number(&list(q)[0]), number(&list(q)[1]))).collect();
        let want: Vec<(f64, f64)> =
            list(field(r, "rows")).iter().map(|q| (number(&list(q)[0]), number(&list(q)[1]))).collect();
        let got = uniform_rows(&py, &rules);
        if got.len() != want.len() || got.iter().zip(&want).any(|(a, b)| !near(a.0, b.0) || !near(a.1, b.1)) {
            wrong.push((i, got));
        }
    }
    c.check(
        "automatic read: uniform_rows gives 1.7.17's dB grid rows on 40 seeded peak lists",
        wrong.is_empty(),
        &wrong,
    );
    let mut wrong = Vec::new();
    for (i, h) in list(field(grid, "heavy_fit")).iter().enumerate() {
        let px: Vec<Peak> =
            list(field(h, "px")).iter().map(|q| Peak { x: number(&list(q)[0]), h: number(&list(q)[1]) }).collect();
        let fit = fit_of(field(h, "fit")).expect("a fit");
        let d = fit_diff(&Some(heavy_fit(&fit, &px, &rules)), &fit_of(field(h, "heavy")));
        if !d.is_empty() {
            wrong.push((i, d));
        }
    }
    let mut narrowed = Vec::new();
    for (i, n) in list(field(grid, "narrow_err")).iter().enumerate() {
        let mut p = vec![0f32; int(field(n, "n")) as usize];
        for q in list(field(n, "p")) {
            p[int(&list(q)[0]) as usize] = number(&list(q)[1]) as f32;
        }
        let fit = fit_of(field(n, "fit")).expect("a fit");
        let d = fit_diff(&Some(narrow_err(&fit, &p, number(field(n, "thr")), &rules)), &fit_of(field(n, "narrow")));
        if !d.is_empty() {
            narrowed.push((i, d));
        }
    }
    c.check(
        "automatic read: heavy_fit and narrow_err give 1.7.17's fits on seeded lines",
        wrong.is_empty() && narrowed.is_empty(),
        &(wrong, narrowed),
    );
}

#[test]
fn grid_with_no_line_at_20_hz_and_20_khz() {
    let mut c = checks();
    let xs: Vec<f64> = LOGT[1..24].iter().map(|t| 100.0 + 300.0 * t).collect();
    c.check(
        "23 lines from 30 Hz to 15 kHz are no grid from 20 Hz to 20 kHz",
        tick_fit(&xs, 300.0, ALL_ENDS, 15, None).is_none(),
        &"",
    );
    let fit = tick_fit(&xs, 300.0, FAINT_ENDS, 15, None);
    c.check(
        "they are a grid from 30 Hz to 15 kHz, with 20 Hz and the width of a decade as drawn",
        fit.as_ref().is_some_and(|f| f.hits == 23 && (f.a - 100.0).abs() < 0.5 && (f.b - 300.0).abs() < 0.5),
        &fit,
    );
    let case = case("w1000-no-ends");
    let rgb = picture("w1000-no-ends");
    let all = Rules { faint_ends: ALL_ENDS, ..rules() };
    let fails = failed_axes(&rgb, case, &all);
    c.check("with a grid from 20 Hz to 20 kHz only, its grid is not found", fails == ["axes_plot"], &fails);
}

#[test]
fn grid_of_few_lines() {
    let mut c = checks();
    let one_website = [30.0, 50.0, 80.0, 150.0, 300.0, 500.0, 800.0, 1500.0, 3000.0, 5000.0, 8000.0, 15000.0];
    let xs: Vec<f64> = one_website.iter().map(|f: &f64| 100.0 + 300.0 * (f / 20.0).log10()).collect();
    let ends = FAINT_ENDS;
    let rules = Rules::default();
    c.check("12 lines at ticks are no grid of 15 lines", tick_fit(&xs, 300.0, ends, 15, None).is_none(), &"");
    let fit = tick_fit(&xs, 300.0, ends, rules.few_ticks, Some(0));
    c.check(
        "they are a grid of few lines",
        fit.as_ref().is_some_and(|f| f.hits == 12 && (f.a - 100.0).abs() < 0.5),
        &fit,
    );
    let more = [xs.clone(), vec![431.0]].concat();
    c.check(
        "not with one more line between them that is at no tick",
        tick_fit(&more, 300.0, ends, rules.few_ticks, Some(0)).is_none(),
        &"",
    );
    c.check("9 lines are too few", tick_fit(&xs[..9], 200.0, ends, rules.few_ticks, Some(0)).is_none(), &"");
    let fit = Fit { a: 100.0, b: 300.0, hits: 12, extra: 0, err: 0.0, resid: Vec::new(), few: false };
    c.check("few_lines: 12 lines at ticks", few_lines(&fit, &xs, &rules), &"");
    c.check("few_lines: not with a line between them at no tick", !few_lines(&fit, &more, &rules), &"");
    let outside = [xs.clone(), vec![20.0, 1100.0]].concat();
    c.check("few_lines: a line outside them is no matter", few_lines(&fit, &outside, &rules), &"");
    c.check("few_lines: not 9 lines", !few_lines(&fit, &xs[..9], &rules), &"");
    c.check(
        "few_lines: not a grid of 22 lines or more",
        !few_lines(&Fit { hits: 22, ..fit.clone() }, &xs, &rules),
        &"",
    );
    let case = case("w700-small-graph");
    let rgb = picture("w700-small-graph");
    let fails = failed_axes(&rgb, case, &Rules { few_ticks: 99, ..auto_kit::rules() });
    c.check("with no grid of few lines, the small graph's grid is not found", fails == ["axes_plot"], &fails);
}

#[test]
fn graph_of_another_colour_than_the_page() {
    let mut c = checks();
    let rgb = picture("w700-gray-page");
    let found = find_plot(&rgb, &rules());
    let g = found.grid();
    c.check(
        "the background is the graph's white, not the page's gray",
        g.is_some_and(|g| g.bg.iter().copied().fold(f64::INFINITY, f64::min) > 253.0),
        &g.map(|g| g.bg),
    );
    c.check("the dB grid lines are found", g.is_some_and(|g| g.hy.len() >= 8), &g.map(|g| g.hy.len()));
    let fails = failed_axes(&rgb, case("w700-gray-page"), &Rules { own_bg: 999.0, ..rules() });
    c.check(
        "with the picture's most common color only, its dB labels are not read",
        fails.contains(&"axes_db_labels"),
        &fails,
    );
}

#[test]
fn grid_lines_in_the_colour_of_the_page() {
    let mut c = checks();
    let mut rgb = Rgb::filled(100, 100, [249, 249, 249]);
    for y in 0..100 {
        for x in 59..100 {
            let v = if x == 59 {
                252
            } else if x < 90 {
                255
            } else {
                200
            };
            let i = (y * 100 + x) * 3;
            rgb.data[i..i + 3].copy_from_slice(&[v, v, v]);
        }
    }
    let rules = Rules::default();
    let got = other_backgrounds(&rgb, background(&rgb, None), &rules);
    c.check(
        "the next most common colors of a picture: its white and its gray",
        got.len() == 2 && (got[0][0] - 255.0).abs() < 1.0 && (got[1][0] - 200.0).abs() < 1.0,
        &got,
    );
    let rgb = picture("w700-pale-page");
    let fails = failed_axes(&rgb, case("w700-pale-page"), &Rules { other_bgs: 0, ..auto_kit::rules() });
    c.check("with the picture's most common color only, no grid is found", fails == ["axes_plot"], &fails);
}

#[test]
fn light_grid_lines_off_their_places() {
    let mut c = checks();
    let heavy = [0, 8, 15, 20, 24];
    let px: Vec<Peak> = LOGT
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let on = heavy.contains(&i);
            Peak { x: 100.0 + 400.0 * t + if on { 0.0 } else { 0.8 + 2.2 * t / 3.0 }, h: if on { 100.0 } else { 8.0 } }
        })
        .collect();
    let xs: Vec<f64> = px.iter().map(|q| q.x).collect();
    let rules = Rules::default();
    let fit = tick_fit(&xs, 300.0, ALL_ENDS, 15, None).expect("a grid");
    let off = |f: &Fit| (f.a + 3.0 * f.b - 1300.0).abs();
    c.check("with all lines alike, 20 kHz is over 1.5 px from its place", off(&fit) > 1.5, &off(&fit));
    let new = heavy_fit(&fit, &px, &rules);
    c.check(
        "weighted by height, it is within 0.3 px",
        off(&new) < 0.3 && (new.a - 100.0).abs() < 0.3,
        &(off(&new), new.a),
    );
    c.check("the fit's error stays that of the lines alike", new.err == fit.err && new.hits == fit.hits, &"");
    let exact: Vec<Peak> = LOGT
        .iter()
        .enumerate()
        .map(|(i, t)| Peak { x: 100.0 + 400.0 * t, h: if heavy.contains(&i) { 100.0 } else { 8.0 } })
        .collect();
    let fit = tick_fit(&exact.iter().map(|q| q.x).collect::<Vec<_>>(), 300.0, ALL_ENDS, 15, None).expect("a grid");
    c.check("a grid with every line in its place is left as it is", heavy_fit(&fit, &exact, &rules) == fit, &"");
}

#[test]
fn light_line_measured_off_beside_a_noise_peak() {
    let mut c = checks();
    let (a, b) = (100.0, 400.0);
    let places: Vec<usize> = LOGT.iter().map(|t| (a + b * t).round_ties_even() as usize).collect();
    let profile = |moved: i64| {
        let mut p = vec![0f32; 1500];
        for (i, &x) in places.iter().enumerate() {
            p[(x as i64 + if i == 13 { moved } else { 0 }) as usize] = 10.0;
        }
        p
    };
    let resid: Vec<f64> = (0..25).map(|i| if i == 12 { 2.9 } else { 0.2 }).collect();
    let fit = Fit { a, b, hits: 25, extra: 0, err: 2.9, resid, few: false };
    let rules = Rules::default();
    let new = narrow_err(&fit, &profile(0), 1.0, &rules);
    c.check(
        "every line is within 0.6 px by its three columns: the fit's error is that",
        new.err <= 0.6 && new.resid.len() == 25 && new.a == a,
        &new.err,
    );
    c.check(
        "a line 3 px from its place: the fit stays as it is",
        narrow_err(&fit, &profile(3), 1.0, &rules) == fit,
        &"",
    );
    let mut few = profile(0);
    few[places[5]] = 0.0;
    few[places[9]] = 0.0;
    c.check("fewer lines than the fit has: the fit stays as it is", narrow_err(&fit, &few, 1.0, &rules) == fit, &"");
    let good = Fit { err: 0.3, ..fit.clone() };
    c.check("a fit within the limit is not measured again", narrow_err(&good, &profile(0), 1.0, &rules) == good, &"");
    let off = Rules { narrow: false, ..Rules::default() };
    c.check("without the rule the fit stays as it is", narrow_err(&fit, &profile(0), 1.0, &off) == fit, &"");
}

/// plot_with's first pass given 17 frequency lines and its second pass no dB line (test_trace_real_page.py's
/// stand-ins for narrow_err and uniform_rows), each call counted.
#[derive(Default)]
struct FirstAndSecond {
    fits: AtomicUsize,
    rows: AtomicUsize,
}

impl Steps for FirstAndSecond {
    fn fit(&self, fit: Fit) -> Fit {
        let n = self.fits.fetch_add(1, Ordering::SeqCst) + 1;
        if n == 1 { Fit { hits: 17, few: false, ..fit } } else { fit }
    }

    fn rows(&self, rows: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
        let n = self.rows.fetch_add(1, Ordering::SeqCst) + 1;
        if n == 2 { Vec::new() } else { rows }
    }
}

#[test]
fn rows_from_the_page_s_colour_and_lines_from_the_graph_s() {
    let mut c = checks();
    let rgb = picture("w1000-gray-page");
    let whole = find_plot(&rgb, &rules());
    let steps = Arc::new(FirstAndSecond::default());
    let with = Rules { steps: Some(steps.clone()), ..rules() };
    let found = find_plot(&rgb, &with);
    let n = (steps.fits.load(Ordering::SeqCst), steps.rows.load(Ordering::SeqCst));
    c.check("the page's look-alike is found from two colors", n == (2, 2), &n);
    let g = found.grid();
    let whole_rows = whole.grid().map_or(0, |w| w.hy.len());
    c.check(
        "the grid has the second pass's 25 lines and the first pass's dB rows",
        g.is_some_and(|g| {
            g.fit.hits == 25
                && (3..=whole_rows).contains(&g.hy.len())
                && g.bg.iter().map(|v| (v - 255.0).abs()).fold(0.0, f64::max) <= 2.0
        }),
        &g.map(|g| (g.fit.hits, g.hy.len(), g.bg)),
    );
    let steps = Arc::new(FirstAndSecond::default());
    let without = Rules { steps: Some(steps), rows_kept: false, ..rules() };
    let found = find_plot(&rgb, &without);
    c.check(
        "without the rule the grid is the first pass's, 17 lines",
        found.grid().is_some_and(|g| g.fit.hits == 17),
        &found.grid().map(|g| g.fit.hits),
    );
}

#[test]
fn weak_line_between_two_db_lines() {
    let mut c = checks();
    let peaks = [
        (181.0, 1.7),
        (218.4, 4.2),
        (255.9, 7.7),
        (294.4, 2.5),
        (322.8, 2.7),
        (331.0, 20.6),
        (368.6, 2.5),
        (406.7, 7.7),
        (444.5, 2.5),
        (482.1, 9.4),
        (520.0, 2.5),
        (557.0, 9.4),
    ];
    let rules = Rules::default();
    let rows: Vec<i64> = uniform_rows(&peaks, &rules).iter().map(|q| q.0.round_ties_even() as i64).collect();
    c.check("the five dB lines are found", rows == [256, 331, 407, 482, 557], &rows);
    c.check(
        "without the second look: none",
        uniform_rows(&peaks, &Rules { weak_rows: 0, ..Rules::default() }).is_empty(),
        &"",
    );
    let three = [(10.0, 5.0), (25.0, 5.0), (90.0, 5.0)];
    c.check(
        "three peaks at no constant distance: still none",
        uniform_rows(&three, &rules).is_empty(),
        &uniform_rows(&three, &rules),
    );
}

#[test]
fn rows_fitted_again() {
    let mut c = checks();
    let rules = Rules::default();
    let truth: Vec<f64> = (0..5).map(|i| 40.0 + 50.0 * f64::from(i)).collect();
    let mut py: Vec<(f64, f64)> = truth.iter().map(|&r| (r, 100.0)).collect();
    py.push((146.0, 100.0));
    let got = uniform_rows(&py, &rules);
    c.check(
        "5 grid lines 50 pixels apart and a level line 6 pixels under the third: the 5 rows, each 0.1 pixels or less \
         from its grid line",
        got.len() == 5 && got.iter().zip(&truth).all(|(g, t)| (g.0 - t).abs() <= 0.1),
        &got,
    );
    let py: Vec<(f64, f64)> =
        (0..9).map(|i| (40.0 + 50.0 * f64::from(i) + if i % 2 == 1 { 0.6 } else { -0.6 }, 100.0)).collect();
    let got = uniform_rows(&py, &rules);
    c.check(
        "9 grid lines 0.6 pixels up and down in turn: 9 rows, each 0.35 pixels or less from the middle position",
        got.len() == 9 && got.iter().enumerate().all(|(i, g)| (g.0 - (40.0 + 50.0 * i as f64)).abs() <= 0.35),
        &got,
    );
}

/// The page's cream, which test_grid_check_fails paints grid lines over with.
const CREAM: [u8; 3] = [255, 247, 234];

/// Columns x0..x1 of rows y0..y1 painted in one colour.
fn paint(rgb: &mut Rgb, x0: i64, x1: i64, y0: i64, y1: i64, colour: [u8; 3]) {
    for y in y0..y1 {
        for x in x0..x1 {
            let i = ((y * rgb.width as i64 + x) * 3) as usize;
            rgb.data[i..i + 3].copy_from_slice(&colour);
        }
    }
}

/// Columns from..from + 5 of rows y0..y1 of `src` put at columns to..to + 5 of `dst`.
fn put_five(src: &Rgb, from: i64, dst: &mut Rgb, to: i64, y0: i64, y1: i64) {
    let w = src.width as i64;
    for y in y0..y1 {
        let (a, b) = (((y * w + from) * 3) as usize, ((y * w + to) * 3) as usize);
        dst.data[b..b + 15].copy_from_slice(&src.data[a..a + 15]);
    }
}

#[test]
fn grid_check_fails() {
    let mut c = checks();
    let case = case("w1000");
    let rgb = picture("w1000");
    let truth = field(case, "truth");
    let plot = field(truth, "plot");
    let (y0, y1) = (number(field(plot, "y0")) as i64 - 2, number(field(plot, "y1")) as i64 + 3);
    let ticks: Vec<f64> = list(field(truth, "ticks")).iter().map(number).collect();
    let column = |f: f64| -> i64 {
        let i = tracer::auto::TICKS.iter().position(|t| *t == f).expect("a tick");
        ticks[i].round_ties_even() as i64
    };
    let grid_check = |rgb: &Rgb| -> (bool, String) {
        let t = Truth::new(true_words(case));
        let a = axes(rgb, Some(&t), Want::Any, &rules(), None);
        let k = a.checks.iter().find(|k| k.name == "axes_grid");
        (k.is_some_and(|k| k.ok), k.map_or(String::new(), |k| k.reason.clone()))
    };
    let four_gone = || {
        let mut out = rgb.as_ref().clone();
        for f in [300.0, 400.0, 3000.0, 4000.0] {
            paint(&mut out, column(f) - 2, column(f) + 3, y0, y1, CREAM);
        }
        out
    };
    let (ok, why) = grid_check(&four_gone());
    c.check(
        "4 of the 25 frequency grid lines not in the picture, no other line between the 21: the grid check passes (a \
         website's graph with a line at some of the ticks only, trace_auto.few_lines)",
        ok && why == "21 of 25 frequency grid lines are in the positions of a graph from the website.",
        &why,
    );
    let x = column(3000.0);
    let mut moved_far = four_gone();
    put_five(&rgb, x - 2, &mut moved_far, x + 10, y0, y1);
    let (ok, why) = grid_check(&moved_far);
    c.check(
        "the same with the line of 3 kHz 12 pixels from its place, a line at no tick between the 21: the grid check \
         fails (only 21 of the 25)",
        !ok && why == "Found only 21 of 25 expected frequency grid lines",
        &why,
    );
    let mut moved_near = rgb.as_ref().clone();
    paint(&mut moved_near, x - 2, x + 3, y0, y1, CREAM);
    put_five(&rgb, x - 2, &mut moved_near, x + 1, y0, y1);
    let (ok, why) = grid_check(&moved_near);
    c.check(
        "the grid line of 3 kHz 3 pixels from its place (all 25 lines found, but one is too far): the grid check fails \
         (only 24 of the 25 in their positions)",
        !ok && why == "Found only 24 of 25 expected frequency grid lines",
        &why,
    );
}

#[test]
fn no_grid_and_no_panic_in_odd_pictures() {
    let mut c = checks();
    let rules = rules();
    let mut seed = 1u32;
    let mut noise = |w: usize, h: usize| {
        let data: Vec<u8> = (0..w * h * 3)
            .map(|_| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
                (seed >> 16) as u8
            })
            .collect();
        Rgb::new(w, h, data)
    };
    let odd = [
        ("1 x 1", Rgb::filled(1, 1, [0, 0, 0])),
        ("10 x 2000", noise(2000, 10)),
        ("2000 x 10", Rgb::filled(10, 2000, [0, 0, 0])),
        ("one color", Rgb::filled(900, 300, [12, 80, 200])),
        ("noise 900 x 1600", noise(1600, 900)),
        ("white", Rgb::filled(600, 400, [255, 255, 255])),
        ("an empty picture", Rgb::new(0, 0, Vec::new())),
    ];
    let found: Vec<(&str, bool)> = odd.iter().map(|(n, rgb)| (*n, find_plot(rgb, &rules).grid().is_some())).collect();
    c.check(
        "automatic read: find_plot finds no grid in a picture that isn't a graph, of any size (1 x 1, a row, a column, \
         one colour, noise, white, none), and never panics",
        found.iter().all(|(_, g)| !g),
        &found,
    );
}

#[test]
fn the_files_kept_small() {
    let mut c = checks();
    let files: Vec<std::path::PathBuf> = std::fs::read_dir(auto_dir())
        .expect("the fixtures folder")
        .map(|e| e.expect("a file of the folder").path())
        .collect();
    let size: u64 = files.iter().map(|p| p.metadata().map(|m| m.len()).unwrap_or(0)).sum();
    c.check(
        "automatic read: the committed look-alikes and records (fixtures\\auto) hold under 2 MB (the owner's core \
         pictures, about 10 MB for the whole tracer)",
        size < 2_000_000,
        &size,
    );
    let named: Vec<String> = cases()
        .iter()
        .map(|k| text(field(k, "file")).to_owned())
        .chain([text(field(part("text_only"), "file")).to_owned(), "auto.json".into(), "qt-digits.json".into()])
        .collect();
    let stray: Vec<String> =
        files.iter().filter_map(|p| p.file_name()?.to_str().map(String::from)).filter(|n| !named.contains(n)).collect();
    c.check("automatic read: every file in fixtures\\auto is a record's", stray.is_empty(), &stray);
    let mut unlike = Vec::new();
    for k in cases().iter().chain([part("text_only")]) {
        let file = text(field(k, "file"));
        let rgb = png_in(&auto_dir(), file);
        let m = rgb.mark();
        let want = field(k, "mark");
        let ours = (m.width as i64, m.height as i64, i64::from(m.crc32), i64::from(m.adler32));
        if ours
            != (
                int(field(want, "width")),
                int(field(want, "height")),
                int(field(want, "crc32")),
                int(field(want, "adler32")),
            )
        {
            unlike.push(file);
        }
    }
    c.check(
        "automatic read: each committed look-alike reads back as the picture 1.7.17 read (size, CRC-32 and Adler-32)",
        unlike.is_empty(),
        &unlike,
    );
}
