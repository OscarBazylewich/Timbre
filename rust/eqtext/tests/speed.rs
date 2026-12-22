//! Long EQ texts read quickly. A test program of its own: the runner runs each crate's `speed` with nothing beside it.

use std::fmt::Write as _;
use std::time::Instant;

use eqtext::{FS, read};
use testkit::{checks, seconds};

#[test]
fn texts_with_many_different_lines_left_out_read_quickly() {
    // (each reason was looked for in the list of those seen before it, and each Peace section in the list of sections,
    // where 1.7.17 had dicts: these texts took 9 s and 27 s to read, now 0.23 s and 0.08 s; measured 2026-12-19)
    let mut c = checks();
    let lines = 100_000;
    let mut text = String::from("Filter: ON HP Fc 30 Hz\n");
    for hz in 20_001..=20_000 + lines {
        writeln!(text, "{hz} 1 1").expect("text grows");
    }
    text.push_str("Filter: ON HP Fc 40 Hz\n20001 1 1\n");
    let started = Instant::now();
    let r = read(&text, FS);
    let took = started.elapsed();
    let outside = |hz: usize| format!("a filter with frequency ({hz}) outside 20–20000 Hz");
    c.check(
        "eqtext: a text with 100,000 different lines left out (filters outside the limits) reads in under 1 s (more \
         on a busy PC), each named once in the order first seen, one seen again counted",
        took < seconds(1.0)
            && r.filters.is_empty()
            && r.left_out.len() == lines + 1
            && r.left_out[0] == "2 high-pass filters"
            && r.left_out[1] == format!("{} ×2", outside(20_001))
            && r.left_out[2] == outside(20_002)
            && r.left_out[lines] == outside(20_000 + lines),
        &(took, r.left_out.len(), r.left_out.first(), r.left_out.get(1), r.left_out.last()),
    );
    let sections = 200_000;
    let mut peace = String::from("[Frequencies]\nFrequency1=100\n[Gains]\nGain1=1\n[Qualities]\nQuality1=1\n");
    for speaker in 1..=sections {
        writeln!(peace, "[Gains{speaker}]").expect("text grows");
    }
    writeln!(peace, "[gains1]\nGain1=1\n[GAINS{sections}]\nGain1=2").expect("text grows");
    peace.push_str("[FREQUENCIES]\nFrequency2=200\n[gains]\nGain2=2\n[Qualities]\nQuality2=2\n");
    let started = Instant::now();
    let r = read(&peace, FS);
    let took = started.elapsed();
    let got: Vec<(f64, f64, f64)> = r.filters.iter().map(|f| (f.freq, f.gain, f.q)).collect();
    c.check(
        "eqtext: a Peace preset with 200,000 sections reads in under 1 s (more on a busy PC), a section opened again \
         (in other capitals) going on where it was, and the other speakers with a gain counted once each",
        took < seconds(1.0)
            && got == [(100.0, 1.0, 1.0), (200.0, 2.0, 2.0)]
            && r.left_out == ["per-speaker filters (Peace) ×2"],
        &(took, got, r.left_out),
    );
}
