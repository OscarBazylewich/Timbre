//! The whole reads of tests\tracer\test_trace_band_rules.py, ported with their checks' names (its rules on drawn bands
//! are in band_rules.rs): its look-alikes recorded by rust\tools\record_read_fixtures.py, read within 0.5 dB (a point's
//! error the nearest of the true curve within one pixel), the rules turned off as the Python tests turn them off, and
//! auto_read's choice between its reads.

use crate::read_kit::*;
use testkit::{Checks, checks};
use tracer::Tracer;
use tracer::auto::band::{COVER_OFF_WIDE, LOOSE_READS, Limits, Loose};
use tracer::auto::band_colour::PALE_AGAIN;
use tracer::auto::band_cuts::MAX_GAP;
use tracer::auto::labels::Check;
use tracer::auto::read::{AutoRead, Read, Way, auto_reads_with, choose, later_ways, read_once};
use tracer::auto::target::smooth_parts;

const CURVE: [&str; 3] = ["trace_curve", "trace_gaps", "trace_steps"];

fn within(c: &mut Checks, case_name: &str, name: &str) {
    match (case(case_name), read(case_name)) {
        (Some(k), Some(got)) => {
            let r = got.r();
            let e = near_worst(k, r.points.as_deref());
            c.check(name, r.ok && e.is_some_and(|e| e <= 0.5), &(r.ok, failed(r), e));
        }
        _ => c.skipped(NO_LOCAL, &[name]),
    }
}

/// The failed checks of a case read with other limits for every read (None: its picture isn't here).
fn failed_with(case_name: &str, base: Limits) -> Option<(Vec<&'static str>, AutoRead)> {
    let k = case(case_name)?;
    let rgb = picture(k)?;
    let p = prepared(k, &rgb);
    let (mut reads, i) = auto_reads_with(&p, base);
    let r = reads.swap_remove(i).result;
    Some((failed(&r), r))
}

fn only_curve_checks(f: &[&str]) -> bool {
    !f.is_empty() && f.iter().all(|n| CURVE.contains(n))
}

const LOOK_ALIKES: [(&str, u32, Option<u32>); 17] = [
    ("a steep pair of channels near the grid's end (before: passed 2.3 dB off)", 1800, Some(70)),
    ("an olive curve with a gray target line (the gray rule)", 500, Some(85)),
    ("a light blue curve in a small JPEG (the pale stages of the measurement's color)", 500, Some(85)),
    ("the widest piece ends before the grid's end, and the piece past it has both channels", 500, Some(70)),
    ("a level line beside a single curve for a few columns (no channel)", 500, Some(70)),
    ("a second line for a few columns, lost for much longer (no channel)", 1200, Some(30)),
    ("pieces of the gray target line with a little of the green curve's hue", 1000, Some(50)),
    ("the grid's light lines in a small JPEG (weak_ticks)", 500, Some(30)),
    ("the same with a dashed target line", 600, Some(30)),
    (
        "the gray target line under a narrow peak of a green curve (pale_lines; before: passed 1.3 dB off)",
        600,
        Some(50),
    ),
    ("one channel at its dip where the other is steep (no text: the edge is level for 3 columns)", 700, None),
    ("a JPEG's level steps on a steep part of two near channels (no text)", 600, Some(85)),
    ("a steep pair of thin lines whose band rises by under 8 pixels (no text step)", 500, None),
    ("13 or 14 of the grid's lines as strong peaks, in a page (find_plot's fit with the weak peaks)", 500, Some(30)),
    (
        "a steep pair whose tip is 2.05 rows from the bottom dB grid line's fitted row (comes_in; before, with the dB \
         grid lines' peaks joined: passed 6.3 dB off)",
        2400,
        Some(70),
    ),
    (
        "a green pair 4 dB apart in a JPEG: the parts of a track kept in their order from left to right (pale_lines; \
         out of order: refused for gaps)",
        700,
        Some(50),
    ),
    (
        "a green pair 1 dB apart in a small JPEG: a short piece near the band waits for no other piece (band's near \
         pieces; before: refused for gaps)",
        500,
        Some(70),
    ),
];

fn jpeg(q: Option<u32>) -> String {
    q.map_or("None".to_owned(), |q| q.to_string())
}

#[test]
fn look_alikes_that_the_rules_read() {
    let mut c = checks();
    for (i, (name, w, q)) in LOOK_ALIKES.iter().enumerate() {
        within(&mut c, &format!("rules-{i}"), &format!("{name}: read within 0.5 dB ({w} px, JPEG {})", jpeg(*q)));
    }
}

#[test]
fn second_read_with_the_wide_limit() {
    let mut c = checks();
    for (i, (name, w, q)) in [
        ("a light blue pair in a small JPEG", 500, 85),
        ("a red pair 4 dB apart with a gray target line", 700, 50),
        ("an orange pair 4 dB apart (the second of the wide limits)", 1200, 30),
    ]
    .iter()
    .enumerate()
    {
        let case_name = format!("second-{i}");
        within(&mut c, &case_name, &format!("{name}: read within 0.5 dB ({w} px, JPEG {q})"));
        let label = format!("{name}: with no second read, only the curve's checks fail");
        match read(&case_name) {
            None => c.skipped(NO_LOCAL, &[&label]),
            Some(got) => {
                let f = failed(&got.reads[0].result);
                c.check(&label, only_curve_checks(&f), &f);
            }
        }
    }
}

#[test]
fn reads_with_a_looser_limit() {
    let mut c = checks();
    for (i, (limit, name, w, q)) in [
        ("STEP_LINE", "one green curve with a gray target line", 800, 50),
        ("ENDS_ZONE", "an olive steep pair 4 dB apart", 500, 50),
        ("TEXT_RUNS", "a red steep pair with a gray target line", 600, 30),
    ]
    .iter()
    .enumerate()
    {
        let case_name = format!("loose-{i}");
        within(&mut c, &case_name, &format!("{name}: read within 0.5 dB ({w} px, JPEG {q})"));
        let label = format!("{name}: with no read with a looser {limit}, only the curve's checks fail");
        let (Some(k), Some(rgb)) = (case(&case_name), case(&case_name).and_then(picture)) else {
            c.skipped(NO_LOCAL, &[&label]);
            continue;
        };
        let p = prepared(k, &rgb);
        let first = read_once(&p, Way::default());
        let other = |l: &Loose| std::mem::discriminant(l) != std::mem::discriminant(&LOOSE_READS[i]);
        let ways = later_ways(&first.result, Limits::default())
            .map(|ws| ws.into_iter().filter(|w| w.loose.as_ref().is_none_or(other)).collect());
        let (mut reads, at) = choose(first, ways, |w| read_once(&p, w));
        let f = failed(&reads.swap_remove(at).result);
        c.check(&label, only_curve_checks(&f), &f);
    }
}

#[test]
fn narrow_peak_and_words_on_a_channel() {
    let mut c = checks();
    within(
        &mut c,
        "narrow-red-500-jpeg85",
        "a red steep pair, the legend away from the curve: read within 0.5 dB (500 px, JPEG 85)",
    );
    let label = "the same with no rule for a narrow peak: the rise at 16 kHz is a jump";
    match failed_with("narrow-red-500-jpeg85", Limits { step_hump: 99.0, ..Limits::default() }) {
        None => c.skipped(NO_LOCAL, &[label]),
        Some((f, _)) => {
            c.check(label, f == ["trace_steps"], &f);
        }
    }
    for (name, q, case_name) in
        [("an orange steep pair", "None", "words-orange-500"), ("an olive steep pair", "85", "words-olive-500-jpeg85")]
    {
        let labels = [
            format!("{name}, the legend's words on a channel at 5 kHz: refused for a jump (500 px, JPEG {q})"),
            format!("{name}: with no rule for a line that jumps, passed and more than 1 dB off"),
        ];
        match (case(case_name), read(case_name)) {
            (Some(k), Some(got)) => {
                let f = failed(got.r());
                c.check(&labels[0], f == ["trace_steps"], &f);
                let (f, r) =
                    failed_with(case_name, Limits { line_jump: 99.0, ..Limits::default() }).expect("the picture");
                let e = near_worst(k, r.points.as_deref());
                c.check(&labels[1], r.ok && e.is_some_and(|e| e > 1.0), &(f, e));
            }
            _ => c.skipped(NO_LOCAL, &[&labels[0], &labels[1]]),
        }
    }
}

#[test]
fn part_with_no_curve_where_the_curve_goes_on_evenly() {
    let mut c = checks();
    for (name, w, q, case_name) in [
        (
            "an olive pair with a gray target line, 7 columns of a lost channel left out",
            500,
            50,
            "gap-olive-500-jpeg50",
        ),
        ("a green pair 2 dB apart, 13 columns of a lost channel left out", 700, 30, "gap-green-700-jpeg30"),
    ] {
        within(&mut c, case_name, &format!("{name}: read within 0.5 dB ({w} px, JPEG {q})"));
        let label = format!("{name}: with no such test, a gap");
        match failed_with(case_name, Limits { gap_straight: MAX_GAP, ..Limits::default() }) {
            None => c.skipped(NO_LOCAL, &[&label]),
            Some((f, _)) => {
                c.check(&label, f == ["trace_gaps"], &f);
            }
        }
    }
}

/// A read for the choice: these checks failed (none: one passed check), its marker in out_words, a target line alone
/// or not, its band's lost columns.
fn made(failed: &[&'static str], marker: &str, target_only: bool, lost: usize) -> Read {
    let checks: Vec<Check> = if failed.is_empty() {
        vec![Check { name: "axes_plot", ok: true, reason: String::new() }]
    } else {
        failed.iter().map(|&n| Check { name: n, ok: false, reason: String::new() }).collect()
    };
    Read {
        way: Way::default(),
        result: AutoRead {
            ok: failed.is_empty(),
            tracer: Tracer::new(),
            checks,
            curve: None,
            target: None,
            points: None,
            target_points: None,
            plot: None,
            seconds: 0.0,
            out_words: marker.to_owned(),
            target_only,
        },
        lost: Some(lost),
        targets: Vec::new(),
    }
}

/// A later read's way as the choice asked for it: COVER_OFF's place, the looser limit, the paler limit.
type Asked = (f64, Option<Loose>, Option<(i64, f64)>);

/// auto_read's choice with `first` as the first read and `later` for each other read (its band lost `lost` columns):
/// the result's marker, and the ways of the reads after the first (cover_off, the looser limit, the paler limit).
fn run(first: &Read, later: &Read, lost: usize) -> (String, Vec<Asked>) {
    let mut asked = Vec::new();
    let ways = later_ways(&first.result, Limits::default());
    let (mut reads, i) = choose(first.clone(), ways, |w| {
        asked.push((w.limits.cover_off, w.loose, w.pale));
        let mut r = later.clone();
        r.lost = Some(lost);
        r
    });
    (reads.swap_remove(i).result.out_words, asked)
}

#[test]
fn which_read_is_the_result() {
    let mut c = checks();
    let good = made(&[], "good", false, 0);
    let wide: Vec<Asked> = COVER_OFF_WIDE.iter().map(|&v| (v, None, None)).collect();
    let mut every = wide.clone();
    for base in [Limits::default().cover_off, COVER_OFF_WIDE[0]] {
        every.extend(LOOSE_READS.iter().map(|&l| (base, Some(l), None)));
    }
    let (r, asked) = run(&good, &good, 0);
    c.check("the first read passes: no second read", r == "good" && asked.is_empty(), &asked);
    let first = made(&["axes_db_labels", "trace_curve"], "first", false, 0);
    let (r, asked) = run(&first, &good, 0);
    c.check("a check of the axes fails too: no second read", r == "first" && asked.is_empty(), &asked);
    let first = made(&["trace_curve", "trace_gaps"], "first", false, 0);
    let (r, asked) = run(&first, &good, 0);
    c.check(
        "only the curve's checks fail, and the read with the first wide limit passes: that read",
        r == "good" && asked == wide[..1],
        &asked,
    );
    let (r, asked) = run(&first, &good, 3);
    c.check(
        "the other reads pass with a channel lost in 3 columns: the first read, after the wide limits, the looser \
         limits, and the looser limits with the first wide one",
        r == "first" && asked == every,
        &asked,
    );
    let (r, asked) = run(&first, &made(&[], "alone", true, 0), 0);
    c.check("the wide reads see a target line alone: the first read", r == "first", &asked);
    let alone = made(&["trace_curve"], "alone", true, 0);
    let (r, asked) = run(&alone, &good, 0);
    c.check(
        "the first read is a target line alone that fails: no second read",
        r == "alone" && asked.is_empty(),
        &asked,
    );
    let alone = made(&["trace_single"], "alone", true, 0);
    let (r, asked) = run(&alone, &good, 0);
    let pale: Vec<Asked> = PALE_AGAIN.iter().take(1).map(|&v| (Limits::default().cover_off, None, Some(v))).collect();
    c.check(
        "the first read is a target line alone with a second line: the read with the paler limit",
        r == "good" && asked == pale,
        &asked,
    );
    let (r, asked) = run(&alone, &made(&[], "later alone", true, 0), 0);
    c.check("the paler reads see a target line alone too: the first read", r == "alone", &asked);
    let (r, asked) = run(&first, &made(&["trace_steps"], "fails", false, 0), 0);
    c.check("the other reads fail: the first read", r == "first" && asked == every, &asked);
}

#[test]
fn target_alone_in_a_jpeg() {
    let mut c = checks();
    for (w, q) in [(1200, 50), (800, 70)] {
        within(
            &mut c,
            &format!("look-dashed-{w}-jpeg{q}"),
            &format!("a dashed target line alone, {w} px, JPEG {q}: read within 0.5 dB"),
        );
    }
}

#[test]
fn pale_curve_beside_a_target_line() {
    let mut c = checks();
    let names = [
        "a pale green curve with a dashed target line, 600 px, JPEG 30: the measurement within 0.5 dB (not a target \
         line alone)",
        "the same with no second read: the read fails (a target line and a second line)",
    ];
    match (case("pale-curve-600-jpeg30"), read("pale-curve-600-jpeg30")) {
        (Some(k), Some(got)) => {
            let r = got.r();
            let e = near_worst(k, r.points.as_deref());
            c.check(
                names[0],
                r.ok && !r.target_only && e.is_some_and(|e| e <= 0.5),
                &(r.ok, failed(r), r.target_only, e),
            );
            // (with no paler read the first read is the result)
            let first = &got.reads[0].result;
            c.check(names[1], !first.ok && failed(first) == ["trace_single"], &failed(first));
        }
        _ => c.skipped(NO_LOCAL, &names),
    }
}

#[test]
fn a_line_of_fewer_than_three_points_stays_as_it_is() {
    let mut c = checks();
    let got: Vec<(Vec<i64>, Vec<f64>)> = [(vec![], vec![]), (vec![5], vec![10.0]), (vec![5, 6], vec![10.0, 40.0])]
        .iter()
        .map(|(xs, ys)| smooth_parts(xs, ys, 2.0, 500.0, &[], &[]))
        .collect();
    c.check(
        "a line of 0, 1 or 2 points comes back as it is",
        got == [(vec![], vec![]), (vec![5], vec![10.0]), (vec![5, 6], vec![10.0, 40.0])],
        &got,
    );
}
