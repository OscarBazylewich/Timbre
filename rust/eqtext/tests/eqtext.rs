//! Reading EQ text made elsewhere (tests\eq\test_eqtext.py and test_local_files_hostile.py's EQ text, ported): every
//! Filter line Make an EQ reads draws the curve Equalizer APO plays for it, checked against APO's own maths (its
//! BiQuadFilterFactory, BiQuadFilter and BiQuad, transcribed below from its source: how it reads each form, then its
//! coefficients and its gainAt): shelves at a corner frequency moved to their centre, slopes and widths in octaves as
//! the Q that draws the same curve, decimal commas, "8.000" read as 8000 Hz. Then whole texts: a Room EQ Wizard
//! export (its header passed over, REW's own type names, the types an EQ here can't have named), a Peace preset (its
//! shelves by their type codes, its other speakers named), and Equalizer APO's own lines (switched-off filters kept
//! off, per-channel parts, a graphic EQ, Include and limits named); extreme numbers and any bytes never an error.

use std::f64::consts::{LN_2, PI};
use std::fmt::Write as _;
use std::time::Instant;

use eqtext::apoline::{self, Kind, Parsed};
use eqtext::text::{EDIT_GAIN, outside_limits};
use eqtext::{EqText, FS, FilterLine, filter_line, read};
use testkit::{checks, seconds};

/// 240 frequencies from 20 Hz to 20 kHz, evenly spaced on a log scale (the test's NumPy geomspace).
fn grid() -> Vec<f64> {
    (0..240).map(|i| 20.0 * 1000f64.powf(i as f64 / 239.0)).collect()
}

/// How Equalizer APO reads a line: its type, frequency, gain, Q or S or width, whether that's a slope or width
/// (isBandwidthOrS), and whether the frequency is a shelf's corner.
type ApoRead = (&'static str, f64, f64, f64, bool, bool);

const CASES: [(&str, ApoRead); 17] = [
    ("ON PK Fc 1000 Hz Gain 4 dB Q 1.4", ("PK", 1000.0, 4.0, 1.4, false, false)),
    ("ON PEQ Fc 250 Hz Gain -3 dB Q 0.8", ("PK", 250.0, -3.0, 0.8, false, false)),
    (
        "ON  Modal    Fc   63.00 Hz  Gain  -6.00 dB  Q  3.500  T60 target   300 ms",
        ("PK", 63.0, -6.0, 3.5, false, false),
    ),
    ("ON PK Fc 3000 Hz Gain -2 dB BW Oct 1", ("PK", 3000.0, -2.0, 1.0, true, false)),
    ("ON PK Fc 12000 Hz Gain 5 dB BW Oct 0.5", ("PK", 12000.0, 5.0, 0.5, true, false)),
    ("ON LS Fc 100 Hz Gain 5 dB", ("LS", 100.0, 5.0, 0.9, true, false)),
    ("ON HS Fc 8000 Hz Gain -3 dB", ("HS", 8000.0, -3.0, 0.9, true, false)),
    ("ON LS Fc 120 Hz Gain 6 dB Q 0.707", ("LS", 120.0, 6.0, 0.707, false, true)),
    ("ON  HS Q     Fc   6000 Hz  Gain   4.00 dB Q  0.900", ("HS", 6000.0, 4.0, 0.9, false, true)),
    ("ON LSC Fc 105 Hz Gain 6.4 dB Q 0.7", ("LS", 105.0, 6.4, 0.7, false, false)),
    ("ON HSC 12 dB Fc 10000 Hz Gain -2.1 dB", ("HS", 10000.0, -2.1, 1.0, true, false)),
    ("ON LSC 12 dB Fc 100 Hz Gain 4 dB Q 0.7", ("LS", 100.0, 4.0, 1.0, true, false)),
    ("ON  LS 6dB   Fc   200.0 Hz  Gain   4.00 dB", ("LS", 200.0, 4.0, 0.5, true, true)),
    ("ON  HS 12dB  Fc   4000 Hz  Gain  -5.00 dB", ("HS", 4000.0, -5.0, 1.0, true, true)),
    ("ON LS12dB Fc 80 Hz Gain 3 dB", ("LS", 80.0, 3.0, 1.0, true, true)),
    ("ON PK Fc 50,0 Hz Gain -10,0 dB Q 2,5", ("PK", 50.0, -10.0, 2.5, false, false)),
    ("ON PK Fc 8.000 Hz Gain 2 dB Q 2", ("PK", 8000.0, 2.0, 2.0, false, false)),
];

/// Equalizer APO's response for a filter as it read it (BiQuadFilter::initialize: a corner moved to the centre;
/// BiQuad::BiQuad: the RBJ coefficients from Q, S or a width; BiQuad::gainAt), in dB at each f.
fn apo_db((kind, freq, gain, value, by_width, corner): ApoRead, f: &[f64], fs: f64) -> Vec<f64> {
    let a = 10f64.powf(gain / 40.0);
    let mut at = freq;
    if corner {
        let s = if by_width { value } else { 1.0 / ((1.0 / (value * value) - 2.0) / (a + 1.0 / a) + 1.0) };
        let c = 10f64.powf(gain.abs() / 80.0 / s);
        at = if kind == "LS" { freq * c } else { freq / c };
    }
    let w = 2.0 * PI * at / fs;
    let (sn, cs) = (w.sin(), w.cos());
    let alpha = if !by_width {
        sn / (2.0 * value)
    } else if kind == "LS" || kind == "HS" {
        sn / 2.0 * ((a + 1.0 / a) * (1.0 / value - 1.0) + 2.0).sqrt()
    } else {
        sn * (LN_2 / 2.0 * value * w / sn).sinh()
    };
    let beta = 2.0 * a.sqrt() * alpha;
    let [b0, b1, b2, a0, a1, a2] = match kind {
        "PK" => [1.0 + alpha * a, -2.0 * cs, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * cs, 1.0 - alpha / a],
        "LS" => [
            a * ((a + 1.0) - (a - 1.0) * cs + beta),
            2.0 * a * ((a - 1.0) - (a + 1.0) * cs),
            a * ((a + 1.0) - (a - 1.0) * cs - beta),
            (a + 1.0) + (a - 1.0) * cs + beta,
            -2.0 * ((a - 1.0) + (a + 1.0) * cs),
            (a + 1.0) + (a - 1.0) * cs - beta,
        ],
        _ => [
            a * ((a + 1.0) + (a - 1.0) * cs + beta),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cs),
            a * ((a + 1.0) + (a - 1.0) * cs - beta),
            (a + 1.0) - (a - 1.0) * cs + beta,
            2.0 * ((a - 1.0) - (a + 1.0) * cs),
            (a + 1.0) - (a - 1.0) * cs - beta,
        ],
    };
    let (b0, b1, b2, a1, a2, a0) = (b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0, 1.0);
    f.iter()
        .map(|f| {
            let phi = (2.0 * PI * f / fs / 2.0).sin().powi(2);
            10.0 * ((b0 + b1 + b2).powi(2) - 4.0 * (b0 * b1 + 4.0 * b0 * b2 + b1 * b2) * phi
                + 16.0 * b0 * b2 * phi * phi)
                .log10()
                - 10.0
                    * ((a0 + a1 + a2).powi(2) - 4.0 * (a0 * a1 + 4.0 * a0 * a2 + a1 * a2) * phi
                        + 16.0 * a0 * a2 * phi * phi)
                        .log10()
        })
        .collect()
}

#[test]
fn every_form_draws_what_apo_plays() {
    let mut c = checks();
    let f = grid();
    let (mut worst, mut bad) = (0.0f64, Vec::new());
    for (line, apo) in CASES {
        let flt = match filter_line(line, FS) {
            Ok(FilterLine::Filter(flt)) => flt,
            other => {
                bad.push(format!("{line}: {other:?}"));
                continue;
            }
        };
        let ours = curves::filters::filters_db(&f, &[flt.curve()], FS);
        let off = ours.iter().zip(apo_db(apo, &f, FS)).map(|(o, a)| (o - a).abs()).fold(0.0, f64::max);
        worst = worst.max(off);
        if off > 0.005 {
            bad.push(format!("{line}: {off:.3} dB ({flt:?})"));
        }
    }
    c.check(
        &format!(
            "eqtext: every form of a Filter line (peaks, widths in octaves, shelves with and without Q or slope, at a \
             corner or the centre, REW's spellings, decimal commas, 8.000 Hz) draws the curve Equalizer APO plays for \
             it, within 0.005 dB from 20 Hz to 20 kHz ({} lines)",
            CASES.len()
        ),
        bad.is_empty(),
        &(bad, worst),
    );
}

#[test]
fn lines_an_eq_here_cant_have() {
    let mut c = checks();
    let lines = [
        "ON LP Fc 18000 Hz",
        "ON  HP1      Fc   25.00 Hz",
        "ON  Notch    Fc   60.00 Hz",
        "ON  All pass  Fc   1000 Hz  Q  0.707",
        "ON  None",
        "OFF HP Fc 30 Hz",
        "ON PK Fc 100 Hz Gain 3 dB",
        "ON IIR Order 2 Coefficients 1 0 0 1 0 0",
    ];
    let got: Vec<FilterLine> = lines.iter().map(|l| filter_line(l, FS).expect("no overflow")).collect();
    let other = |w: &str| FilterLine::Other(w.to_owned());
    c.check(
        "eqtext: other filter types are named in plain words (REW's first-order ones as such), REW's empty slots and \
         switched-off filters of other types are nothing, a peak without Q can't be read",
        got == [
            other("low-pass"),
            other("first-order high-pass"),
            other("notch"),
            other("all-pass"),
            FilterLine::Nothing,
            FilterLine::Nothing,
            FilterLine::Bad("missing Q or width"),
            other("IIR"),
        ],
        &got,
    );
}

const REW: &str = "Filter Settings file

Room EQ V5.31.3
Dated: Oct 26, 2026 10:02:11 AM

Notes:

Equaliser: Generic
Average 1
Filter  1: ON  PK       Fc   48.00 Hz  Gain  -7.50 dB  Q  4.200
Filter  2: ON  Modal    Fc   92.00 Hz  Gain  -3.00 dB  Q  6.100  T60 target   250 ms
Filter  3: ON  LS 12dB  Fc   150.0 Hz  Gain   3.00 dB
Filter  4: ON  HS Q     Fc   5000 Hz  Gain  -2.00 dB Q  0.800
Filter  5: ON  LP       Fc   18000 Hz
Filter  6: ON  HP1      Fc   25.00 Hz
Filter  7: ON  Notch    Fc   60.00 Hz
Filter  8: ON  All pass  Fc   1000 Hz  Q  0.707
Filter  9: ON  L-T      Fc   40.00 Hz  Q   0.90 Fp 25 Qp 0.60
Filter 10: ON  None
Filter 11: OFF PK       Fc  1000 Hz  Gain   2.00 dB  Q  1.000
Filter 12: OFF HP       Fc   30.00 Hz
";

#[test]
fn room_eq_wizard_export() {
    let mut c = checks();
    let r = read(REW, FS);
    let got: Vec<(&str, bool)> = r.filters.iter().map(|f| (f.kind.as_str(), f.enabled)).collect();
    let shelf = &r.filters[2];
    c.check(
        "eqtext: a Room EQ Wizard export: its header passed over, its peaks, Modal and shelves read (the LS 12dB moved \
         from its corner to its centre), the switched-off peak kept off, its empty slots and a switched-off high-pass \
         nothing, and what an EQ here can't have named in plain words",
        r.format == "Room EQ Wizard"
            && got == [("PK", true), ("PK", true), ("LSQ", true), ("HSQ", true), ("PK", false)]
            && shelf.freq > 150.0
            && (shelf.q - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-3
            && r.left_out
                == [
                    "a low-pass filter",
                    "a first-order high-pass filter",
                    "a notch filter",
                    "an all-pass filter",
                    "a Linkwitz transform filter",
                ]
            && r.preamp.is_none(),
        &r,
    );
}

const PEACE: &str = "[Frequencies]
Frequency1=80
Frequency2=3000
Frequency3=9000
Frequency4=500
[Gains]
Gain1=5
Gain2=-2.5
Gain3=-3
Gain4=1
[Qualities]
Quality1=0.7
Quality2=2
Quality3=0.7
Quality4=1.2
[Filters]
Filter1=14
Filter3=15
Filter4=7
[Frequencies1]
Frequency4=1000
[General]
PreAmp=-6.2
[Gains2]
Gain1=3
";

#[test]
fn peace_preset() {
    let mut c = checks();
    let r = read(PEACE, FS);
    let got: Vec<(&str, f64, f64, f64)> = r.filters.iter().map(|f| (f.kind.as_str(), f.freq, f.gain, f.q)).collect();
    c.check(
        "eqtext: a Peace preset: its filters by number, its low and high shelves by their type codes (14, 15: what \
         Peace writes as LSC and HSC), its pre-amp; a type it doesn't know and its other speakers' filters named",
        r.format == "Peace"
            && got == [("LSQ", 80.0, 5.0, 0.7), ("PK", 3000.0, -2.5, 2.0), ("HSQ", 9000.0, -3.0, 0.7)]
            && r.preamp == Some(-6.2)
            && r.left_out == ["Peace filter type 7", "per-speaker filters (Peace)"],
        &r,
    );
}

const APO: &str = "Preamp: -4 dB
Filter 1: ON PK Fc 200 Hz Gain 2 dB Q 1
Channel: L
Filter 2: ON PK Fc 300 Hz Gain 3 dB Q 1
Channel: all
GraphicEQ: 20 0; 1000 2; 20000 0
Include: other.txt
Filter 3: ON PK Fc 45000 Hz Gain 2 dB Q 1
Filter 4: OFF PK Fc 1000 Hz Gain -1 dB Q 2
Preamp: -0,5 dB
1000 -2 3
";

#[test]
fn filter_outside_a_range_with_a_negative_minimum() {
    // ("outside -36–35 dB" had the minus sign adjacent to the dash)
    let mut c = checks();
    let gain = outside_limits(1000.0, EDIT_GAIN.min - 4.0, 1.0).unwrap_or_default();
    let freq = outside_limits(45000.0, 0.0, 1.0).unwrap_or_default();
    c.check(
        "eqtext: a gain outside the limits reads “outside -36 to 35 dB” (no minus sign adjacent to a dash); a \
         frequency range keeps the dash",
        EDIT_GAIN.min < 0.0
            && gain == "with gain (-40) outside -36 to 35 dB"
            && !gain.contains('–')
            && freq == "with frequency (45000) outside 20–20000 Hz",
        &(gain, freq),
    );
}

#[test]
fn apo_lines() {
    let mut c = checks();
    let r = read(APO, FS);
    let got: Vec<(&str, f64, f64, f64, bool)> =
        r.filters.iter().map(|f| (f.kind.as_str(), f.freq, f.gain, f.q, f.enabled)).collect();
    c.check(
        "eqtext: Equalizer APO's lines: filters for every channel read (a switched-off one kept off), one-filter lines \
         too, the pre-amps added up; the left channel's filter, a graphic EQ, Include and a filter outside the limits \
         named",
        r.format == "Equalizer APO"
            && got
                == [("PK", 200.0, 2.0, 1.0, true), ("PK", 1000.0, -1.0, 2.0, false), ("PK", 1000.0, -2.0, 3.0, true)]
            && r.preamp == Some(-4.5)
            && r.left_out
                == [
                    "per-channel or per-device filters (Channel:, Device:)",
                    "a graphic EQ (GraphicEQ)",
                    "an included file (Include)",
                    "a filter with frequency (45000) outside 20–20000 Hz",
                ],
        &r,
    );
}

#[test]
fn nothing_readable() {
    let mut c = checks();
    let r = read("just some words\nand more: here", FS);
    c.check(
        "eqtext: text with no EQ in it reads as no filters and nothing left out (the page says what it takes)",
        r.filters.is_empty() && r.left_out.is_empty(),
        &r,
    );
}

#[test]
fn apo_width_and_slopes_read() {
    // Equalizer APO reads the width at 48 kHz: Q 1.377 at 3 kHz, where the analog formula gives 1.414. The slope wins
    // over the Q written after it (S 1 = Q 0.707).
    let mut c = checks();
    let r = read(
        "Filter 1: ON PK Fc 3000 Hz Gain -2 dB BW Oct 1\nFilter 2: ON LSC 12 dB Fc 100 Hz Gain 4 dB Q 0.7\nFilter 3: \
         OFF LP Fc 18000 Hz",
        FS,
    );
    let got: Vec<(&str, f64, f64)> =
        r.filters.iter().map(|f| (f.kind.as_str(), f.freq, eqtext::py::round(f.q, 3))).collect();
    c.check(
        "formats: APO's \"BW Oct\" and shelf slopes are read (an OFF line of another type is skipped)",
        got == [("PK", 3000.0, 1.377), ("LSQ", 100.0, 0.707)],
        &got,
    );
}

#[test]
fn eq_text_with_extreme_numbers() {
    // (an overflow or a division by 0 made the whole file refused, though read() never raises)
    let mut c = checks();
    let lines = [
        "Filter: ON LS Fc 100 Hz Gain 1e308 dB Q 0.7",
        "Filter: ON LS Fc 100 Hz Gain 1e-300 dB Q 0.7",
        "Filter: ON PK Fc 100 Hz Gain 3 dB BW Oct 1e300",
        "Filter: ON LS Fc 100 Hz Gain 3 dB Q 1e-200",
        "Preamp: 1e400 dB",
        "100 1e400 1",
        "Filter: ON PK Fc 1000 Hz Gain -2 dB Q 1",
    ];
    let got = read(&lines.join("\n"), FS);
    c.check(
        "eq text: lines with extreme numbers are left out with a reason, the good filter is kept",
        got.filters.len() == 2
            && got.left_out.iter().any(|w| w.contains("too large or too small) ×3"))
            && got.preamp.is_none_or(f64::is_finite),
        &got,
    );
    c.check(
        "eq text: broken text gives no filters and no error",
        read("\u{0}\u{ff} garbage", FS).filters.is_empty(),
        &"",
    );
}

#[test]
fn a_peace_filter_number_python_couldn_t_read() {
    // (Python's str.isdigit took a superscript digit, and int() then refused it, as it refuses more than 4300 digits:
    // the whole preset failed to read)
    let mut c = checks();
    let preset =
        |key: &str| format!("[Frequencies]\n{key}=100\nFrequency1=200\n[Gains]\nGain1=1\n[Qualities]\nQuality1=1\n");
    let got: Vec<EqText> =
        ["Frequency\u{b2}", &format!("Frequency{}", "1".repeat(4301))].iter().map(|k| read(&preset(k), FS)).collect();
    c.check(
        "eqtext: a Peace preset's filter number that Python's int() refused (a superscript digit, more than 4300 \
         digits) is passed over, and the preset's other filters read",
        got.iter().all(|r| r.filters.len() == 1 && r.filters[0].freq == 200.0 && r.left_out.is_empty()),
        &got,
    );
}

#[test]
fn any_bytes_read_with_no_error() {
    let mut c = checks();
    // (bytes from a fixed random sequence: the same 3,000 texts each run, many near an EQ file's own characters)
    let mut seed: u64 = 0x2545_F491_4F6C_DD1D;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let pieces: [&[u8]; 8] =
        [b"Filter 1: ON PK Fc ", b" Hz Gain ", b" dB Q ", b"Preamp: ", b"GraphicEQ: ", b"\r\n", b"; ", b"LS "];
    let mut read_all = 0;
    for _ in 0..3000 {
        let mut raw = Vec::new();
        for _ in 0..next() % 40 {
            match next() % 3 {
                0 => raw.extend_from_slice(pieces[(next() % 8) as usize]),
                _ => raw.push((next() % 256) as u8),
            }
        }
        let text = base::files::decode(&raw);
        let _ = (read(&text, FS), eqtext::level(&text, FS), eqtext::summary(&text));
        read_all += 1;
    }
    c.check(
        "eqtext: any bytes read as text give no error (an EQ text, its loudness and a profile's summary)",
        read_all == 3000,
        &read_all,
    );
}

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

#[test]
fn apo_s_biquads_are_the_app_s_own_filter_formulas() {
    let mut c = checks();
    let f = grid();
    let mut worst = (0.0f64, 0.0f64);
    let mut bad = Vec::new();
    for kind in ["PK", "LSC", "HSC"] {
        for freq in [20.0, 105.0, 1000.0, 9000.0, 20000.0] {
            for gain in [-36.0, -6.5, 0.5, 9.0, 35.0] {
                for q in [0.03, 0.7, 2.0, 27.0] {
                    let line = format!("ON {kind} Fc {freq} Hz Gain {gain} dB Q {q}");
                    let Parsed::Biquad(b) = apoline::parse(&line) else {
                        bad.push(format!("{line}: not read"));
                        continue;
                    };
                    let apo = apoline::coefficients(&b, FS).ok().flatten();
                    let app_kind = match b.kind {
                        Kind::Ls => "LSQ",
                        Kind::Hs => "HSQ",
                        _ => "PK",
                    };
                    let app = curves::filters::coefficients(&curves::Filter::new(app_kind, freq, gain, q), FS);
                    let (Some(apo), Some([a1, a2, b0, b1, b2])) = (apo, app) else {
                        bad.push(format!("{line}: {apo:?} {app:?}"));
                        continue;
                    };
                    let coeff_off = [(apo.b0, b0), (apo.b1, b1), (apo.b2, b2), (apo.a1, a1), (apo.a2, a2)]
                        .iter()
                        .map(|(x, y)| (x - y).abs() / y.abs().max(1.0))
                        .fold(0.0, f64::max);
                    let drawn = curves::filters::response_db(&f, &[[a1, a2, b0, b1, b2]], FS);
                    let db_off = f
                        .iter()
                        .zip(&drawn)
                        .map(|(at, d)| (apoline::gain_db(&apo, *at, FS).unwrap_or(f64::NAN) - d).abs())
                        .fold(0.0, f64::max);
                    worst = (worst.0.max(coeff_off), worst.1.max(db_off));
                    // (the coefficients agree to the last bit or so; the two gain formulas are the same algebra in
                    // another order, and round apart by up to 7e-6 dB in a narrow cut at 20 Hz, where both subtract
                    // numbers that are nearly equal)
                    if !(coeff_off <= 1e-12 && db_off <= 1e-5) {
                        bad.push(format!("{line}: coefficients {coeff_off:e}, dB {db_off:e}"));
                    }
                }
            }
        }
    }
    c.check(
        "apoline: a peak's and a shelf's biquad (at its centre, with a Q) is the app's own filter formulas' (rust\\curves), \
         and so is its gain at every frequency",
        bad.is_empty(),
        &(bad, worst),
    );
}
