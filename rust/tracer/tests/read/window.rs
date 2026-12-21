//! What the tracer's window shows after the automatic read (trace_window.take_read and auto_words): the tab, the
//! status line, 1 Axes' note and 3 Save's note, on the reads of test_trace_target_save.py's look-alikes and others
//! recorded by rust\tools\record_read_fixtures.py. (test_trace_target_save.py's checks are of the window itself and
//! keep their names for it; these are the words they show, TR-1206 to 1211.)

use crate::auto_kit;
use crate::read_kit::*;
use regex::Regex;
use testkit::checks;
use tracer::Rgb;
use tracer::auto::read::{NOT_GRAPH, READ_FAILED, READING, auto_words, correct_step, read_error};
use tracer::auto::target::{KIND_NOT_TARGET, MORE_TARGETS};
use tracer::auto::{Want, auto_read};

const NBSP: char = '\u{a0}';

fn result(name: &str) -> Option<std::sync::Arc<CaseRead>> {
    read(name)
}

#[test]
fn words_after_a_read_that_passed() {
    let mut c = checks();
    let got = result("w1000").expect("w1000");
    let r = got.r();
    let note = auto_words(&r.auto_note("Sample IEM", "Sample.Site"), false, false);
    c.check(
        "automatic read: all checks passed: 3 Save, an empty status line, and 3 Save's note names the entry and its site \
         and says to verify the curve, then Add as measurement",
        r.tab() == 2
            && r.status().is_empty()
            && note == "Traced graph for \u{201c}Sample IEM\u{201d} from \u{201c}Sample.Site\u{201d}. Verify it against the image, then click Add as measurement.",
        &(r.tab(), r.status(), &note),
    );
    let bare = auto_words(&r.auto_note("Sample IEM", ""), true, false);
    c.check(
        "automatic read: 3 Save's note with no site, for Add as target",
        bare == "Traced graph for \u{201c}Sample IEM\u{201d}. Verify it against the image, then click Add as target.",
        &bare,
    );
    let got = result("target-solid-1000").expect("a committed look-alike");
    let r = got.r();
    let (meas, target) = (
        auto_words(&r.auto_note("Sample IEM", "Sample.Site"), false, r.target.is_some()),
        auto_words(&r.auto_note("Sample IEM", "Sample.Site"), true, r.target.is_some()),
    );
    c.check(
        "automatic read: a target line beside the measurement: 3 Save's note says how to add it, for Add as measurement \
         and for Add as target",
        meas.ends_with(
            "then click Add as measurement. A target line was also detected; use \u{201c}Add the target line as target\u{2026}\u{201d} to save it.",
        ) && target.ends_with(
            "then click Add as target. A target line was also detected: use \u{201c}Add the target line as target\u{2026}\u{201d} to save it instead of the Average curve.",
        ),
        &(meas, target),
    );
    let tracer = r.clone().into_tracer();
    c.check(
        "automatic read: the tracer the window takes has the target line marked as the website's line",
        tracer.curves.iter().filter(|q| q.website_line).count() == 1
            && tracer.curves[1].website_line
            && tracer.curves[1].target,
        &tracer.curves.iter().map(|q| (q.target, q.website_line)).collect::<Vec<_>>(),
    );
    let got = result("steep-1000").expect("a committed look-alike");
    let r = got.r();
    let note = auto_words(&r.auto_note("Sample IEM", "Sample.Site"), false, false);
    c.check(
        "automatic read: a curve out of the grid at an end: 3 Save's note has the read's words, then the instruction on a \
         new line",
        r.ok && !r.out_words.is_empty()
            && note == format!(
                "Traced graph for \u{201c}Sample IEM\u{201d} from \u{201c}Sample.Site\u{201d}. {}\nVerify it against the image, then click Add as measurement.",
                r.out_words
            ),
        &note,
    );
    let long = "N".repeat(100);
    let cut = r.auto_note(&long, "Sample.Site");
    c.check(
        "automatic read: 3 Save's note shows 80 characters of a long name at most, then \u{2026}",
        cut.starts_with(&format!("Traced graph for \u{201c}{}\u{2026}\u{201d}", "N".repeat(80))),
        &cut,
    );
}

#[test]
fn words_of_a_target_line_alone() {
    let mut c = checks();
    let got = result("graph-1200-target").expect("a committed look-alike");
    let r = got.r();
    let note = auto_words(&r.auto_note("Sample Target", "Sample.Site"), true, false);
    let pattern = Regex::new(
        "^Traced target \u{201c}Sample Target\u{201d} from \u{201c}Sample\\.Site\u{201d}\\. Target traced from \\d+(\\.\\d)? Hz to \\d+(\\.\\d)? kHz\nVerify it against the image, then click Add as target\\.$",
    )
    .expect("a pattern");
    c.check(
        "automatic read: an entry of a target, a picture with only the target line: the read is OK, 3 Save, the one \
         curve is the target line (\"Target\", marked), and 3 Save's note says that the app traced the target, from \
         which frequency to which, and Add as target",
        r.ok && r.target_only
            && r.tab() == 2
            && r.tracer.curves.iter().map(|q| (q.label.as_str(), q.target)).collect::<Vec<_>>() == [("Target", true)]
            && pattern.is_match(&note),
        &(r.ok, r.tab(), &note),
    );
    let got = result("alone-solid-1000").expect("a committed look-alike");
    let r = got.r();
    let note = auto_words(&r.auto_note("Sample Target", "Sample.Site"), true, false);
    c.check(
        "automatic read: an entry with no kind, a picture with only a target line: a target, and the same note",
        r.ok && r.target_only && pattern.is_match(&note),
        &note,
    );
}

#[test]
fn status_line_of_a_failed_read() {
    let mut c = checks();
    let head = "Couldn't auto-trace this image. ";
    let step = correct_step();
    let got = result("alone-solid-1000-measurement").expect("a committed look-alike");
    let r = got.r();
    c.check(
        "automatic read: an entry of a measurement, a picture with only a target line: 2 Trace, the reason of a \
         measurement, the sentence about the gray line and the step to correct, and no curve",
        r.tab() == 1
            && r.status()
                == format!("{head}No colored measurement curve found. If only a target is shown, enable the measurement on the graph\n{step}")
            && !r.tracer.curves.iter().any(|q| q.has_data()),
        &r.status(),
    );
    let got = result("graph-1200-measurement").expect("a committed look-alike");
    let r = got.r();
    let want = format!(
        "{head}Detected dB range is -20 to 20 dB. Unusual range for an IEM or headphone graph. If only a target is \
         shown, enable the measurement on the graph\n{step}"
    );
    c.check(
        "automatic read: an entry of a measurement, the website's graph of a target: 1 Axes, the reason of the dB axis \
         with the sentence about the gray line and the step to correct, also as 1 Axes' note",
        r.tab() == 0 && r.status() == want && r.axes_note().as_deref() == Some(want.as_str()) && !r.read_labels_after(),
        &(r.tab(), r.status()),
    );
    let got = result("target-solid-1000-target").expect("a committed look-alike");
    let r = got.r();
    c.check(
        "automatic read: an entry of a target, a picture with a measurement across the target line: 2 Trace, and the \
         status line tells to remove the measurement and to copy a new picture",
        r.tab() == 1 && r.status() == format!("{head}{KIND_NOT_TARGET}\n{NOT_GRAPH}") && r.axes_note().is_none(),
        &r.status(),
    );
    let names =
        ["automatic read: an entry of a target, a picture with two target lines: 2 Trace, and the status line \
                  tells to show only one target and to copy a new picture"];
    match result("two-targets-1396-target") {
        None => c.skipped(NO_LOCAL, &names),
        Some(got) => {
            let r = got.r();
            c.check(names[0], r.tab() == 1 && r.status() == format!("{head}{MORE_TARGETS}\n{NOT_GRAPH}"), &r.status());
        }
    }
    let r = auto_read(&Rgb::filled(600, 400, [255, 255, 255]), None, false, "x", Want::Any, &auto_kit::rules(), None);
    c.check(
        "automatic read: not a graph: the status line on one line, 1 Axes, and the labels then read as for any picture",
        r.tab() == 0
            && r.status() == "Couldn't auto-trace this image. No graph grid found. Copy a new graph image and paste it here (Ctrl+V)."
            && r.read_labels_after()
            && r.axes_note().is_none(),
        &r.status(),
    );
    let got = result("dip-out-1000").expect("a committed look-alike");
    let r = got.r();
    c.check(
        "automatic read: a failed check of the curve: 2 Trace, the first failed check's reason, then the step to correct \
         on a new line with no space at a line's end",
        r.tab() == 1
            && r.status() == format!("{READ_FAILED} {}\n{step}", reason(r, "trace_gaps"))
            && r.status().lines().all(|l| !l.ends_with(' ')),
        &r.status(),
    );
}

#[test]
fn fixed_words() {
    let mut c = checks();
    c.check(
        "automatic read: the status line while the read runs, after an error of the read, and the step to correct (a \
         no-break space between a tab's number and its name)",
        READING == "Analyzing graph\u{2026}"
            && read_error() == format!("Couldn't auto-trace this image. Complete 1{NBSP}Axes and 2{NBSP}Trace manually, then go to 3{NBSP}Save.")
            && correct_step() == format!("Fix this step, then go to 3{NBSP}Save."),
        &(READING, read_error(), correct_step()),
    );
}
