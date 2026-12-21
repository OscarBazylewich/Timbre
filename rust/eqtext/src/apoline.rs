//! Equalizer APO's "Filter:" lines, as Equalizer APO itself reads and plays them (apoline.py, from APO's source:
//! filters\BiQuadFilterFactory.cpp, BiQuadFilter.cpp and BiQuad.cpp, read 2026-10-26). Make an EQ reads EQ files
//! with it (text.rs), and the on/off hotkey's loudness measure plays a profile through it (level.rs).
//!
//! APO's rules: every comma is a decimal point; a frequency written like "8.000" is 8000 Hz (a dot 4th from the end,
//! no exponent: "because of Room EQ Wizard"); PEQ and REW's Modal are peaks; Q, else a width in octaves (not a
//! shelf's), else a slope in dB (a shelf's, S = dB / 12); a shelf with neither has S 0.9 at its centre, LP/HP/BP Q
//! 1/√2, a notch Q 30; "LS"/"HS" with a Q or slope are at their corner, "LSC"/"HSC" at their centre; gain counts for
//! peaks and shelves only.
//!
//! The patterns are apoline.py's, with Python's own classes written out (base's SPACE_CLASS for \s, py::ci for
//! re.IGNORECASE).

use std::f64::consts::{LN_2, PI};
use std::sync::LazyLock;

use base::words::{self, SPACE_CLASS as S};
use regex::Regex;

use crate::py::{self, Arith, LETTER_CI, ci};

/// The kinds of filter APO makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// a peak (PK, PEQ, REW's Modal)
    Pk,
    /// a low shelf (LS, LSC)
    Ls,
    /// a high shelf (HS, HSC)
    Hs,
    /// a low-pass (LP, LPQ)
    Lp,
    /// a high-pass (HP, HPQ)
    Hp,
    /// a band-pass (BP)
    Bp,
    /// a notch (NO)
    No,
    /// an all-pass (AP)
    Ap,
}

impl Kind {
    /// apoline.KINDS: the kind APO makes for a type's word (in capitals).
    fn of_word(word: &str) -> Option<Kind> {
        Some(match word {
            "PK" | "PEQ" | "MODAL" => Kind::Pk,
            "LS" | "LSC" => Kind::Ls,
            "HS" | "HSC" => Kind::Hs,
            "LP" | "LPQ" => Kind::Lp,
            "HP" | "HPQ" => Kind::Hp,
            "BP" => Kind::Bp,
            "NO" => Kind::No,
            "AP" => Kind::Ap,
            _ => return None,
        })
    }

    /// Its code in apoline.py ("PK", "LS"…).
    pub fn code(self) -> &'static str {
        match self {
            Kind::Pk => "PK",
            Kind::Ls => "LS",
            Kind::Hs => "HS",
            Kind::Lp => "LP",
            Kind::Hp => "HP",
            Kind::Bp => "BP",
            Kind::No => "NO",
            Kind::Ap => "AP",
        }
    }

    /// apoline.NAMES: its plain name, as the list of what an EQ file has that the app leaves out says it.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Pk => "peaking",
            Kind::Ls => "low-shelf",
            Kind::Hs => "high-shelf",
            Kind::Lp => "low-pass",
            Kind::Hp => "high-pass",
            Kind::Bp => "band-pass",
            Kind::No => "notch",
            Kind::Ap => "all-pass",
        }
    }

    fn shelf(self) -> bool {
        matches!(self, Kind::Ls | Kind::Hs)
    }
}

/// A filter line as APO reads it (apoline.parse's "b").
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub kind: Kind,
    /// ON (OFF: a peak or shelf switched off)
    pub on: bool,
    /// as written, read as APO reads it
    pub freq: f64,
    /// in dB; 0 for the kinds without one
    pub gain: f64,
    /// a Q, or (by_width) a shelf's steepness S or a width in octaves
    pub value: f64,
    /// value isn't a Q
    pub by_width: bool,
    /// a shelf's frequency is its corner, moved to its centre
    pub corner: bool,
}

/// What a filter line is (apoline.parse's answer).
#[derive(Clone, Debug, PartialEq)]
pub enum Parsed {
    /// a filter APO makes
    Biquad(Line),
    /// REW's empty slot, or a switched-off filter that isn't a peak or shelf: it plays nothing
    Nothing,
    /// a filter APO can't make, in plain words (REW's first-order and Linkwitz filters, a word it doesn't take)
    Other(String),
    /// why the line can't be read
    Bad(&'static str),
}

/// A filter's biquad as APO makes it, divided by a0 (so a0 is 1).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Coefficients {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

fn pattern(p: &str) -> Regex {
    Regex::new(p).expect("a valid pattern")
}

/// A number as APO's patterns take it ([-+0-9.eE]+).
const NUMBER: &str = r"([-+0-9.eE]+)";

static TYPE: LazyLock<Regex> =
    LazyLock::new(|| pattern(&format!(r"^[{S}]*({}|{})[{S}]+({LETTER_CI}+)(\d*)", ci("ON"), ci("OFF"))));
// (the frequency's number may hold no-break spaces, as apoline.py's pattern lets it: read_freq leaves them out)
static FREQ: LazyLock<Regex> = LazyLock::new(|| {
    pattern(&format!(r"[{S}]+{}[{S}]*([-+0-9.eE\x{{A0}}]+)[{S}]*{}[{S}]*{}", ci("Fc"), ci("H"), ci("z")))
});
static GAIN: LazyLock<Regex> =
    LazyLock::new(|| pattern(&format!(r"[{S}]+{}[{S}]*{NUMBER}[{S}]*{}", ci("Gain"), ci("dB"))));
static Q: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r"[{S}]+{}[{S}]*{NUMBER}", ci("Q"))));
static BW: LazyLock<Regex> =
    LazyLock::new(|| pattern(&format!(r"[{S}]+{}[{S}]+{}[{S}]*{NUMBER}", ci("BW"), ci("Oct"))));
// (Python's "$" also before a last "\n": the line break is taken, never part of the rest)
static COMMAND: LazyLock<Regex> =
    LazyLock::new(|| pattern(&format!(r"^[{S}]*([A-Za-z]+)(?:[{S}]*\d+)?[{S}]*:[{S}]*(.*)\n?\z")));
static DB: LazyLock<Regex> = LazyLock::new(|| pattern(&format!(r"^[{S}]*{NUMBER}[{S}]*{}", ci("dB"))));

/// apoline.COMMAND: a whole line of an EQ file read as APO's "Command: rest" ("Filter 1: ON PK …" is "filter" and
/// "ON PK …"; the number after the word left out): the command in small letters, and the rest (spaces before it
/// left out).
pub fn command(line: &str) -> Option<(String, &str)> {
    let m = COMMAND.captures(line)?;
    let rest = m.get(2).map_or("", |r| r.as_str());
    Some((m[1].to_ascii_lowercase(), rest))
}

/// apoline.DB: the number of a value in dB at the start of a rest ("-6.5 dB": a pre-amp, "12dB": a shelf's slope).
pub fn db_number(rest: &str) -> Option<&str> {
    DB.captures(rest).and_then(|m| m.get(1)).map(|n| n.as_str())
}

/// apoline.number: a finite number written as Python's float() reads it, or None.
pub fn number(text: &str) -> Option<f64> {
    py::number(text)
}

/// A frequency as APO reads it (the module's rules), a no-break space left out.
pub fn read_freq(text: &str) -> Option<f64> {
    let s = text.replace('\u{a0}', "");
    let v = number(&s)?;
    let chars: Vec<char> = s.chars().collect();
    let thousands = chars.len() >= 5 && !s.to_lowercase().contains('e') && chars[chars.len() - 4] == '.';
    Some(if thousands { v * 1000.0 } else { v })
}

/// REW's own spellings of what APO can't read, as REW meant them (apoline._REW), or the word as it is.
fn rew_name(word: &str) -> String {
    match word {
        "NOTCH" => "notch",
        "ALL" => "all-pass",
        "IIR" => "IIR",
        "L" => "Linkwitz transform",
        _ => word,
    }
    .to_owned()
}

/// One Filter line's text after the colon ("ON PK Fc 100 Hz Gain 3 dB Q 1"), read as APO reads it (the module's
/// rules).
pub fn parse(params: &str) -> Parsed {
    let p = params.replace(',', ".");
    let Some(m) = TYPE.captures(&p) else {
        return Parsed::Bad("missing ON/OFF or filter type");
    };
    let on = m[1].eq_ignore_ascii_case("ON");
    let word = words::upper(&m[2]);
    let digits = &m[3];
    let after = &p[m.get(0).map_or(0, |all| all.end())..];
    let kind = Kind::of_word(&word);
    if word == "NONE" || (!on && !matches!(kind, Some(Kind::Pk | Kind::Ls | Kind::Hs))) {
        return Parsed::Nothing;
    }
    if let Some(k @ (Kind::Lp | Kind::Hp)) = kind
        && (word == "LP" || word == "HP")
        && digits == "1"
    {
        // (REW's first-order filters: APO plays a second-order one instead)
        return Parsed::Other(format!("first-order {}", k.name()));
    }
    let Some(kind) = kind else {
        return Parsed::Other(rew_name(&word));
    };
    // ("LS12dB": the slope follows the type)
    let rest = format!("{digits}{after}");
    let Some(freq) = FREQ.captures(&rest).and_then(|f| read_freq(&f[1])).filter(|f| *f > 0.0) else {
        return Parsed::Bad("missing frequency (Fc … Hz)");
    };
    let mut gain = 0.0;
    if matches!(kind, Kind::Pk | Kind::Ls | Kind::Hs | Kind::Bp) {
        let found = GAIN.captures(&rest).and_then(|g| number(&g[1]));
        if found.is_none() && kind != Kind::Bp {
            return Parsed::Bad("missing gain (Gain … dB)");
        }
        // (Python's `gain or 0.0`: none, or -0, is 0)
        gain = found.filter(|g| *g != 0.0).unwrap_or(0.0);
    }
    let shelf = kind.shelf();
    let (mut value, mut by_width) = (0.0, false);
    if let Some(q) = Q.captures(&rest).and_then(|q| number(&q[1])) {
        value = q;
    }
    if !shelf && let Some(width) = BW.captures(&rest).and_then(|w| number(&w[1])) {
        (value, by_width) = (width, true);
    }
    if shelf && let Some(slope) = db_number(&rest).and_then(number) {
        (value, by_width) = (slope, true);
    }
    let mut corner = false;
    if value == 0.0 {
        match kind {
            Kind::Pk | Kind::Ap => return Parsed::Bad("missing Q or width"),
            Kind::Lp | Kind::Hp | Kind::Bp => value = 1.0 / 2f64.sqrt(),
            Kind::Ls | Kind::Hs => (value, by_width) = (0.9, true),
            Kind::No => value = 30.0,
        }
    } else if shelf {
        if by_width {
            value /= 12.0;
        }
        corner = !word.ends_with('C');
    }
    if value <= 0.0 {
        return Parsed::Bad("missing Q or width");
    }
    Parsed::Biquad(Line { kind, on, freq, gain, value, by_width, corner })
}

/// A shelf's steepness S (from its Q when it was given one), as APO works it out.
pub fn shelf_s(b: &Line) -> Result<f64, Arith> {
    if b.by_width {
        return Ok(b.value);
    }
    let a = py::pow(10.0, b.gain / 40.0)?;
    py::div(1.0, py::div(py::div(1.0, py::pow(b.value, 2.0)?)? - 2.0, a + py::div(1.0, a)?)? + 1.0)
}

/// The frequency APO makes the filter at: a shelf at its corner moved to its centre by 10^(|gain| / 80 / S)
/// (BiQuadFilter::initialize).
pub fn centre(b: &Line) -> Result<f64, Arith> {
    if !b.corner || !b.kind.shelf() {
        return Ok(b.freq);
    }
    let s = shelf_s(b)?;
    if s <= 0.0 {
        return Ok(b.freq);
    }
    let c = py::pow(10.0, py::div(b.gain.abs() / 80.0, s)?)?;
    if b.kind == Kind::Ls { Ok(b.freq * c) } else { py::div(b.freq, c) }
}

/// APO's biquad for the filter (BiQuad::BiQuad) at sample rate fs; None when it can't be made (its frequency past
/// half the sample rate, or a slope too steep for its gain).
pub fn coefficients(b: &Line, fs: f64) -> Result<Option<Coefficients>, Arith> {
    let (kind, value) = (b.kind, b.value);
    let a = py::pow(10.0, b.gain / if matches!(kind, Kind::Pk | Kind::Ls | Kind::Hs) { 40.0 } else { 20.0 })?;
    let w = py::div(2.0 * PI * centre(b)?, fs)?;
    if !(0.0 < w && w < PI) {
        return Ok(None);
    }
    let (sn, cs) = (w.sin(), w.cos());
    let alpha = if !b.by_width {
        py::div(sn, 2.0 * value)?
    } else if kind.shelf() {
        let inside = (a + py::div(1.0, a)?) * (py::div(1.0, value)? - 1.0) + 2.0;
        if inside <= 0.0 {
            return Ok(None);
        }
        sn / 2.0 * inside.sqrt()
    } else {
        sn * py::sinh(py::div(LN_2 / 2.0 * value * w, sn)?)?
    };
    let beta = 2.0 * a.sqrt() * alpha;
    let [b0, b1, b2, a0, a1, a2] = match kind {
        Kind::Pk => {
            [1.0 + alpha * a, -2.0 * cs, 1.0 - alpha * a, 1.0 + py::div(alpha, a)?, -2.0 * cs, 1.0 - py::div(alpha, a)?]
        }
        Kind::Ls => [
            a * ((a + 1.0) - (a - 1.0) * cs + beta),
            2.0 * a * ((a - 1.0) - (a + 1.0) * cs),
            a * ((a + 1.0) - (a - 1.0) * cs - beta),
            (a + 1.0) + (a - 1.0) * cs + beta,
            -2.0 * ((a - 1.0) + (a + 1.0) * cs),
            (a + 1.0) + (a - 1.0) * cs - beta,
        ],
        Kind::Hs => [
            a * ((a + 1.0) + (a - 1.0) * cs + beta),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * cs),
            a * ((a + 1.0) + (a - 1.0) * cs - beta),
            (a + 1.0) - (a - 1.0) * cs + beta,
            2.0 * ((a - 1.0) - (a + 1.0) * cs),
            (a + 1.0) - (a - 1.0) * cs - beta,
        ],
        Kind::Lp => [(1.0 - cs) / 2.0, 1.0 - cs, (1.0 - cs) / 2.0, 1.0 + alpha, -2.0 * cs, 1.0 - alpha],
        Kind::Hp => [(1.0 + cs) / 2.0, -(1.0 + cs), (1.0 + cs) / 2.0, 1.0 + alpha, -2.0 * cs, 1.0 - alpha],
        Kind::Bp => [alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * cs, 1.0 - alpha],
        Kind::No => [1.0, -2.0 * cs, 1.0, 1.0 + alpha, -2.0 * cs, 1.0 - alpha],
        Kind::Ap => [1.0 - alpha, -2.0 * cs, 1.0 + alpha, 1.0 + alpha, -2.0 * cs, 1.0 - alpha],
    };
    Ok(Some(Coefficients {
        b0: py::div(b0, a0)?,
        b1: py::div(b1, a0)?,
        b2: py::div(b2, a0)?,
        a1: py::div(a1, a0)?,
        a2: py::div(a2, a0)?,
    }))
}

/// The biquad's gain in dB at frequency f (BiQuad::gainAt): -200 or 200 dB where its formula has no logarithm.
pub fn gain_db(c: &Coefficients, f: f64, fs: f64) -> Result<f64, Arith> {
    let Coefficients { b0, b1, b2, a1, a2 } = *c;
    let phi = py::pow(py::div(PI * f, fs)?.sin(), 2.0)?;
    let num =
        py::pow(b0 + b1 + b2, 2.0)? - 4.0 * (b0 * b1 + 4.0 * b0 * b2 + b1 * b2) * phi + 16.0 * b0 * b2 * phi * phi;
    let den = py::pow(1.0 + a1 + a2, 2.0)? - 4.0 * (a1 + 4.0 * a2 + a1 * a2) * phi + 16.0 * a2 * phi * phi;
    if num <= 0.0 || den <= 0.0 {
        return Ok(if num <= 0.0 { -200.0 } else { 200.0 });
    }
    Ok(10.0 * num.log10() - 10.0 * den.log10())
}
