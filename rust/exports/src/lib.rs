//! AutoEQ Studio's Save filters (app\eq\exports.py): an EQ written into your Saved EQs folder as the file each EQ app
//! imports, byte for byte as 1.7.17 writes it, so a file saved by either app is the same file:
//!
//! - `texts`: each format's text: Equalizer APO / squig.link (.txt), Poweramp (.json), USB Audio Player PRO (.xml),
//!   SoundSource (.txt), Voicemeeter (.xml), Rockbox (.cfg), and what each refuses ("Skipped …").
//! - `apps`: what each EQ app does with the filters (its ranges and its file's precision), and the notes saying how
//!   much that changes the EQ.
//! - `convolution`: the EQ as an impulse response, saved as a 32-bit float stereo WAV.
//! - `response`: the app's own filter maths (engines.biquad and eq_gain), which the notes and the WAV use.
//!
//! Here: the pre-amp rule, the file names (110 characters, the " - N filters" part kept whole), the formats asked for,
//! the files a save would replace, and `write`, which saves each file in one step through base (Equalizer APO reloads
//! a file it uses the moment it changes). The GraphicEQ text (Wavelet) is the curves crate's. Filters come checked by
//! store's clean_filters, as the page sends them (`filters_from`).

pub mod apps;
pub mod convolution;
pub mod response;
pub mod texts;

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use base::files::{self, Encoding, Errors, Newline, TextOptions};
use base::pyjson::Value;
use base::words;
use eqset::py;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use apps::{App, for_app, note_change};
pub use convolution::{impulse_response, wav_bytes};
pub use texts::{apo_text, poweramp_json, rockbox_cfg, soundsource_text, uapp_xml, voicemeeter_xml};

/// The file types Save filters writes, in 1.7.17's order (exports.FORMATS); each is ticked in the settings
/// "export.<key>".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Apo,
    Graphic,
    Poweramp,
    Uapp,
    Soundsource,
    Voicemeeter,
    Rockbox,
    Convolution,
}

/// The formats' keys, in their order (exports.FORMATS).
pub const FORMATS: [&str; 8] =
    ["apo", "graphic", "poweramp", "uapp", "soundsource", "voicemeeter", "rockbox", "convolution"];

impl Format {
    pub const ALL: [Format; 8] = [
        Format::Apo,
        Format::Graphic,
        Format::Poweramp,
        Format::Uapp,
        Format::Soundsource,
        Format::Voicemeeter,
        Format::Rockbox,
        Format::Convolution,
    ];

    pub fn key(self) -> &'static str {
        FORMATS[self as usize]
    }

    pub fn from_key(key: &str) -> Option<Format> {
        FORMATS.iter().position(|k| *k == key).map(|i| Format::ALL[i])
    }

    /// The end of its file's name, after the name (ENDINGS); None for the convolution WAV, whose name holds its rate.
    pub fn ending(self) -> Option<&'static str> {
        Some(match self {
            Format::Apo => " - filters.txt",
            Format::Graphic => " - GraphicEQ.txt",
            Format::Poweramp => " - Poweramp.json",
            Format::Uapp => " - UAPP.xml",
            Format::Soundsource => " - SoundSource.txt",
            Format::Voicemeeter => " - Voicemeeter.xml",
            Format::Rockbox => " - Rockbox.cfg",
            Format::Convolution => return None,
        })
    }
}

/// A filter's type: a peak, a low shelf or a high shelf.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pk,
    Lsq,
    Hsq,
}

impl Kind {
    /// The app's name for it: "PK", "LSQ", "HSQ".
    pub fn code(self) -> &'static str {
        match self {
            Kind::Pk => "PK",
            Kind::Lsq => "LSQ",
            Kind::Hsq => "HSQ",
        }
    }

    pub fn from_code(code: &str) -> Option<Kind> {
        match code {
            "PK" => Some(Kind::Pk),
            "LSQ" => Some(Kind::Lsq),
            "HSQ" => Some(Kind::Hsq),
            _ => None,
        }
    }
}

/// One filter of an EQ: its type, frequency (Hz), gain (dB) and Q, and whether it is switched on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filter {
    pub kind: Kind,
    pub freq: f64,
    pub gain: f64,
    pub q: f64,
    pub enabled: bool,
}

impl Filter {
    /// A filter switched on.
    pub fn new(kind: Kind, freq: f64, gain: f64, q: f64) -> Filter {
        Filter { kind, freq, gain, q, enabled: true }
    }

    /// A filter as store's clean_filters gives it ({type, enabled, freq, gain, q}); None for anything else.
    pub fn from_clean(v: &Value) -> Option<Filter> {
        Some(Filter {
            kind: Kind::from_code(v.get("type")?.as_str()?)?,
            freq: v.get("freq")?.as_f64()?,
            gain: v.get("gain")?.as_f64()?,
            q: v.get("q")?.as_f64()?,
            enabled: v.get("enabled")?.as_bool()?,
        })
    }
}

/// Why a save couldn't be done.
#[derive(Debug)]
pub enum ExportError {
    /// The app's own words, as 1.7.17 says them ("Unknown file format: APO", "Pre-amp must be a number", "Filter 2: Q
    /// (0) must be between 0.03 and 27").
    Words(String),
    /// A number past what Python's arithmetic took, with Python's words (its OverflowError): a pre-amp of 1e308 ("cannot
    /// convert float infinity to integer"), one too large for a float ("int too large to convert to float"), the
    /// convolution file of a pre-amp over about 6165 dB ("(34, 'Result too large')").
    TooLarge(String),
    /// A file or folder that couldn't be written (another program has the file open, the disk refused).
    Io { path: PathBuf, error: io::Error },
}

impl fmt::Display for ExportError {
    /// The words 1.7.17 shows (its str() of the error). A file error names the file itself, as Python words Windows'
    /// own errors ("[WinError 32] The process cannot access the file …: 'C:\\…\\EQ - filters.txt'").
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExportError::Words(w) | ExportError::TooLarge(w) => f.write_str(w),
            ExportError::Io { path, error } => match error.raw_os_error() {
                Some(code) => {
                    let text = error.to_string();
                    let text = text.strip_suffix(&format!(" (os error {code})")).unwrap_or(&text);
                    // (Python leaves out the message's last period and line end)
                    let text = text.trim_end_matches(|c: char| c <= ' ' || c == '.');
                    write!(f, "[WinError {code}] {text}: {}", py::repr(&Value::from(path.to_string_lossy().as_ref())))
                }
                None => write!(f, "{error}"),
            },
        }
    }
}

impl std::error::Error for ExportError {}

impl From<store::StoreError> for ExportError {
    fn from(e: store::StoreError) -> ExportError {
        match e {
            store::StoreError::Words(w) => ExportError::Words(w),
            store::StoreError::TooLarge => ExportError::TooLarge(store::TOO_LARGE.to_owned()),
            // (clean_filters reads no file: it gives none of these)
            store::StoreError::Io(e) => ExportError::Words(e.to_string()),
        }
    }
}

fn io_error(path: &Path) -> impl FnOnce(io::Error) -> ExportError + '_ {
    move |error| ExportError::Io { path: path.to_path_buf(), error }
}

// ---------------------------------------------------------------- what the page sends

/// The filters the page sent, checked by store's clean_filters ("Filters are missing", "Filter 2: Q (0) must be between
/// 0.03 and 27"), switched-off ones kept.
pub fn filters_from(filters: Option<&Value>) -> Result<Vec<Filter>, ExportError> {
    let clean = store::filters::clean_filters(filters)?;
    Ok(clean.iter().filter_map(Filter::from_clean).collect())
}

/// The pre-amp the page sent, as a number (exports.clean_preamp): a number, or a text Python's float() reads ("-3.5");
/// anything else, or a pre-amp that isn't finite, is "Pre-amp must be a number".
pub fn clean_preamp(preamp: Option<&Value>) -> Result<f64, ExportError> {
    let p = match preamp {
        Some(Value::Int(i)) => *i as f64,
        Some(Value::BigInt(digits)) => match digits.parse::<f64>() {
            Ok(x) if x.is_finite() => x,
            _ => return Err(ExportError::TooLarge(store::TOO_LARGE.to_owned())),
        },
        Some(Value::Float(x)) => *x,
        Some(Value::Bool(b)) => f64::from(u8::from(*b)),
        Some(Value::Str(s)) => py::float_of(s).unwrap_or(f64::NAN),
        _ => f64::NAN,
    };
    if !p.is_finite() {
        return Err(ExportError::Words("Pre-amp must be a number".to_owned()));
    }
    Ok(p)
}

/// The pre-amp written into the files: the EQ's own (minus its highest boost), rounded down to 0.1 dB so it never
/// under-attenuates; the 1e-9 keeps -6.6 at -6.6 (export.preamp_rounding "safe" and export.extra_headroom 0 are fixed:
/// eqset's FIXED).
pub fn preamp_value(preamp: f64) -> Result<f64, ExportError> {
    let tenths = preamp * 10.0 + 1e-9;
    if tenths.is_nan() {
        return Err(ExportError::Words("cannot convert float NaN to integer".to_owned()));
    }
    if tenths.is_infinite() {
        return Err(ExportError::TooLarge("cannot convert float infinity to integer".to_owned()));
    }
    Ok(tenths.floor() / 10.0)
}

// ---------------------------------------------------------------- names

/// Characters of a file's name before its ending (" - GraphicEQ.txt"…), well within Windows' path limit.
pub const NAME_MAX: usize = 110;

/// Python's s[:n] for a count that may be negative (all but the last -n characters).
fn first_chars(s: &str, n: i64) -> &str {
    let len = words::char_len(s) as i64;
    words::cut(s, if n >= 0 { n } else { (len + n).max(0) } as usize)
}

/// A file name part Windows accepts (base's safe_name, "EQ" when nothing is left). A longer one keeps its last " - "
/// part whole (the filter count: "10 filters") and the rest (device and target) is cut at a word, marked with "…".
pub fn file_base(name: &str, max_len: usize) -> String {
    let name = files::safe_name(name, "EQ", 1_000_000, true);
    if words::char_len(&name) <= max_len {
        return name;
    }
    let (mut head, mut sep, mut tail) = match name.rsplit_once(" - ") {
        Some((h, t)) => (h, " - ", t),
        None => ("", "", name.as_str()),
    };
    if sep.is_empty() || words::char_len(tail) > max_len / 2 {
        (head, sep, tail) = (name.as_str(), "", "");
    }
    let room = max_len as i64 - words::char_len(sep) as i64 - words::char_len(tail) as i64 - 1;
    let start = first_chars(head, room);
    let cut = start.rsplit_once(' ').map_or(start, |(before, _)| before);
    let cut = cut.trim_end_matches([' ', '-', ',', '.', '(']);
    files::safe_name(&format!("{cut}\u{2026}{sep}{tail}"), "EQ", max_len, true)
}

// ---------------------------------------------------------------- the settings read here

fn export_setting<'a>(cfg: &'a Value, key: &str) -> Option<&'a Value> {
    cfg.get("export")?.get(key)
}

/// A whole number of the "export" settings (int() of it), or `default`.
fn export_int(cfg: &Value, key: &str, default: i64) -> i64 {
    match export_setting(cfg, key) {
        Some(Value::Int(i)) => *i,
        Some(Value::Float(x)) if x.is_finite() => x.trunc() as i64,
        Some(Value::Bool(b)) => i64::from(*b),
        _ => default,
    }
}

/// The decimals of Q in Equalizer APO's and SoundSource's files (eqset's FIXED keeps it at 3; a test sets 1).
pub fn q_decimals(cfg: &Value) -> usize {
    export_int(cfg, "q_decimals", 3).max(0) as usize
}

/// The convolution file's sample rate (eqset's FIXED keeps it at 48 kHz).
pub fn convolution_rate(cfg: &Value) -> i64 {
    export_int(cfg, "convolution_rate", 48000)
}

/// The sample rate the GraphicEQ text is worked out at (the settings' "site.sample_rate").
fn sample_rate(cfg: &Value) -> f64 {
    cfg.get("site").and_then(|s| s.get("sample_rate")).and_then(Value::as_f64).unwrap_or(48000.0)
}

/// The formats to write (exports._formats): those asked for, by key; none asked (no list, or an empty one): those
/// ticked in the settings. A key that isn't one, or something other than a list, is "Unknown file format: <it>".
pub fn formats(cfg: &Value, asked: Option<&Value>) -> Result<Vec<Format>, ExportError> {
    let Some(asked) = asked.filter(|a| py::truthy(a)) else {
        return Ok(Format::ALL.into_iter().filter(|f| export_setting(cfg, f.key()).is_some_and(py::truthy)).collect());
    };
    let unknown = |v: &Value| ExportError::Words(format!("Unknown file format: {}", py::str_of(v)));
    let Value::List(items) = asked else { return Err(unknown(asked)) };
    items.iter().map(|v| v.as_str().and_then(Format::from_key).ok_or_else(|| unknown(v))).collect()
}

/// The file each format would be written as (exports.file_names): the name made safe, then the format's ending; for the
/// convolution WAV " - convolution 48 kHz.wav". A format asked twice is named once.
pub fn file_names(cfg: &Value, base_name: &str, asked: Option<&Value>) -> Result<Vec<(Format, String)>, ExportError> {
    let safe = file_base(base_name, NAME_MAX);
    let rate = convolution_rate(cfg);
    let mut out: Vec<(Format, String)> = Vec::new();
    for f in formats(cfg, asked)? {
        if out.iter().any(|(g, _)| *g == f) {
            continue;
        }
        let name = match f.ending() {
            Some(ending) => format!("{safe}{ending}"),
            None => format!("{safe} - convolution {} kHz.wav", py::fmt_g(rate as f64 / 1000.0)),
        };
        out.push((f, name));
    }
    Ok(out)
}

/// Whether a format can hold these filters (exports.writable): `write` leaves out one that can't, with a note saying why.
pub fn writable(cfg: &Value, format: Format, filters: &[Filter]) -> bool {
    match format {
        Format::Uapp => texts::uapp_refusal(filters).is_none(),
        Format::Soundsource => texts::soundsource_refusal(filters).is_none(),
        Format::Voicemeeter => texts::voicemeeter_refusal(filters).is_none(),
        Format::Rockbox => texts::rockbox_refusal(filters).is_none(),
        Format::Convolution => convolution::too_high(filters, convolution_rate(cfg)).is_none(),
        Format::Apo | Format::Graphic | Format::Poweramp => true,
    }
}

/// The files a save would replace, by name: already in `out_dir`, and (with the filters) of a format that can hold
/// them, as a file that won't be written isn't asked about (exports.files_to_replace).
pub fn files_to_replace(
    cfg: &Value,
    base_name: &str,
    asked: Option<&Value>,
    out_dir: &Path,
    filters: Option<&[Filter]>,
) -> Result<Vec<String>, ExportError> {
    Ok(file_names(cfg, base_name, asked)?
        .into_iter()
        .filter(|(f, name)| out_dir.join(name).exists() && filters.is_none_or(|fl| writable(cfg, *f, fl)))
        .map(|(_, name)| name)
        .collect())
}

// ---------------------------------------------------------------- the save

/// What a save wrote: each format's file, in the formats' order, and the pre-amp written into them.
#[derive(Clone, Debug, PartialEq)]
pub struct Written {
    pub files: Vec<(Format, PathBuf)>,
    pub preamp: f64,
}

/// The rows of squig.link's EQ: its Import drops the filters past them.
pub const SQUIGLINK_FILTERS: usize = 20;
/// EasyEffects' equalizer bands.
pub const EASYEFFECTS_FILTERS: usize = 32;

const UTF8: TextOptions = TextOptions { encoding: Encoding::Utf8, newline: Newline::Keep, errors: Errors::Strict };

/// Saves the chosen formats into `out_dir` (made when missing), each file in one step (exports.write): the formats asked
/// for, else those ticked in the settings. The pre-amp is `preamp_value` of the EQ's own; what a format can't hold
/// as it is goes into `notes`, as does a format left out. Files written before an error stay written, as in 1.7.17.
pub fn write(
    cfg: &Value,
    filters: &[Filter],
    preamp_raw: f64,
    base_name: &str,
    asked: Option<&Value>,
    out_dir: &Path,
    notes: &mut Vec<String>,
) -> Result<Written, ExportError> {
    files::make_folder(out_dir).map_err(io_error(out_dir))?;
    let formats = formats(cfg, asked)?;
    let preamp = preamp_value(preamp_raw)?;
    let safe = file_base(base_name, NAME_MAX);
    let names = file_names(cfg, base_name, asked)?;
    let mut written: Vec<(Format, PathBuf)> = Vec::new();
    let mut out = |format: Format, text: &str, opts: &TextOptions| -> Result<(), ExportError> {
        let path = out_dir.join(format!("{safe}{}", format.ending().unwrap_or_default()));
        files::write_text(&path, text, opts).map_err(io_error(&path))?;
        written.push((format, path));
        Ok(())
    };
    let asked_for = |f: Format| formats.contains(&f);
    if asked_for(Format::Apo) {
        out(Format::Apo, &apo_text(cfg, filters, preamp, notes), &UTF8)?;
        let n = filters.iter().filter(|f| f.enabled).count();
        if n > SQUIGLINK_FILTERS {
            // (squig.link's Import, and with more filters EasyEffects too: Help's page of this file names them)
            let also = if n > EASYEFFECTS_FILTERS { format!(" or {EASYEFFECTS_FILTERS}") } else { String::new() };
            notes
                .push(format!("Note: this EQ has {n} filters (some apps limit imports to {SQUIGLINK_FILTERS}{also})."));
        }
    }
    if asked_for(Format::Graphic) {
        let on: Vec<curves::Filter> = filters
            .iter()
            .filter(|f| f.enabled)
            .map(|f| curves::Filter::new(f.kind.code(), f.freq, f.gain, f.q))
            .collect();
        // (written as Python's text files are by default: "\n" as "\r\n", and the text has none)
        let crlf = TextOptions { newline: Newline::Crlf, ..UTF8 };
        out(Format::Graphic, &curves::graphic_eq_text(&on, sample_rate(cfg)), &crlf)?;
    }
    if asked_for(Format::Poweramp) {
        out(Format::Poweramp, &poweramp_json(filters, preamp, &safe, notes), &UTF8)?;
    }
    if asked_for(Format::Uapp)
        && let Some(text) = uapp_xml(filters, preamp, &safe, notes)
    {
        let latin1 = TextOptions { encoding: Encoding::Latin1, errors: Errors::XmlCharRefReplace, ..UTF8 };
        out(Format::Uapp, &text, &latin1)?;
    }
    if asked_for(Format::Soundsource)
        && let Some(text) = soundsource_text(cfg, filters, preamp, notes)
    {
        out(Format::Soundsource, &text, &UTF8)?;
    }
    if asked_for(Format::Voicemeeter)
        && let Some(text) = voicemeeter_xml(filters, preamp, notes)
    {
        out(Format::Voicemeeter, &text, &UTF8)?;
    }
    if asked_for(Format::Rockbox)
        && let Some(text) = rockbox_cfg(filters, preamp, notes)
    {
        out(Format::Rockbox, &text, &TextOptions { encoding: Encoding::Ascii, ..UTF8 })?;
    }
    if asked_for(Format::Convolution) {
        let fs = convolution_rate(cfg);
        if let Some(h) = impulse_response(filters, preamp, fs, notes)? {
            let name = names.iter().find(|(f, _)| *f == Format::Convolution).map(|(_, n)| n.as_str()).unwrap_or("");
            let path = out_dir.join(name);
            files::write_atomic(&path, &wav_bytes(&h, fs)).map_err(io_error(&path))?;
            written.push((Format::Convolution, path));
        }
    }
    Ok(Written { files: written, preamp })
}
