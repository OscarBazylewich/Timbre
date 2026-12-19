//! How loud an EQ plays next to none: the on/off hotkey's level match is Listen's measure (tests\listen\
//! test_hotkey_level.py, ported), what it can and can't measure (tests\switcher\test_compare_off.py's level case),
//! any pre-amp or GraphicEQ a finite loudness (test_hostile_settings.py's), and a profile's file measured again only
//! when it changed (switcher\core.py's _level_of).

use std::time::{Duration, SystemTime};

use eqtext::level::{FS, LevelCache, grid, loudness};
use eqtext::{EqFilter, level};
use testkit::{checks, session};

fn pk(kind: &str, freq: f64, gain: f64, q: f64) -> EqFilter {
    EqFilter { kind: kind.to_owned(), freq, gain, q, enabled: true }
}

/// Listen's measure of these filters, plus a pre-amp.
fn listen_level(filters: &[EqFilter], preamp: f64) -> f64 {
    let curves: Vec<curves::Filter> = filters.iter().map(EqFilter::curve).collect();
    let g = curves::filters::filters_db(grid(), &curves, 48000.0);
    let gains: [f64; 241] = std::array::from_fn(|i| g[i] + preamp);
    loudness(&gains)
}

#[test]
fn loudness_as_listen_measures_it() {
    let mut c = checks();
    let cases = [
        (
            "Filter 1: ON PK Fc 100 Hz Gain 6 dB Q 0.7\nFilter 2: ON PK Fc 3000 Hz Gain -4 dB Q 2",
            vec![pk("PK", 100.0, 6.0, 0.7), pk("PK", 3000.0, -4.0, 2.0)],
            0.0,
        ),
        (
            "Preamp: -6.4 dB\nFilter 1: ON LSC Fc 105 Hz Gain 6.4 dB Q 0.7\nFilter 2: ON HSC Fc 10000 Hz Gain -2.1 dB Q 0.7",
            vec![pk("LSQ", 105.0, 6.4, 0.7), pk("HSQ", 10000.0, -2.1, 0.7)],
            -6.4,
        ),
        (
            "Preamp: -3 dB\nFilter 1: ON PK Fc 2000 Hz Gain 5 dB Q 1\nFilter 2: OFF PK Fc 500 Hz Gain 9 dB Q 1",
            vec![pk("PK", 2000.0, 5.0, 1.0)],
            -3.0,
        ),
    ];
    let got: Vec<(f64, f64)> = cases
        .iter()
        .map(|(text, filters, preamp)| (level(text, FS).db, eqtext::py::round(listen_level(filters, *preamp), 2)))
        .collect();
    c.check(
        "level: an EQ's loudness next to none, worked out in plain Python from its file (pre-amps, peaks, shelves, a \
         switched-off filter left out), is Listen's measure within 0.02 dB",
        got.iter().all(|(a, b)| (a - b).abs() <= 0.02),
        &got,
    );
}

#[test]
fn what_level_can_and_cannot_measure() {
    let mut c = checks();
    let graphic = level("GraphicEQ: 20 0; 1000 0; 2000 6; 20000 6", FS);
    let flat = level("Preamp: 0 dB", FS);
    let conv = level("Preamp: -2 dB\nConvolution: C:\\x.wav", FS);
    let chan = level("Channel: L\nFilter 1: ON PK Fc 1000 Hz Gain 10 dB Q 1\nChannel: all\nPreamp: -1 dB", FS);
    let other = level("Filter 1: ON LP Fc 2000 Hz\nFilter 2: ON IIR Order 2 Coefficients 1 0 0 1 0 0", FS);
    c.check(
        "level: a graphic EQ's points count (straight between them on a log scale); a convolution is said to be left \
         out (incomplete); a part for some channels only is passed over; low-pass filters count, a word APO doesn't \
         take is said",
        graphic.db > 2.0
            && graphic.complete
            && flat.db == 0.0
            && conv.db == -2.0
            && !conv.complete
            && chan.db == -1.0
            && chan.complete
            && other.db < -1.0
            && !other.complete,
        &(graphic, flat, conv, chan, other),
    );
}

#[test]
fn extreme_numbers_in_a_profile() {
    // (Preamp: -5000 dB or 4000 dB, GraphicEQ of -5000: 10 ** (g / 10) overflowed or log10(0) failed, and the Devices
    // screen and APO's file failed for that device)
    let mut c = checks();
    let texts = [
        "Preamp: -5000 dB",
        "Preamp: 4000 dB",
        "GraphicEQ: 20 -5000; 20000 -5000",
        "GraphicEQ: 20 5000",
        "Preamp: 9999999999999999999999999999 dB",
        "Preamp: nan dB",
        "Preamp: -3 dB",
        "Filter 1: ON PK Fc 1000 Hz Gain 1e308 dB Q 1",
        "Filter 1: ON LS Fc 100 Hz Gain 20000 dB Q 0.7",
    ];
    let said: Vec<(&str, f64)> = texts.iter().map(|t| (*t, level(t, FS).db)).collect();
    c.check(
        "level: any pre-amp or GraphicEQ gives a finite loudness",
        said.iter().all(|(_, db)| db.is_finite()) && said[6].1 == -3.0,
        &said,
    );
}

#[test]
fn what_the_python_app_couldn_t_measure() {
    let mut c = checks();
    // (the Python app stopped with an error on both: a filter's gain too large to square in APO's gainAt, and two
    // GraphicEQ points around one of the 241 frequencies whose logarithms are equal)
    let at = grid()[136];
    let before = f64::from_bits(at.to_bits() - 1);
    let squared = level("Preamp: -2 dB\nFilter 1: ON LSC Fc 23999 Hz Gain 5900 dB Q 0.7", FS);
    let close = level(&format!("GraphicEQ: {before:?} 0; {at:?} 1; 20000 2"), FS);
    let one = level(&format!("GraphicEQ: {at:?} 0; {at:?} 1; 20000 2"), FS);
    c.check(
        "level: an EQ the Python app couldn't measure is measured without the part it can't: a filter whose gain is too \
         large to square is left out (incomplete), two GraphicEQ points too close to tell apart are taken as at one \
         frequency",
        squared.db == -2.0 && !squared.complete && close == one && close.complete,
        &(squared, close, one),
    );
}

#[test]
fn a_profile_s_file_is_measured_again_only_when_it_changed() {
    let mut c = checks();
    let folder = session().folder("level cache");
    let path = folder.join("Mine.txt");
    let cache = LevelCache::new();
    base::files::write_atomic(&path, b"Preamp: -3 dB\r\n").unwrap();
    let when = SystemTime::UNIX_EPOCH + Duration::from_secs(1_797_681_600);
    base::files::set_times(&path, when, when).unwrap();
    let first = cache.level_of(&path).map(|l| l.db);
    // (the same size and time: the file is taken for the one measured)
    base::files::write_atomic(&path, b"Preamp: -6 dB\r\n").unwrap();
    base::files::set_times(&path, when, when).unwrap();
    let same = cache.level_of(&path).map(|l| l.db);
    base::files::set_times(&path, when + Duration::from_secs(2), when + Duration::from_secs(2)).unwrap();
    let newer = cache.level_of(&path).map(|l| l.db);
    // (the same time as the one measured, another size)
    base::files::write_atomic(&path, b"Preamp: -12 dB\r\n").unwrap();
    base::files::set_times(&path, when + Duration::from_secs(2), when + Duration::from_secs(2)).unwrap();
    let longer = cache.level_of(&path).map(|l| l.db);
    let gone = cache.level_of(&folder.join("Gone.txt"));
    let samson = cache.level_of(&session().apo_config.join("Samson.txt"));
    c.check(
        "level: a profile's file is measured again only when its time or size changed, and not at all when it can't be \
         read (a UTF-16 file is read as text)",
        first == Some(-3.0)
            && same == Some(-3.0)
            && newer == Some(-6.0)
            && longer == Some(-12.0)
            && gone.is_none()
            && samson.is_some_and(|l| l.db > -3.3 && l.complete),
        &(first, same, newer, longer, gone, samson),
    );
}
