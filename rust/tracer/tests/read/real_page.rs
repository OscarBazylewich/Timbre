//! The whole reads of tests\tracer\test_trace_real_page.py, ported with their checks' names (its grid's and labels'
//! checks are in auto_*.rs): the look-alikes of real pages' traits read within 0.5 dB (a point's error the nearest of
//! the true curve within one pixel), and a graph whose dB labels only the drawn numbers read.

use crate::auto_kit;
use std::path::PathBuf;
use std::sync::OnceLock;

use crate::read_kit::*;
use testkit::{Checks, checks};
use tracer::auto::digits::{DrawnNumbers, FONTS};
use tracer::auto::{DRAWN, Rules, Want, auto_read};

use crate::auto_kit::{Truth, is_hz};

/// _read and _good: the read passes, and each point (20.5 Hz to 19.5 kHz) is within 0.5 dB of the true curve within
/// one pixel.
fn good(c: &mut Checks, case_name: &str, name: &str) {
    match (case(case_name), read(case_name)) {
        (Some(k), Some(got)) => {
            let r = got.r();
            let e = if r.ok { near_worst(k, r.points.as_deref()) } else { None };
            c.check(name, e.is_some_and(|e| e <= 0.5), &(e, failed(r)));
        }
        _ => c.skipped(NO_LOCAL, &[name]),
    }
}

#[test]
fn look_alikes_of_real_pages_read_within_half_a_db() {
    let mut c = checks();
    good(&mut c, "w1000-no-ends", "a graph with no line at 20 Hz and 20 kHz is read within 0.5 dB");
    for (name, case_name) in [
        ("one website's 12 lines", "w1000-one-website"),
        ("a small graph's 12 lines", "w700-small-graph"),
        ("a small graph's 16 lines", "w700-small-graph-16"),
    ] {
        good(&mut c, case_name, &format!("{name}: read within 0.5 dB"));
    }
    good(&mut c, "w700-gray-page", "a white graph in a light gray page is read within 0.5 dB");
    for w in [700, 1000] {
        good(
            &mut c,
            &format!("w{w}-pale-page"),
            &format!("{w} px: a graph with lines as light as the page is read within 0.5 dB"),
        );
    }
    good(&mut c, "w1300-light-labels", "light labels near the lines' ends: read within 0.5 dB");
}

#[test]
fn db_labels_written_on_their_grid_lines() {
    let mut c = checks();
    let k = case("w1000-labels-on-lines").expect("a committed look-alike");
    let got = read("w1000-labels-on-lines").expect("a committed look-alike");
    let r = got.r();
    let e = worst(&errors(r.points.as_deref(), &truth(k, "avg").expect("a true average"), 30.0, 15000.0));
    c.check("and the graph is read within 0.5 dB", r.ok && e.is_some_and(|e| e <= 0.5), &(failed(r), e));
}

/// Windows' font folder from the session's places, or why the drawn numbers' check skips.
fn drawn() -> Result<&'static DrawnNumbers, String> {
    static DRAWN_NUMBERS: OnceLock<DrawnNumbers> = OnceLock::new();
    let folder: Option<PathBuf> = testkit::session().places().fonts;
    let missing: Vec<&str> = FONTS
        .iter()
        .filter(|(_, file)| !folder.as_ref().is_some_and(|f| f.join(file).is_file()))
        .map(|(name, _)| *name)
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "Windows' font folder lacks {} here (the drawn numbers need all four)",
            missing.join(", ")
        ));
    }
    Ok(DRAWN_NUMBERS.get_or_init(|| DrawnNumbers::new(folder)))
}

#[test]
fn db_labels_read_with_no_text_reader() {
    let mut c = checks();
    let name = "trace_core.auto_read gives trace_auto the numbers' drawing, and a graph whose dB labels the reader does \
                not read passes all checks";
    let drawn = match drawn() {
        Ok(d) => d,
        Err(why) => return c.skipped(&why, &[name]),
    };
    let k = auto_kit::case("w1000");
    let rgb = auto_kit::picture("w1000");
    // (the frequency labels only: the dB labels are read with the drawn numbers, DRAWN on)
    let hz: Vec<_> = auto_kit::true_words(k).into_iter().filter(|w| is_hz(k, w)).collect();
    let rules = Rules { drawn: Some(DRAWN), ..Rules::default() };
    let r = auto_read(&rgb, Some(&Truth::new(hz)), false, "x", Want::Any, &rules, Some(drawn));
    c.check(name, r.ok, &failed(&r));
}
