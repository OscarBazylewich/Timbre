//! Each EQ app's file, as text (exports.apo_text, poweramp_json, uapp_xml, soundsource_text, voicemeeter_xml,
//! rockbox_cfg), with what the app's limits change said in `notes`. A format that can't hold an EQ gives None and
//! says why ("Skipped SoundSource: supports up to 32 filters (this EQ has 40). Use Best fit with max 32 filters.").
//! The line ends and characters are 1.7.17's; `write` saves each in its encoding.

use base::pyjson::{self, Dict, Style, Value};
use eqset::py;

use crate::apps::{self, for_app, note_change, py_max, py_min};
use crate::{Filter, Kind, q_decimals};

/// A number with up to `digits` decimals, its zeros at the end left out ("105", "100.25").
fn num(v: f64, digits: usize) -> String {
    if digits == 0 {
        return format!("{v:.0}");
    }
    format!("{v:.digits$}").trim_end_matches('0').trim_end_matches('.').to_owned()
}

fn switched_on(filters: &[Filter]) -> Vec<Filter> {
    filters.iter().filter(|f| f.enabled).copied().collect()
}

// ---------------------------------------------------------------- Equalizer APO / squig.link

/// The Equalizer APO / squig.link file: "Preamp: -6.6 dB", then "Filter 1: ON PK Fc 105 Hz Gain 3.0 dB Q 0.700" (LSC
/// and HSC for the shelves, OFF for a filter switched off), CRLF. squig.link's Import, Equalizer APO, Peace and
/// EasyEffects read it. Whole Hz unless a frequency has decimals (typed in the filter editor).
pub fn apo_text(cfg: &Value, filters: &[Filter], preamp: f64, notes: &mut Vec<String>) -> String {
    let qd = q_decimals(cfg);
    let (applied, past) = for_app(&apps::APO, filters, qd);
    note_change(&apps::APO, filters, &applied, &past, preamp, notes);
    let mut lines = vec![format!("Preamp: {preamp:.1} dB")];
    for (i, f) in applied.iter().enumerate() {
        let on = if f.enabled { "ON" } else { "OFF" };
        let kind = match f.kind {
            Kind::Pk => "PK",
            Kind::Lsq => "LSC",
            Kind::Hsq => "HSC",
        };
        lines.push(format!(
            "Filter {}: {on} {kind} Fc {} Hz Gain {:.1} dB Q {:.qd$}",
            i + 1,
            num(f.freq, 2),
            f.gain,
            f.q
        ));
    }
    lines.join("\r\n") + "\r\n"
}

// ---------------------------------------------------------------- Poweramp

/// A preset Poweramp and Poweramp Equalizer import (Equalizer › Presets › Import), in the parametric layout of the
/// presets it exports: its first two bands are always the bass and treble tone controls (left at 0 dB); JSON with an
/// indent of 1, LF.
pub fn poweramp_json(filters: &[Filter], preamp: f64, name: &str, notes: &mut Vec<String>) -> String {
    let band = |kind: i64, frequency: i64, q: f64, gain: f64| {
        let pairs = [
            ("type", Value::Int(kind)),
            ("channels", Value::Int(0)),
            ("frequency", Value::Int(frequency)),
            ("q", Value::Float(q)),
            ("gain", Value::Float(gain)),
            ("color", Value::Int(0)),
        ];
        Value::Dict(pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect::<Dict>())
    };
    let mut bands = vec![band(0, 90, 0.0, 0.0), band(1, 10000, 0.0, 0.0)];
    let (applied, past) = for_app(&apps::POWERAMP, filters, 3);
    note_change(&apps::POWERAMP, filters, &applied, &past, preamp, notes);
    for f in applied.iter().filter(|f| f.enabled) {
        // (its band types, as in its own exported presets)
        let kind = match f.kind {
            Kind::Lsq => 0,
            Kind::Hsq => 1,
            Kind::Pk => 2,
        };
        bands.push(band(kind, f.freq as i64, f.q, f.gain));
    }
    let preset = [
        ("name", Value::from(name)),
        ("preamp", Value::Float(py::round_places(preamp, 2))),
        ("parametric", Value::Bool(true)),
        ("bands", Value::List(bands)),
    ];
    let preset = Value::Dict(preset.into_iter().map(|(k, v)| (k.to_owned(), v)).collect::<Dict>());
    pyjson::dumps(&Value::List(vec![preset]), &Style::indent(1))
}

// ---------------------------------------------------------------- USB Audio Player PRO

/// Its parametric EQ (ToneBoosters): 10 bands, each stored as 6 values from 0 to 1.
pub const UAPP_BANDS: usize = 10;
const UAPP_F: (f64, f64) = (16.0, 20000.0);
const UAPP_Q: (f64, f64) = (0.1, 10.0);
const UAPP_GAIN: f64 = 20.0;
/// Its filter type "analog bell".
const UAPP_BELL: &str = "0.21428572";

/// Why USB Audio Player PRO can't hold these filters, or None.
pub(crate) fn uapp_refusal(filters: &[Filter]) -> Option<String> {
    let on = switched_on(filters);
    if on.iter().any(|f| f.kind != Kind::Pk) {
        Some("only peaking filters are supported, not shelves".to_owned())
    } else if on.len() > UAPP_BANDS {
        Some(format!("supports up to {UAPP_BANDS} filters (this EQ has {})", on.len()))
    } else {
        None
    }
}

/// Python's xml.sax.saxutils.quoteattr: the text as an XML attribute value with its quotes.
fn quoteattr(text: &str) -> String {
    let mut s = text.replace('&', "&amp;").replace('>', "&gt;").replace('<', "&lt;");
    s = s.replace('\n', "&#10;").replace('\r', "&#13;").replace('\t', "&#9;");
    if !s.contains('"') {
        format!("\"{s}\"")
    } else if !s.contains('\'') {
        format!("'{s}'")
    } else {
        format!("\"{}\"", s.replace('"', "&quot;"))
    }
}

/// A preset for UAPP's ToneBoosters parametric EQ (copied into the TBEQPresets folder in UAPP's folder on the phone):
/// frequency and Q stored as cube roots of their place in the range, gain as its place in ±20 dB; CRLF, no line end
/// at its end. Only peaking filters, at most 10: None (said in `notes`) for an EQ it can't hold.
pub fn uapp_xml(filters: &[Filter], preamp: f64, name: &str, notes: &mut Vec<String>) -> Option<String> {
    if let Some(why) = uapp_refusal(filters) {
        notes.push(format!(
            "Skipped USB Audio Player PRO: {why}. Use Best fit with no shelves and max {UAPP_BANDS} filters."
        ));
        return None;
    }
    let value = |v: f64| py::float_str(py::round_places(v, 8));
    let place = |v: f64, (lo, hi): (f64, f64)| (py_min(py_max(v, lo), hi) - lo) / (hi - lo);
    let on = switched_on(filters);
    let (applied, past) = for_app(&apps::UAPP, &on, 3);
    let pre = py_max(-UAPP_GAIN, py_min(UAPP_GAIN, preamp));
    note_change(&apps::UAPP, &on, &applied, &past, pre, notes);
    if preamp < -UAPP_GAIN {
        // (as Rockbox's: said, not silently clipped)
        notes.push(format!(
            "USB Audio Player PRO: pre-amp cut maxes out at {} dB (this EQ needs {:.1} dB). Clipping may occur.",
            py::fmt_g(UAPP_GAIN),
            -preamp
        ));
    }
    let mut values: Vec<String> = Vec::with_capacity(66);
    for i in 0..UAPP_BANDS {
        match applied.get(i) {
            Some(f) => values.extend([
                value(place(f.freq, UAPP_F).powf(1.0 / 3.0)),
                value((f.gain + UAPP_GAIN) / (2.0 * UAPP_GAIN)),
                "1".to_owned(),
                value(place(f.q, UAPP_Q).powf(1.0 / 3.0)),
                UAPP_BELL.to_owned(),
                "0".to_owned(),
            ]),
            // (a band not used: off, 16 kHz, 0 dB, Q 0.71)
            None => values.extend(["0.9282573", "0.5", "0", "0.39434525", UAPP_BELL, "0"].map(str::to_owned)),
        }
    }
    // (the output section: the pre-amp)
    values.extend([
        "0".to_owned(),
        value((pre + UAPP_GAIN) / (2.0 * UAPP_GAIN)),
        "1".to_owned(),
        "0.33333334".to_owned(),
        "0.05".to_owned(),
        "0".to_owned(),
    ]);
    let body: String = values.iter().map(|v| format!("<Value>{v}</Value>\r\n")).collect();
    Some(format!(
        "<?xml version=\"1.0\" encoding=\"iso-8859-1\"?>\r\n<Preset>\r\n<PresetInfo Name={} TenBand=\"1\">\r\n{body}\
         </PresetInfo>\r\n</Preset>",
        quoteattr(name)
    ))
}

// ---------------------------------------------------------------- SoundSource

/// Rogue Amoeba's limit: "up to 32 parametric filter settings".
pub const SOUNDSOURCE_FILTERS: usize = 32;

pub(crate) fn soundsource_refusal(filters: &[Filter]) -> Option<String> {
    let n = switched_on(filters).len();
    (n > SOUNDSOURCE_FILTERS).then(|| format!("supports up to {SOUNDSOURCE_FILTERS} filters (this EQ has {n})"))
}

/// SoundSource (macOS), Headphone EQ › Add Other Profile…: Equalizer APO's layout with LS and HS for the shelves, the
/// filters switched on only, "Preamp: -6.60 dB", LF (as AutoEq's web app writes it). None for more than 32 filters.
pub fn soundsource_text(cfg: &Value, filters: &[Filter], preamp: f64, notes: &mut Vec<String>) -> Option<String> {
    let qd = q_decimals(cfg);
    if let Some(why) = soundsource_refusal(filters) {
        notes.push(format!("Skipped SoundSource: {why}. Use Best fit with max {SOUNDSOURCE_FILTERS} filters."));
        return None;
    }
    let on = switched_on(filters);
    let (applied, past) = for_app(&apps::SOUNDSOURCE, &on, qd);
    note_change(&apps::SOUNDSOURCE, &on, &applied, &past, preamp, notes);
    let mut lines = vec![format!("Preamp: {preamp:.2} dB")];
    for (i, f) in applied.iter().enumerate() {
        let kind = match f.kind {
            Kind::Pk => "PK",
            Kind::Lsq => "LS",
            Kind::Hsq => "HS",
        };
        lines.push(format!(
            "Filter {}: ON {kind} Fc {} Hz Gain {:.1} dB Q {:.qd$}",
            i + 1,
            num(f.freq, 2),
            f.gain,
            f.q
        ));
    }
    Some(lines.join("\n") + "\n")
}

// ---------------------------------------------------------------- Voicemeeter

/// EQ cells per channel on a Voicemeeter bus.
pub const VOICEMEETER_CELLS: usize = 6;

pub(crate) fn voicemeeter_refusal(filters: &[Filter]) -> Option<String> {
    let n = switched_on(filters).len();
    (n > VOICEMEETER_CELLS).then(|| format!("supports up to {VOICEMEETER_CELLS} filters (this EQ has {n})"))
}

/// Voicemeeter (Windows), a bus's EQ › right-click its top bar › Load EQ Settings: the same filters on all 8 channels,
/// the cells not used switched off, LF. The file has no pre-amp: the notes say what to lower the bus by. None for
/// more filters than its cells.
pub fn voicemeeter_xml(filters: &[Filter], preamp: f64, notes: &mut Vec<String>) -> Option<String> {
    if let Some(why) = voicemeeter_refusal(filters) {
        notes.push(format!("Skipped Voicemeeter: {why}. Use Best fit with max {VOICEMEETER_CELLS} filters."));
        return None;
    }
    let on = switched_on(filters);
    let (applied, past) = for_app(&apps::VOICEMEETER, &on, 3);
    note_change(&apps::VOICEMEETER, &on, &applied, &past, preamp, notes);
    if preamp < 0.0 {
        notes.push(format!("Voicemeeter: EQ files don't include a pre-amp. Lower the bus gain by {:.1} dB.", -preamp));
    }
    let unused = Filter::new(Kind::Pk, 1000.0, 0.0, 1.0);
    let mut lines: Vec<String> =
        ["<?xml version=\"1.0\" encoding=\"utf-8\"?>", "<VBAudioVoicemeeterBUSEQConfig>", "<VoiceMeeterBUSEQ>"]
            .map(str::to_owned)
            .to_vec();
    for channel in 1..=8 {
        for i in 0..VOICEMEETER_CELLS {
            let f = applied.get(i).unwrap_or(&unused);
            let kind = match f.kind {
                Kind::Pk => 0,
                Kind::Lsq => 5,
                Kind::Hsq => 6,
            };
            lines.push(format!(
                "<Bus index=\"1\" channel=\"{channel}\" cell=\"{}\" EQon=\"{}\" EQtype=\"{kind}\" dblevel=\"{:.2}\" \
                 freq=\"{:.2}\" Q=\"{:.2}\" />",
                i + 1,
                u8::from(i < on.len()),
                f.gain,
                f.freq,
                f.q
            ));
        }
    }
    lines.extend(["</VoiceMeeterBUSEQ>", "</VBAudioVoicemeeterBUSEQConfig>"].map(str::to_owned));
    Some(lines.join("\n") + "\n")
}

// ---------------------------------------------------------------- Rockbox

/// Its EQ: a low shelf, 8 peaking filters, a high shelf.
pub const ROCKBOX_PEAKS: usize = 8;
/// Where the peaking bands not used sit (at 0 dB).
const ROCKBOX_UNUSED: [f64; ROCKBOX_PEAKS] = [64.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0];

fn of_kind(filters: &[Filter], kind: Kind) -> Vec<Filter> {
    filters.iter().filter(|f| f.kind == kind).copied().collect()
}

pub(crate) fn rockbox_refusal(filters: &[Filter]) -> Option<String> {
    let on = switched_on(filters);
    let peaks = of_kind(&on, Kind::Pk).len();
    if of_kind(&on, Kind::Lsq).len() > 1 || of_kind(&on, Kind::Hsq).len() > 1 {
        Some("supports only one low shelf and one high shelf".to_owned())
    } else if peaks > ROCKBOX_PEAKS {
        Some(format!("supports up to {ROCKBOX_PEAKS} peaking filters plus two shelves (this EQ has {peaks})"))
    } else {
        None
    }
}

/// Python's round(x) of a float: the nearest whole number, a half to the even one.
fn whole(x: f64) -> i64 {
    x.round_ties_even() as i64
}

/// Rockbox (music players running it; copied onto the player, then Sound Settings › Equalizer › Browse EQ Presets):
/// frequency in Hz, Q and gain in tenths, the pre-amp as its "precut" (0 to 24 dB), LF, ASCII. Its filters are the
/// same maths as the app's. None for an EQ it can't hold.
pub fn rockbox_cfg(filters: &[Filter], preamp: f64, notes: &mut Vec<String>) -> Option<String> {
    if let Some(why) = rockbox_refusal(filters) {
        notes.push(format!("Skipped Rockbox: {why}. Use Best fit with max {ROCKBOX_PEAKS} filters."));
        return None;
    }
    let on = switched_on(filters);
    let (applied, past) = for_app(&apps::ROCKBOX, &on, 3);
    // (rounded before it is held to 0 to 240: a pre-amp of -1e300 is a precut of 240)
    let tenths = (-preamp * 10.0).round_ties_even();
    let precut = if tenths > 240.0 {
        240
    } else if tenths > 0.0 {
        tenths as i64
    } else {
        0
    };
    note_change(&apps::ROCKBOX, &on, &applied, &past, preamp, notes);
    if -preamp > 24.05 {
        notes
            .push(format!("Rockbox: precut maxes out at 24 dB (this EQ needs {:.1} dB). Clipping may occur.", -preamp));
    }
    let band = |f: &Filter| format!("{}, {}, {}", whole(f.freq), whole(f.q * 10.0).max(1), whole(f.gain * 10.0));
    let mut peaks = of_kind(&applied, Kind::Pk);
    let used = peaks.len();
    peaks.extend(ROCKBOX_UNUSED[used..].iter().map(|&hz| Filter::new(Kind::Pk, hz, 0.0, 1.0)));
    let low = of_kind(&applied, Kind::Lsq).first().copied().unwrap_or(Filter::new(Kind::Lsq, 32.0, 0.0, 0.7));
    let high = of_kind(&applied, Kind::Hsq).first().copied().unwrap_or(Filter::new(Kind::Hsq, 16000.0, 0.0, 0.7));
    let mut lines = vec!["eq enabled: on".to_owned(), format!("eq precut: {precut}")];
    lines.push(format!("eq low shelf filter: {}", band(&low)));
    lines.extend(peaks.iter().enumerate().map(|(i, f)| format!("eq peak filter {}: {}", i + 1, band(f))));
    lines.push(format!("eq high shelf filter: {}", band(&high)));
    Some(lines.join("\n") + "\n")
}
