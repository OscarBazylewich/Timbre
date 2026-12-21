//! The EQ files (tests\eq\test_exports.py, ported, and the saved-EQ parts of test_files_survive.py and
//! test_local_files_hostile.py): the text of each EQ app's file (Equalizer APO, SoundSource, Poweramp, USB Audio Player
//! PRO, Voicemeeter, Rockbox, the convolution WAV), what each app can't hold refused and said, the notes on how much an
//! app's limits change the EQ, filters that can't be used named, file names, and every file written in one step (a
//! power cut leaves nothing of it). Each check keeps its Python name.

use std::f64::consts::PI;
use std::path::PathBuf;
use std::sync::OnceLock;

use base::pyjson::{self, Dict, Value};
use exports::response::eq_gain;
use exports::*;
use testkit::{checks, saved_under_cut, session};

fn shelf_and_peak() -> Vec<Filter> {
    vec![Filter::new(Kind::Lsq, 105.0, 3.5, 0.7), Filter::new(Kind::Pk, 1000.0, -2.3, 1.41)]
}

fn pk(freq: f64, gain: f64, q: f64) -> Filter {
    Filter::new(Kind::Pk, freq, gain, q)
}

/// The tests' settings: settings.with_auto({}) (eq_cfg).
fn eq_cfg() -> Value {
    eqset::settings::with_auto(&Value::Dict(Dict::new()))
}

fn json(text: &str) -> Value {
    pyjson::loads(text).unwrap()
}

/// The words a call refuses with (the Python tests' raises(): only the app's own words count).
fn refused<T: std::fmt::Debug>(r: Result<T, ExportError>) -> Option<String> {
    match r {
        Err(ExportError::Words(w)) => Some(w),
        other => panic!("not refused with words: {other:?}"),
    }
}

fn lines(text: &str, n: usize) -> Vec<String> {
    text.lines().take(n).map(str::to_owned).collect()
}

#[test]
fn apo_text_lines() {
    let mut c = checks();
    // (the Preamp line too, line 0: a check of only the first filter's line would pass a pre-amp with the wrong sign,
    // an EQ louder than it should be and clipping)
    let got = lines(&apo_text(&eq_cfg(), &shelf_and_peak(), -3.5, &mut Vec::new()), 2);
    c.check(
        "formats: Equalizer APO text",
        got == ["Preamp: -3.5 dB", "Filter 1: ON LSC Fc 105 Hz Gain 3.5 dB Q 0.700"],
        &got,
    );
}

#[test]
fn uapp_refuses_shelves() {
    let mut c = checks();
    let mut notes = Vec::new();
    let got = uapp_xml(&shelf_and_peak(), 0.0, "x", &mut notes);
    c.check("formats: USB Audio Player PRO refuses shelves (and says why)", got.is_none() && !notes.is_empty(), &notes);
}

#[test]
fn preamp_rounded_down() {
    let mut c = checks();
    let got = preamp_value(-3.55).unwrap();
    c.check("formats: pre-amp rounded down", got == -3.6, &got);
}

#[test]
fn soundsource_text_lines() {
    let mut c = checks();
    // (the Preamp line too, as for Equalizer APO's)
    let got = lines(&soundsource_text(&eq_cfg(), &shelf_and_peak(), -3.5, &mut Vec::new()).unwrap(), 2);
    c.check(
        "formats: SoundSource text",
        got == ["Preamp: -3.50 dB", "Filter 1: ON LS Fc 105 Hz Gain 3.5 dB Q 0.700"],
        &got,
    );
}

#[test]
fn soundsource_refuses_more_than_32() {
    let mut c = checks();
    let mut notes = Vec::new();
    let many = shelf_and_peak().repeat(17);
    let got = soundsource_text(&eq_cfg(), &many, 0.0, &mut notes);
    c.check(
        "formats: SoundSource refuses more than 32 filters (and says why)",
        got.is_none() && !notes.is_empty(),
        &notes,
    );
}

#[test]
fn frequency_decimals_kept() {
    let mut c = checks();
    let text = apo_text(&eq_cfg(), &[pk(100.25, 1.0, 1.0)], -1.0, &mut Vec::new());
    c.check("formats: a frequency typed with decimals keeps them in the file", text.contains("Fc 100.25 Hz"), &text);
}

#[test]
fn every_file_holds_the_methods_values() {
    let mut c = checks();
    let mut grid: Vec<Filter> = (0..16)
        .map(|i| {
            let i = f64::from(i);
            let gain = eqset::py::round_places(-6.0 + 0.7 * i, 1);
            pk(20.0 + 37.0 * i, gain, eqset::py::round_places(0.5 + 0.37 * i, 2))
        })
        .collect();
    grid.insert(0, Filter::new(Kind::Lsq, 105.0, 4.5, 0.71));
    let same: Vec<(&str, bool)> = [apps::APO, apps::SOUNDSOURCE, apps::POWERAMP, apps::UAPP, apps::VOICEMEETER]
        .iter()
        .map(|a| (a.key, for_app(a, &grid, 3).0 == grid))
        .collect();
    c.check(
        "formats: every file holds the EQ methods' values (whole Hz, 0.1 dB, Q 0.01) exactly, but Rockbox's Q",
        same.iter().all(|(_, s)| *s) && for_app(&apps::ROCKBOX, &grid, 3).0 != grid,
        &same,
    );
}

#[test]
fn rockbox_q_limit_said() {
    let mut c = checks();
    let mut notes = Vec::new();
    rockbox_cfg(&[pk(6000.0, 6.0, 8.44)], -6.0, &mut notes);
    c.check(
        "formats: Rockbox says how much its Q limit (6.4) changes the EQ",
        notes.iter().any(|n| n.contains("Q is limited to 0.1\u{2013}6.4")),
        &notes,
    );
}

#[test]
fn poweramp_gain_limit_said() {
    let mut c = checks();
    let mut notes = Vec::new();
    poweramp_json(&[pk(1000.0, 16.0, 1.0)], -16.0, "x", &mut notes);
    c.check(
        "formats: Poweramp says how much its gain limit changes the EQ, and no clipping note (the cut is safe)",
        notes.len() == 1 && notes[0].contains("-15 to 15 dB"),
        &notes,
    );
}

#[test]
fn gain_limit_range_has_no_minus_at_the_dash() {
    let mut c = checks();
    // ("-20–+20 dB" had the minus sign adjacent to the dash. A range with a negative minimum reads "-20 to 20 dB" (no
    // "+", the owner's choice); a range of positive numbers keeps the dash, as Rockbox's Q above)
    let (mut notes, mut vm) = (Vec::new(), Vec::new());
    uapp_xml(&[pk(1000.0, 25.0, 12.0)], -25.0, "x", &mut notes);
    voicemeeter_xml(&[pk(1000.0, 20.0, 1.0)], -20.0, &mut vm);
    let all: Vec<&String> = notes.iter().chain(&vm).collect();
    c.check(
        "formats: a gain limit reads \u{201c}-20 to 20 dB\u{201d} (no minus sign adjacent to a dash, no \u{201c}+\u{201d}), a Q \
         limit keeps the dash",
        notes.iter().any(|n| n.contains("gain is limited to -20 to 20 dB") && n.contains("Q is limited to 0.1\u{2013}10"))
            && vm.iter().any(|n| n.contains("gain is limited to -36 to 18 dB"))
            && !all.iter().any(|n| ["\u{2013}+", "to +", "-20\u{2013}", "-36\u{2013}"].iter().any(|w| n.contains(w))),
        &(notes.clone(), vm.clone()),
    );
}

#[test]
fn small_preamp_by_hand_not_blamed() {
    let mut c = checks();
    let mut notes = Vec::new();
    apo_text(&eq_cfg(), &[pk(1000.0, 6.0, 1.0)], -3.0, &mut notes);
    c.check("formats: a pre-amp set too small by hand isn't blamed on the app", notes.is_empty(), &notes);
}

#[test]
fn rockbox_fills_ten_bands() {
    let mut c = checks();
    let rb = lines(&rockbox_cfg(&shelf_and_peak(), -3.5, &mut Vec::new()).unwrap(), 100);
    c.check(
        "formats: Rockbox fills all 10 bands (tenths)",
        rb.len() == 12
            && rb[1] == "eq precut: 35"
            && rb[2] == "eq low shelf filter: 105, 7, 35"
            && rb[3] == "eq peak filter 1: 1000, 14, -23",
        &rb,
    );
}

#[test]
fn voicemeeter_refuses_more_than_6() {
    let mut c = checks();
    let mut notes = Vec::new();
    let got = voicemeeter_xml(&shelf_and_peak().repeat(4), 0.0, &mut notes);
    c.check(
        "formats: Voicemeeter refuses more than 6 filters (and says why)",
        got.is_none() && !notes.is_empty(),
        &notes,
    );
}

#[test]
fn voicemeeter_cells() {
    let mut c = checks();
    // (what's in the notes doesn't change the file)
    let vm = voicemeeter_xml(&shelf_and_peak(), -3.5, &mut Vec::new()).unwrap();
    c.check(
        "formats: Voicemeeter: 8 channels x 6 cells, unused off",
        vm.matches("<Bus ").count() == 48 && vm.matches("EQon=\"1\"").count() == 16,
        &vm.chars().take(200).collect::<String>(),
    );
}

/// The filters F as an impulse response at 48 kHz: one test checks its sound, the next its WAV.
fn impulse() -> &'static Vec<f64> {
    static H: OnceLock<Vec<f64>> = OnceLock::new();
    H.get_or_init(|| impulse_response(&shelf_and_peak(), -3.5, 48000, &mut Vec::new()).unwrap().unwrap())
}

#[test]
fn convolution_sounds_like_the_filters() {
    let mut c = checks();
    let (h, fs) = (impulse(), 48000.0);
    // (the response's spectrum at 200 frequencies from 20 Hz to 20 kHz, worked out at each exactly: the Python test
    // read it off a 2^20-point FFT)
    let fq: Vec<f64> = (0..200).map(|i| 20.0 * 1000f64.powf(f64::from(i) / 199.0)).collect();
    let want = eq_gain(&fq, &shelf_and_peak(), fs);
    let worst = fq
        .iter()
        .zip(&want)
        .map(|(&f, &w)| {
            let step = -2.0 * PI * f / fs;
            let (re, im) = h.iter().enumerate().fold((0.0, 0.0), |(re, im), (n, &x)| {
                let (s, co) = (step * n as f64).sin_cos();
                (re + x * co, im + x * s)
            });
            (10.0 * (re * re + im * im).log10() - w + 3.5).abs()
        })
        // (a NaN kept: f64::max would drop it, and the check pass)
        .fold(0.0, |a: f64, b: f64| if a.is_nan() || b.is_nan() { f64::NAN } else { a.max(b) });
    c.check("formats: convolution impulse response sounds like the filters (within 0.05 dB)", worst < 0.05, &worst);
}

#[test]
fn convolution_wav() {
    let mut c = checks();
    let wav = wav_bytes(impulse(), 48000);
    let u16_at = |i: usize| u16::from_le_bytes([wav[i], wav[i + 1]]);
    c.check(
        "formats: convolution WAV: float, stereo, the rate",
        &wav[..4] == b"RIFF"
            && &wav[8..12] == b"WAVE"
            && [u16_at(20), u16_at(22)] == [3, 2]
            && u32::from_le_bytes(wav[24..28].try_into().unwrap()) == 48000,
        &wav[..44].to_vec(),
    );
}

#[test]
fn convolution_refuses_too_high() {
    let mut c = checks();
    let mut notes = Vec::new();
    let got = impulse_response(&[pk(23000.0, 2.0, 1.0)], -2.0, 44100, &mut notes).unwrap();
    c.check(
        "formats: convolution refuses a filter above the sample rate's limit (and says why)",
        got.is_none() && !notes.is_empty(),
        &notes,
    );
}

#[test]
fn filters_not_numbers_named() {
    let mut c = checks();
    let said = refused(filters_from(Some(&json(r#"[{"freq": 100, "gain": "x", "q": 1}]"#))));
    c.check(
        "formats: filters that aren't numbers are named",
        said.as_deref() == Some("Filter 1: gain must be a number"),
        &said,
    );
}

#[test]
fn filters_outside_limits_named() {
    let mut c = checks();
    let said = refused(filters_from(Some(&json(r#"[{"freq": 100, "gain": 1, "q": 0}]"#))));
    c.check(
        "formats: filters outside the filter table's limits are named (Q 0 would break an EQ app)",
        said.as_deref() == Some("Filter 1: Q (0) must be between 0.03 and 27"),
        &said,
    );
}

#[test]
fn long_names_keep_the_method() {
    let mut c = checks();
    let long_name = format!("{} to {} - best fit 10f", "D".repeat(60), "T".repeat(60));
    let b = file_base(&long_name, NAME_MAX);
    c.check(
        "formats: long file names keep the method",
        b.chars().count() <= NAME_MAX && b.ends_with(" - best fit 10f"),
        &b,
    );
}

#[test]
fn uapp_preamp_too_low_said() {
    let mut c = checks();
    let mut notes = Vec::new();
    uapp_xml(&[pk(100.0, 15.0, 1.0), pk(120.0, 12.0, 1.0)], -24.0, "x", &mut notes);
    c.check(
        "files: USB Audio Player PRO's file says when its pre-amp can't go low enough (it can clip)",
        notes.iter().any(|n| n.contains("Clipping may occur")),
        &notes,
    );
}

#[test]
fn tiny_q_written_as_smallest_step() {
    let mut c = checks();
    // saved files: a Q never rounds down to 0 (Q decimals 1 wrote "Q 0.0")
    let mut c1 = eq_cfg();
    // (no setting takes it since 1.7.16: 3 always, eqset's FIXED)
    eqset::settings::set_path(&mut c1, "export.q_decimals", Value::Int(1));
    let mut notes_q = Vec::new();
    let q_text = apo_text(&c1, &[pk(1000.0, 2.0, 0.04)], -2.0, &mut notes_q);
    c.check(
        "formats: a Q under half a step is written as the smallest step, not 0 (and said)",
        q_text.contains("Q 0.1") && !q_text.contains("Q 0.0") && !notes_q.is_empty(),
        &(q_text, notes_q),
    );
}

#[test]
fn unknown_format_refused() {
    let mut c = checks();
    let said = refused(file_names(&eq_cfg(), "x", Some(&json(r#"["APO"]"#))));
    c.check(
        "formats: an unknown file format is refused by name",
        said.as_deref() == Some("Unknown file format: APO"),
        &said,
    );
}

/// Every file format switched on, an EQ written into a folder of its own (made by `write`): the next two tests use
/// what it leaves (the folder, the settings, what was written).
fn atomic() -> &'static (PathBuf, Value, Written) {
    static ATOMIC: OnceLock<(PathBuf, Value, Written)> = OnceLock::new();
    ATOMIC.get_or_init(|| {
        let out = session().folder("saved_eqs").join("atomic");
        let every: Dict = FORMATS.iter().map(|k| (k.to_string(), Value::Bool(true))).collect();
        let all_on =
            eqset::settings::with_auto(&Value::Dict(Dict::from_iter([("export".to_owned(), Value::Dict(every))])));
        let wrote = write(&all_on, &[pk(1000.0, 2.0, 1.0)], -2.0, "Atomic", None, &out, &mut Vec::new()).unwrap();
        (out, all_on, wrote)
    })
}

#[test]
fn every_file_written_in_one_step() {
    let mut c = checks();
    let (out, all_on, wrote) = atomic();
    // every file written in one step (Equalizer APO reloads a file it uses as soon as it changes): a power cut just
    // before the rename leaves no file of the format and no temporary file, as 1.7.17's write_atomic did
    let mut cuts = Vec::new();
    for f in Format::ALL {
        let folder = session().folder(&format!("one step {}", f.key()));
        let asked = Value::List(vec![Value::from(f.key())]);
        let cut = saved_under_cut(&folder, || {
            write(all_on, &[pk(1000.0, 2.0, 1.0)], -2.0, "Atomic", Some(&asked), &folder, &mut Vec::new())
                .map(|_| ())
                .map_err(|e| std::io::Error::other(e.to_string()))
        });
        let whole = cut.error.is_some() && cut.changed.is_empty() && cut.left.is_empty() && cut.sizes.len() == 1;
        cuts.push((f.key(), whole, cut));
    }
    let names: Vec<String> =
        testkit::snapshot(out).keys().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    let mut written: Vec<String> =
        wrote.files.iter().map(|(_, p)| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
    written.sort();
    c.check(
        "formats: every file (the WAV too) is written in one step",
        cuts.iter().all(|(_, whole, _)| *whole) && names == written && written.len() == 8,
        &(cuts, names),
    );
}

#[test]
fn not_asked_about_a_file_it_wont_write() {
    let mut c = checks();
    // not asked about a file this EQ can't be written in (UAPP holds no shelves)
    let (out, all_on, _) = atomic();
    let shelf = [Filter::new(Kind::Lsq, 100.0, 3.0, 0.7)];
    base::files::append(&out.join("Atomic - UAPP.xml"), b"").unwrap();
    let asked = files_to_replace(all_on, "Atomic", Some(&json(r#"["apo", "uapp"]"#)), out, Some(&shelf)).unwrap();
    c.check(
        "formats: saving doesn't ask about an app's file it won't write",
        asked == ["Atomic - filters.txt"],
        &asked,
    );
}

#[test]
fn many_filters_note_names_each_limit() {
    let mut c = checks();
    // (one short note; its second limit shows only for an EQ with more filters than it)
    let tmp = session().folder("many filters");
    let said: Vec<(usize, Vec<String>)> = [20, 21, 32, 33]
        .into_iter()
        .map(|n| {
            let mut notes = Vec::new();
            let filters = vec![pk(1000.0, 0.1, 1.0); n];
            write(&eq_cfg(), &filters, -0.1, &format!("Many {n}"), Some(&json(r#"["apo"]"#)), &tmp, &mut notes)
                .unwrap();
            (n, notes)
        })
        .collect();
    let want = [
        (20, vec![]),
        (21, vec!["Note: this EQ has 21 filters (some apps limit imports to 20).".to_owned()]),
        (32, vec!["Note: this EQ has 32 filters (some apps limit imports to 20).".to_owned()]),
        (33, vec!["Note: this EQ has 33 filters (some apps limit imports to 20 or 32).".to_owned()]),
    ];
    c.check(
        "formats: the Equalizer APO file's note for an EQ with many filters gives the limit of 20 filters from 21 \
         filters, and the limit of 32 too from 33 filters; 20 filters give no note",
        said == want,
        &said,
    );
}

#[test]
fn card_filter_outside_limits_plain_number() {
    let mut c = checks();
    // (a shelf with a slope of 1 dB and a gain of 90 dB is read as a shelf at 3.16e15 Hz: no exponent form)
    let said = refused(filters_from(Some(&json(
        r#"[{"freq": 100, "gain": 1, "q": 1}, {"freq": 3.16228e15, "gain": 1, "q": 1}]"#,
    ))));
    c.check(
        "formats: a filter of a card outside the limits is still named by its number, the value a plain number",
        said.as_deref() == Some("Filter 2: frequency (3162280000000000) must be between 20 and 20000 Hz"),
        &said,
    );
}

#[test]
fn value_outside_limits_is_short_and_as_typed() {
    let mut c = checks();
    // (with no exponent form at all, a Q of 1e-320 is a message of more than 320 zeros, 1e300 Hz one of 301 digits; a
    // typed value shows with the digits typed)
    let said: Vec<Option<String>> = [
        "100, 3, 1e-320",
        "1e30, 3, 1",
        "1e300, 3, 1",
        "100, 3, 123456789",
        "100, 3, 0.000000002",
        "100, 123.4567891, 1",
    ]
    .iter()
    .map(|v| {
        let [freq, gain, q] = v.split(", ").collect::<Vec<_>>()[..] else { unreachable!() };
        refused(filters_from(Some(&json(&format!(r#"[{{"freq": {freq}, "gain": {gain}, "q": {q}}}]"#)))))
    })
    .collect();
    let want = [
        "Filter 1: Q (1e-320) must be between 0.03 and 27",
        "Filter 1: frequency (1e+30) must be between 20 and 20000 Hz",
        "Filter 1: frequency (1e+300) must be between 20 and 20000 Hz",
        "Filter 1: Q (123456789) must be between 0.03 and 27",
        "Filter 1: Q (0.000000002) must be between 0.03 and 27",
        "Filter 1: gain (123.4567891) must be between -36 and 35 dB",
    ];
    c.check(
        "formats: a value too small or too large to write out keeps its exponent form (a short message), and a value \
         outside the limits shows with the digits typed",
        said.iter().map(|s| s.as_deref()).eq(want.iter().map(|w| Some(*w))),
        &said,
    );
    let card: Vec<Option<String>> = ["3162277660168379", "5e-324", "105000"]
        .iter()
        .map(|f| refused(filters_from(Some(&json(&format!(r#"[{{"freq": {f}, "gain": 1, "q": 1}}]"#))))))
        .collect();
    let want = [
        "Filter 1: frequency (3162277660168379) must be between 20 and 20000 Hz",
        "Filter 1: frequency (5e-324) must be between 20 and 20000 Hz",
        "Filter 1: frequency (105000) must be between 20 and 20000 Hz",
    ];
    c.check(
        "formats: a whole number of a card shows digit for digit, the smallest number there is in exponent form",
        card.iter().map(|s| s.as_deref()).eq(want.iter().map(|w| Some(*w))),
        &card,
    );
}

// ---------------------------------------------------------------- test_files_survive.py, test_local_files_hostile.py

#[test]
fn a_saved_eq_as_a_wav_file() {
    let mut c = checks();
    let out = session().folder("wav file").join("Saved EQs");
    let cfg = eqset::settings::with_auto(&json(r#"{"mode": "best_fit"}"#));
    // (exports.FORMATS: the impulse response, a .wav file)
    let asked = json(r#"["convolution"]"#);
    let written = write(&cfg, &[pk(1000.0, -2.0, 1.0)], -2.0, "My EQ", Some(&asked), &out, &mut Vec::new());
    let wav = written
        .as_ref()
        .is_ok_and(|w| w.files.iter().any(|(_, p)| p.to_string_lossy().to_lowercase().ends_with(".wav")));
    c.check("saved EQ: the impulse response is written", wav, &written);
    let cut = saved_under_cut(&out, || {
        write(&cfg, &[pk(1000.0, -6.0, 1.0)], -6.0, "My EQ", Some(&asked), &out, &mut Vec::new())
            .map(|_| ())
            .map_err(|e| std::io::Error::other(e.to_string()))
    });
    c.check(
        "saved EQ: a power cut while the impulse response is saved leaves it as it was",
        cut.changed.is_empty() && cut.left.is_empty(),
        &cut,
    );
}

#[test]
fn output_names_from_outside_stay_plain_names() {
    let mut c = checks();
    // (a saved EQ's name comes from a measurement's or a database's name: it becomes a file in Saved EQs)
    const RESERVED: [&str; 30] = [
        "CON",
        "PRN",
        "AUX",
        "NUL",
        "CONIN$",
        "CONOUT$",
        "COM1",
        "COM2",
        "COM3",
        "COM4",
        "COM5",
        "COM6",
        "COM7",
        "COM8",
        "COM9",
        "LPT1",
        "LPT2",
        "LPT3",
        "LPT4",
        "LPT5",
        "LPT6",
        "LPT7",
        "LPT8",
        "LPT9",
        "COM\u{b9}",
        "COM\u{b2}",
        "COM\u{b3}",
        "LPT\u{b9}",
        "LPT\u{b2}",
        "LPT\u{b3}",
    ];
    let long = "a".repeat(400);
    let bad = [
        "..\\..\\evil",
        "C:\\Windows\\x",
        "a:b:$DATA",
        "CON",
        "NUL.txt",
        "x/../../y",
        "\\\\host\\share\\z",
        "name\u{0}with\u{1f}control",
        ".....",
        " ",
        long.as_str(),
    ];
    let names: Vec<String> = bad.iter().map(|n| file_base(n, NAME_MAX)).collect();
    c.check(
        "exports: every name from outside is a plain file name: no folder, drive, stream or Windows' own name",
        names.iter().all(|n| {
            let first = base::words::upper(base::words::strip(n.split('.').next().unwrap_or("")));
            !n.is_empty()
                && !n.contains(['\\', '/', ':'])
                && !RESERVED.contains(&first.as_str())
                && n.chars().count() <= NAME_MAX
                && !n.chars().any(|ch| (ch as u32) < 32)
        }),
        &names,
    );
}

// ---------------------------------------------------------------- the new app's own

#[test]
fn a_folder_that_cant_be_made_is_named() {
    let mut c = checks();
    // (Saved EQs is a file here: Windows refuses the folder, and the words are Python's, naming it)
    let top = session().folder("no folder");
    let out = top.join("Saved EQs");
    base::files::write_atomic(&out, b"").unwrap();
    let got = write(&eq_cfg(), &shelf_and_peak(), -3.5, "x", None, &out, &mut Vec::new());
    let words = got.as_ref().err().map(ToString::to_string).unwrap_or_default();
    let shown = eqset::py::repr(&Value::from(out.to_string_lossy().as_ref()));
    c.check(
        "files: a Saved EQs folder that can't be made is named in the error, in Python's words, and nothing is written",
        words == format!("[WinError 183] Cannot create a file when that file already exists: {shown}")
            && testkit::snapshot(&top).len() == 1,
        &words,
    );
}

#[test]
fn the_page_s_types() {
    let mut c = checks();
    let cfg = ts_rs::Config::new().with_large_int("number");
    let decl = <Format as ts_rs::TS>::decl(&cfg);
    let keys: Vec<String> =
        Format::ALL.iter().map(|f| pyjson::to_value(f).unwrap()).map(|v| v.as_str().unwrap().to_owned()).collect();
    c.check(
        "page types: the file types of Save filters cross to the page as their keys (exports.FORMATS)",
        decl.contains(
            r#""apo" | "graphic" | "poweramp" | "uapp" | "soundsource" | "voicemeeter" | "rockbox" | "convolution""#,
        ) && keys == FORMATS,
        &(decl, keys),
    );
}

#[test]
fn a_save_writes_only_into_its_folder() {
    let mut c = checks();
    let top = session().folder("only here");
    let out = top.join("Saved EQs");
    let names: Vec<PathBuf> = write(&atomic().1, &shelf_and_peak(), -3.5, "..\\..\\evil", None, &out, &mut Vec::new())
        .unwrap()
        .files
        .into_iter()
        .map(|(_, p)| p)
        .collect();
    let all: Vec<PathBuf> = testkit::snapshot(&top).into_keys().collect();
    c.check(
        "files: a name from outside makes files only inside Saved EQs",
        !names.is_empty() && names.iter().all(|p| p.parent() == Some(out.as_path())) && all.len() == names.len(),
        &all,
    );
}
