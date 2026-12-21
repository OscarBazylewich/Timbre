//! The whole automatic read with Windows' own text reader (winsys's), ported from test_trace_website.py's
//! test_real_reader with its checks' names: skipped, saying why, where Windows has no text reader (as on GitHub).

mod auto_kit;
mod band_kit;
mod common;
mod read_kit;

use base::text_reader::ReadError;
use read_kit::*;
use testkit::checks;
use tracer::auto::{Want, read_with};

#[test]
fn real_reader() {
    let mut c = checks();
    let names = [
        "real text reader, 1000 px PNG: 15 or more frequency labels and 3 or more dB labels agree, all checks pass",
        "real text reader, 1000 px PNG: the read takes less than 2 s",
        "real text reader, labels 10 times too high: the frequency range check fails",
    ];
    let reader = winsys::ocr::windows_reader();
    match reader.engine().engine() {
        Ok(_) => {}
        Err(ReadError::Unavailable(words)) => {
            return c.skipped(&format!("Windows has no text reader here ({words})"), &names);
        }
        Err(ReadError::Failed(words)) => {
            return c.skipped(&format!("Windows' text reader didn't start here ({words})"), &names);
        }
    }
    let k = case("w1000").expect("w1000");
    let rgb = picture(k).expect("w1000's picture");
    let r = read_with(&rgb, &reader, false, "Sample IEM", Want::Any, None);
    let count =
        |name: &str| reason(&r, name).split_whitespace().next().and_then(|w| w.parse::<usize>().ok()).unwrap_or(0);
    let e = errors(r.points.as_deref(), &truth(k, "avg").expect("a true average"), 20.5, 19500.0);
    c.check(
        names[0],
        r.ok && count("axes_hz_labels") >= 15 && count("axes_db_labels") >= 3 && mean(&e).is_some_and(|m| m < 0.1),
        &(failed(&r), reason(&r, "axes_hz_labels"), reason(&r, "axes_db_labels"), mean(&e)),
    );
    c.check(
        names[1],
        0.0 < r.seconds && r.seconds < testkit::seconds(2.0).as_secs_f64(),
        &format!("{:.2} s", r.seconds),
    );
    match case("w1000-ten-times-high").and_then(picture) {
        None => c.skipped(NO_LOCAL, &names[2..]),
        Some(high) => {
            let r = read_with(&high, &reader, false, "Sample IEM", Want::Any, None);
            c.check(
                names[2],
                failed(&r).contains(&"axes_hz_range") && reason(&r, "axes_hz_range").contains("200 Hz to 200 kHz"),
                &(failed(&r), reason(&r, "axes_hz_range")),
            );
        }
    }
}
