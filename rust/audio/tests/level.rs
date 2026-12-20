//! The on/off hotkey's level match is Listen's (tests\listen\test_hotkey_level.py, its Listen side): how loud an EQ
//! plays next to none, worked out from its file as Equalizer APO plays it (eqtext's level, the hotkey's), against what
//! Listen's engine makes of the same filters with Same level on: EQ off's gain less the EQ's is the EQ's loudness.
//! The measure is eqtext's for both (eqtext\tests\level.rs checks the measure itself against Python's).

mod common;

use audio::Engine;
use common::{pk, version};
use eqtext::EqFilter;
use eqtext::level::FS;
use testkit::checks;

fn shelf(kind: &str, freq: f64, gain: f64, q: f64) -> EqFilter {
    EqFilter { kind: kind.to_owned(), freq, gain, q, enabled: true }
}

/// Listen's measure of these filters plus a pre-amp: the engine's gains with Same level on.
fn listen_level(filters: &[EqFilter], preamp: f64) -> f64 {
    let mut eng = Engine::new(FS);
    eng.set_versions(&[version("off", &[]), version("eq", filters)]);
    let gains = eng.levels();
    gains[0].db - gains[1].db + preamp
}

#[test]
fn loudness_as_listen_measures_it() {
    let mut c = checks();
    let off = EqFilter { enabled: false, ..pk(500.0, 9.0, 1.0) };
    let cases = [
        (
            "Filter 1: ON PK Fc 100 Hz Gain 6 dB Q 0.7\nFilter 2: ON PK Fc 3000 Hz Gain -4 dB Q 2",
            vec![pk(100.0, 6.0, 0.7), pk(3000.0, -4.0, 2.0)],
            0.0,
        ),
        (
            "Preamp: -6.4 dB\nFilter 1: ON LSC Fc 105 Hz Gain 6.4 dB Q 0.7\nFilter 2: ON HSC Fc 10000 Hz Gain -2.1 dB Q 0.7",
            vec![shelf("LSQ", 105.0, 6.4, 0.7), shelf("HSQ", 10000.0, -2.1, 0.7)],
            -6.4,
        ),
        (
            "Preamp: -3 dB\nFilter 1: ON PK Fc 2000 Hz Gain 5 dB Q 1\nFilter 2: OFF PK Fc 500 Hz Gain 9 dB Q 1",
            vec![pk(2000.0, 5.0, 1.0), off],
            -3.0,
        ),
    ];
    let got: Vec<(f64, f64)> = cases
        .iter()
        .map(|(text, filters, preamp)| {
            (eqtext::level(text, FS).db, eqtext::py::round(listen_level(filters, *preamp), 2))
        })
        .collect();
    c.check(
        "level: an EQ's loudness next to none, worked out in plain Python from its file (pre-amps, peaks, shelves, a \
         switched-off filter left out), is Listen's measure within 0.02 dB",
        got.iter().all(|(a, b)| (a - b).abs() <= 0.02),
        &got,
    );
}
