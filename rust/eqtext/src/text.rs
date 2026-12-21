//! Reading EQ text made elsewhere, as Equalizer APO plays it (eq\eqtext.py): its config lines (AutoEq's
//! ParametricEQ.txt, squig.link's export, Equalizer APO's Editor, Peace's peace.txt), Room EQ Wizard's filter export
//! ("Export filter settings as text") and Peace's own presets (.peace). Make an EQ's "By hand" and Listen's EQs to
//! compare start from them.
//!
//! The app's EQs have peaking filters and shelves ("PK", "LSQ", "HSQ": a shelf's frequency is its centre, its
//! steepness a Q, as Equalizer APO's "LSC … Q" plays it). A line in another form is turned into that exactly, by
//! Equalizer APO's own rules (apoline.rs):
//! - every comma in a Filter line is a decimal point ("Fc 50,0 Hz"), and a frequency written like "8.000" is 8000 Hz;
//! - "LS"/"HS" with a Q or a slope ("LS 6dB", "HS 12dB", "LS … Q 0.7") is a shelf at its corner frequency: APO moves
//!   it to its centre by 10^(|gain| / 80 / S); "LSC"/"HSC" and a shelf with neither are at their centre;
//! - a slope of N dB is a steepness S = N / 12 (S = 1: Q 0.707), and a shelf with neither Q nor slope has S = 0.9; a
//!   steepness becomes the Q that draws the same curve at that gain: 1 / √((A + 1/A)(1/S − 1) + 2), A = 10^(gain / 40);
//! - a peaking filter's width in octaves ("BW Oct 1") is the Q of the same filter at the sample rate (APO's own
//!   formula depends on it: 48 kHz unless said);
//! - "PEQ" and REW's "Modal" are peaking filters; "None" (REW's empty slots) is nothing.
//!
//! What it can't hold is left out and named, never dropped without a word: other filter types (high- and low-pass,
//! notch, all-pass, band-pass, REW's first-order and Linkwitz filters), a graphic EQ, a convolution, Include, Copy,
//! Delay, conditions and plug-ins, and filters for some channels or devices only. Lines that aren't Equalizer APO's
//! (REW's header, notes) are passed over. Reading never fails.

use std::collections::HashMap;
use std::f64::consts::{LN_2, PI};
use std::sync::LazyLock;

use base::words::{self, SPACE_CLASS as S};
use regex::Regex;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::apoline::{self, Kind, Parsed};
use crate::py::{self, Arith, ci};

/// The sample rate a width in octaves is read at when none is given.
pub const FS: f64 = 48000.0;

/// A filter of the app's EQs: "PK", "LSQ" or "HSQ", its frequency in Hz, gain in dB, Q, and whether it's switched on.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct EqFilter {
    #[serde(rename = "type")]
    pub kind: String,
    pub freq: f64,
    pub gain: f64,
    pub q: f64,
    #[serde(default = "switched_on")]
    pub enabled: bool,
}

fn switched_on() -> bool {
    true
}

impl EqFilter {
    /// The filter as the curves library draws it.
    pub fn curve(&self) -> curves::Filter {
        curves::Filter::new(&self.kind, self.freq, self.gain, self.q)
    }
}

/// An EQ file's or pasted text's EQ.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct EqText {
    pub filters: Vec<EqFilter>,
    /// its own pre-amp in dB (the Preamp lines added up), None when it has none
    pub preamp: Option<f64>,
    /// what it has that the app's EQs can't, in plain words
    pub left_out: Vec<String>,
    /// "Peace", "Room EQ Wizard" or "Equalizer APO"
    pub format: String,
}

/// One "Filter:" line read in the app's terms (eqtext.filter_line's answer).
#[derive(Clone, Debug, PartialEq)]
pub enum FilterLine {
    Filter(EqFilter),
    /// REW's empty slot, a switched-off filter of another type
    Nothing,
    /// a type the app's EQs can't have, by its plain name ("high-pass"…)
    Other(String),
    /// why the line can't be read
    Bad(&'static str),
}

/// A filter written as "frequency gain Q", maybe with its type first (eqtext.plain_line's answer).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlainFilter {
    pub kind: &'static str,
    pub freq: f64,
    pub gain: f64,
    pub q: f64,
}

/// One of the filter editor's limits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limit {
    pub min: f64,
    pub max: f64,
    pub unit: &'static str,
}

/// The filter editor's limits (the Python app's settings.UI_LIMITS "edit.freq", "edit.gain", "edit.q"; the tests
/// check them against the recorded ones): a filter outside them can't be in the app's EQs.
pub const EDIT_FREQ: Limit = Limit { min: 20.0, max: 20000.0, unit: "Hz" };
pub const EDIT_GAIN: Limit = Limit { min: -36.0, max: 35.0, unit: "dB" };
pub const EDIT_Q: Limit = Limit { min: 0.03, max: 27.0, unit: "" };

/// APO's own commands, named as they're left out (eqtext.COMMANDS); any other "Word:" (REW's "Dated:", "Notes:") is
/// passed over. Filter, Preamp, Channel and Device are read.
fn left_out_command(cmd: &str) -> Option<&'static str> {
    Some(match cmd {
        "graphiceq" => "a graphic EQ (GraphicEQ)",
        "convolution" => "convolution (impulse response)",
        "include" => "an included file (Include)",
        "copy" => "a channel copy (Copy)",
        "delay" => "audio delay (Delay)",
        "stage" => "a processing stage (Stage)",
        "if" | "elseif" | "else" | "endif" | "eval" => "conditions (If, Eval)",
        "vstplugin" => "a VST plug-in (VSTPlugin)",
        _ => return None,
    })
}

/// One "Filter:" line's text after the colon ("ON PK Fc 100 Hz Gain 3 dB Q 1"), read as Equalizer APO reads it
/// (apoline::parse) and turned into a filter of the app's at sample rate fs. An error is a number too large or too
/// small for the maths (what Python raised as ArithmeticError).
pub fn filter_line(params: &str, fs: f64) -> Result<FilterLine, Arith> {
    let b = match apoline::parse(params) {
        Parsed::Biquad(b) => b,
        Parsed::Nothing => return Ok(FilterLine::Nothing),
        Parsed::Other(what) => return Ok(FilterLine::Other(what)),
        Parsed::Bad(why) => return Ok(FilterLine::Bad(why)),
    };
    if !matches!(b.kind, Kind::Pk | Kind::Ls | Kind::Hs) {
        return Ok(FilterLine::Other(b.kind.name().to_owned()));
    }
    let filter = |kind: &str, freq: f64, q: f64| {
        FilterLine::Filter(EqFilter { kind: kind.to_owned(), freq, gain: b.gain, q, enabled: b.on })
    };
    if b.kind == Kind::Pk {
        let mut q = b.value;
        if b.by_width {
            // (a width in octaves: the Q of the same filter at this sample rate, as APO works it out)
            let w = py::div(2.0 * PI * b.freq, fs)?;
            if !(0.0 < w && w < PI) {
                return Ok(FilterLine::Bad("frequency too high for sample rate"));
            }
            let sn = w.sin();
            q = py::div(sn, 2.0 * sn * py::sinh(py::div(LN_2 / 2.0 * q * w, sn)?)?)?;
        }
        return Ok(filter("PK", b.freq, q));
    }
    // a shelf: the Q that draws the same curve at its gain, at its centre (a corner moved there)
    let a = py::pow(10.0, b.gain / 40.0)?;
    let q = if b.by_width {
        let inside = (a + py::div(1.0, a)?) * (py::div(1.0, b.value)? - 1.0) + 2.0;
        if inside <= 0.0 {
            return Ok(FilterLine::Bad("slope too steep for gain"));
        }
        py::div(1.0, inside.sqrt())?
    } else {
        if b.corner && apoline::shelf_s(&b)? <= 0.0 {
            return Ok(FilterLine::Bad("Q too high for a shelf"));
        }
        b.value
    };
    Ok(filter(if b.kind == Kind::Ls { "LSQ" } else { "HSQ" }, apoline::centre(&b)?, q))
}

/// One filter as "frequency gain Q", or with its type first ("LSQ 105 4 0.7"), or None when the line isn't one.
pub fn plain_line(s: &str) -> Option<PlainFilter> {
    // (commas part the numbers here, as typed in a list)
    let parts: Vec<&str> = words::strip(s).split(|c: char| words::is_space(c) || c == ',' || c == ';').collect();
    let parts: Vec<&str> = parts.into_iter().filter(|w| !w.is_empty()).collect();
    let kind = parts.first().and_then(|w| match words::upper(w).as_str() {
        "PK" | "PEQ" => Some("PK"),
        "LSQ" | "LSC" | "LS" => Some("LSQ"),
        "HSQ" | "HSC" | "HS" => Some("HSQ"),
        _ => None,
    });
    let nums = if kind.is_some() { &parts[1..] } else { &parts[..] };
    let [freq, gain, q] = nums else { return None };
    Some(PlainFilter {
        kind: kind.unwrap_or("PK"),
        freq: py::number(freq)?,
        gain: py::number(gain)?,
        q: py::number(q)?,
    })
}

/// Why a filter can't be in the app's EQs (a value outside the filter editor's limits), or None. The words follow
/// "a filter " in the list of what an EQ file has that the app leaves out.
pub fn outside_limits(freq: f64, gain: f64, q: f64) -> Option<String> {
    for (value, what, lim) in [(freq, "frequency", EDIT_FREQ), (gain, "gain", EDIT_GAIN), (q, "Q", EDIT_Q)] {
        if !(lim.min <= value && value <= lim.max) {
            let unit = if lim.unit.is_empty() { String::new() } else { format!(" {}", lim.unit) };
            // (" to " after a negative minimum: "-36–35 dB" had the minus sign adjacent to the dash)
            let sep = if lim.min < 0.0 { " to " } else { "–" };
            return Some(format!(
                "with {what} ({}) outside {}{sep}{}{unit}",
                py::format_g(py::round(value, 3)),
                py::format_g(lim.min),
                py::format_g(lim.max)
            ));
        }
    }
    None
}

/// A filter's numbers kept to what matters (a shelf moved to its centre has a long tail of digits): 0.01 Hz, 0.01 dB
/// and Q 0.0001.
fn rounded(kind: &str, freq: f64, gain: f64, q: f64, enabled: bool) -> EqFilter {
    EqFilter { kind: kind.to_owned(), freq: py::round(freq, 2), gain: py::round(gain, 2), q: py::round(q, 4), enabled }
}

/// What an EQ file has that the app leaves out: each reason with its place in the order first seen, and how many
/// times.
// (a map, as Python's dict was: a text can name hundreds of thousands of different reasons, and a walk through a list
// of them for each line made such a text take minutes to read)
#[derive(Default)]
struct LeftOut(HashMap<String, (usize, usize)>);

impl LeftOut {
    fn add(&mut self, what: impl Into<String>, n: usize) {
        let place = self.0.len();
        self.0.entry(what.into()).or_insert((place, 0)).1 += n;
    }

    /// As plain words, in the order first seen: "2 high-pass filters", "a graphic EQ (GraphicEQ)", "… ×3".
    fn words(self) -> Vec<String> {
        let mut said = vec![String::new(); self.0.len()];
        for (what, (place, n)) in self.0 {
            said[place] = if what.ends_with(" filter") {
                let first = what.chars().next().map(|c| words::lower(&c.to_string())).unwrap_or_default();
                let one = if matches!(first.as_str(), "a" | "e" | "i" | "o" | "u") { "an" } else { "a" };
                if n == 1 { format!("{one} {what}") } else { format!("{n} {what}s") }
            } else if n == 1 {
                what
            } else {
                format!("{what} ×{n}")
            };
        }
        said
    }
}

static PEACE: LazyLock<Regex> = LazyLock::new(|| {
    let names = format!("{}|{}|{}", ci("frequencies"), ci("gains"), ci("qualities"));
    Regex::new(&format!(r"(?m)^[{S}]*\[(?:{names})\][{S}]*$")).expect("a valid pattern")
});
static REW: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(&format!(r"{}[{S}]*{}|{}", ci("room"), ci("eq"), ci("filter settings file"))).expect("a valid pattern")
});

/// Channel: or Device: with "all" (or nothing): the lines after it are for every channel or device.
fn for_all(rest: &str) -> bool {
    matches!(words::lower(words::strip(rest)).as_str(), "all" | "")
}

/// An EQ file's or pasted text's EQ, read as Equalizer APO plays it at sample rate fs (the module's rules). Never
/// fails for a line it can't use: it's left out (named) or passed over (a line that isn't Equalizer APO's).
pub fn read(text: &str, fs: f64) -> EqText {
    if PEACE.is_match(text) {
        return read_peace(text);
    }
    let format = if REW.is_match(text) { "Room EQ Wizard" } else { "Equalizer APO" };
    let (mut filters, mut preamp, mut left) = (Vec::new(), None::<f64>, LeftOut::default());
    let (mut every_channel, mut every_device) = (true, true);
    for line in py::splitlines(text) {
        let s = words::strip(line);
        if s.is_empty() || s.starts_with(['#', ';']) || s.starts_with("//") {
            continue;
        }
        let Some((cmd, rest)) = apoline::command(s) else {
            if let Some(f) = plain_line(s) {
                match outside_limits(f.freq, f.gain, f.q) {
                    Some(why) => left.add(format!("a filter {why}"), 1),
                    None => filters.push(rounded(f.kind, f.freq, f.gain, f.q, true)),
                }
            }
            continue;
        };
        match cmd.as_str() {
            "channel" => {
                every_channel = for_all(rest);
                continue;
            }
            "device" => {
                every_device = for_all(rest);
                continue;
            }
            _ => {}
        }
        let left_out = left_out_command(&cmd);
        if cmd != "filter" && cmd != "preamp" && left_out.is_none() {
            // (not one of APO's: REW's header, a note)
            continue;
        }
        if !(every_channel && every_device) {
            left.add("per-channel or per-device filters (Channel:, Device:)", 1);
            continue;
        }
        if cmd == "preamp" {
            if let Some(v) = apoline::db_number(&rest.replace(',', ".")).and_then(apoline::number) {
                // (Python's `(preamp or 0.0) + v`)
                preamp = Some(preamp.filter(|p| *p != 0.0).unwrap_or(0.0) + v);
            }
            continue;
        }
        if let Some(what) = left_out {
            left.add(what, 1);
            continue;
        }
        match filter_line(rest, fs) {
            Ok(FilterLine::Filter(f)) => match outside_limits(f.freq, f.gain, f.q) {
                Some(why) => left.add(format!("a filter {why}"), 1),
                None => filters.push(rounded(&f.kind, f.freq, f.gain, f.q, f.enabled)),
            },
            Ok(FilterLine::Nothing) => {}
            Ok(FilterLine::Other(what)) => left.add(format!("{what} filter"), 1),
            Ok(FilterLine::Bad(why)) => left.add(format!("an unreadable filter line ({why})"), 1),
            // (Gain 1e308 dB, BW Oct 1e300, Q 1e-200: an overflow, a division by 0)
            Err(_) => left.add("an unreadable filter line (a number too large or too small)", 1),
        }
    }
    EqText { filters, preamp: preamp.map(|p| py::round(p, 2)), left_out: left.words(), format: format.to_owned() }
}

/// A number in a Peace preset ("," a decimal point), or None.
fn peace_number(v: Option<&str>) -> Option<f64> {
    v.and_then(|v| apoline::number(&v.replace(',', ".")))
}

/// A speaker's filter number of a Peace key ("frequency12" is 12), written without leading zeros, as Python's int()
/// reads it; None for a key without one. (Python's int() refused a superscript digit, which str.isdigit took, or more
/// than 4300 digits, and the whole preset failed to read; such a key is passed over here.)
fn filter_number(key: &str, name: &str) -> Option<String> {
    let digits = key.strip_prefix(name)?;
    if digits.is_empty() || digits.chars().count() > 4300 {
        return None;
    }
    let mut n = String::with_capacity(digits.len());
    for c in digits.chars() {
        let d = words::digit_value(c)?;
        if !(n.is_empty() && d == 0) {
            n.push(char::from_digit(d, 10)?);
        }
    }
    Some(if n.is_empty() { "0".to_owned() } else { n })
}

/// A Peace preset: [Frequencies] FrequencyN, [Gains] GainN, [Qualities] QualityN, [Filters] FilterN (its type's
/// code, for those that aren't peaking: 14 a low shelf, 15 a high shelf, what Peace writes as LSC and HSC),
/// [General] PreAmp. Numbered sections ([Gains1] …) are Peace's other speakers: filters there with a gain are left
/// out (named).
fn read_peace(text: &str) -> EqText {
    // (each section's keys, and each name's section in a map, as Python's dict was: a walk through the sections for
    // each "[…]" line made a text of many sections take minutes to read. A key line goes to the current section by
    // its place, so a very long name isn't hashed again for each key under it.)
    let mut sections: Vec<HashMap<String, String>> = Vec::new();
    let mut by_name: HashMap<String, usize> = HashMap::new();
    let mut current: Option<usize> = None;
    for line in py::splitlines(text) {
        let s = words::strip(line);
        if s.starts_with('[') && s.ends_with(']') && s.len() >= 2 {
            let name = words::lower(words::strip(&s[1..s.len() - 1]));
            let new = sections.len();
            let at = *by_name.entry(name).or_insert(new);
            if at == new {
                sections.push(HashMap::new());
            }
            current = Some(at);
        } else if let Some(at) = current
            && let Some((k, v)) = s.split_once('=')
        {
            sections[at].insert(words::lower(words::strip(k)), words::strip(v).to_owned());
        }
    }
    let empty = HashMap::new();
    let section = |name: &str| by_name.get(name).map_or(&empty, |&at| &sections[at]);
    let (freqs, gains, qs, kinds) =
        (section("frequencies"), section("gains"), section("qualities"), section("filters"));
    let mut order: Vec<String> = freqs.keys().filter_map(|k| filter_number(k, "frequency")).collect();
    order.sort_by(|a, b| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
    let (mut filters, mut left) = (Vec::new(), LeftOut::default());
    for n in &order {
        let freq = peace_number(freqs.get(&format!("frequency{n}")).map(String::as_str));
        let gain = peace_number(Some(gains.get(&format!("gain{n}")).map_or("0", String::as_str)));
        let q = peace_number(qs.get(&format!("quality{n}")).map(String::as_str));
        let code = kinds.get(&format!("filter{n}"));
        let kind = match code.map(String::as_str) {
            None => "PK",
            Some("14") => "LSQ",
            Some("15") => "HSQ",
            Some(other) => {
                left.add(format!("Peace filter type {other}"), 1);
                continue;
            }
        };
        let (Some(freq), Some(gain), Some(q)) = (freq, gain, q) else {
            left.add("an unreadable filter line (missing number)", 1);
            continue;
        };
        if q <= 0.0 {
            left.add("an unreadable filter line (missing number)", 1);
            continue;
        }
        match outside_limits(freq, gain, q) {
            Some(why) => left.add(format!("a filter {why}"), 1),
            None => filters.push(rounded(kind, freq, gain, q, true)),
        }
    }
    let others = by_name
        .iter()
        .filter(|&(name, &at)| {
            name.strip_prefix("gains").is_some_and(|n| !n.is_empty() && n.chars().all(words::is_digit))
                && sections[at].values().any(|v| peace_number(Some(v)).is_some_and(|g| g != 0.0))
        })
        .count();
    if others > 0 {
        left.add("per-speaker filters (Peace)", others);
    }
    let preamp = section("general").get("preamp").and_then(|p| peace_number(Some(p)));
    EqText { filters, preamp, left_out: left.words(), format: "Peace".to_owned() }
}
