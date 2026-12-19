//! EQ files (tests\switcher\test_eqfile.py, ported): what a profile's EQ file holds (the filters switched on, the
//! pre-amp, a GraphicEQ), which files are refused, and a profile's name from its file's name.

use eqtext::{Summary, summary};
use testkit::checks;

#[test]
fn filters_and_preamp() {
    let mut c = checks();
    let s = summary(std::str::from_utf8(testkit::apo::EARPODS).expect("the stand-in file is UTF-8"));
    c.check(
        "eq files: filters switched on and the pre-amp counted",
        s == Ok(Summary { filters: 2, preamp: -26.7, graphic: false }),
        &s,
    );
}

#[test]
fn graphic_eq_and_decimal_comma() {
    let mut c = checks();
    let s = summary("Preamp: -3,3 dB\nGraphicEQ: 20 -1; 1000 0; 20000 2\n");
    c.check(
        "eq files: a GraphicEQ, and a decimal comma",
        s == Ok(Summary { filters: 0, preamp: -3.3, graphic: true }),
        &s,
    );
}

#[test]
fn refused() {
    let mut c = checks();
    let texts = ["Device: Speakers\nPreamp: 1 dB", "Include: other.txt\n", "Convolution: room.wav\n", "hello\n", ""];
    let refused: Vec<String> =
        texts.iter().filter_map(|t| summary(t).err()).map(|e| e.0.chars().take(12).collect()).collect();
    c.check(
        "eq files: a Device or Include line, a convolution by a short path, and no EQ at all are refused",
        refused.len() == 5,
        &refused,
    );
    // (no check of its own, as in the Python test: the test fails here if a convolution with a full path, which works
    // anywhere, were refused)
    summary("Convolution: C:\\IRs\\room.wav\n").expect("a convolution with a full path is kept");
}

#[test]
fn name_from_file() {
    let mut c = checks();
    let names: Vec<String> = [
        "Truthear GATe to Harman - Best fit - filters.txt",
        "Samson SR950 ParametricEQ.txt",
        "Moondrop Aria EqualizerAPO.txt",
        "EQ.txt",
    ]
    .iter()
    .map(|n| eqtext::name_from_file(n))
    .collect();
    c.check(
        "eq files: a profile's name leaves out where the file came from",
        names == ["Truthear GATe to Harman", "Samson SR950", "Moondrop Aria", "EQ"],
        &names,
    );
}
