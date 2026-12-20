//! Converting a target to the measurement's rig (app\eq\rigconv.py).
//!
//! A target is made for one kind of ear simulator (B&K 5128, 711-type coupler, GRAS 43AG, HMS); a measurement from
//! another rig differs from it in a systematic way, mostly above ~2 kHz, so EQing it to that target would also
//! "correct" the difference between the rigs. data\rigdata.json (app\eq\rigdata.json byte for byte; its pairs made by
//! tools\build_rig_conversions.py from models measured on both rigs in the online databases) holds, per pair of rigs
//! and kind of device, the average difference, a conversion by the measurement's own curve ("shape": the difference
//! that models with such a curve had, which is closer than the average) and how well each predicts a device it
//! wasn't made from (the uncertainty); and databases' own conversions ("units": a database knows its setup, a clone
//! of a rig or a fixture none of the four, better than the rigs' average does). Every array is on the data's grid of
//! 480 frequencies (20 Hz to 20.2 kHz), in dB.
//!
//! When the measurement and the target come from different rigs and there's data for that pair, the target is
//! converted to the measurement's rig (status.rs): the target's text gets the difference added (convert_text), so
//! every EQ method, the graph and the scores use the converted target.

use std::sync::{Arc, LazyLock, OnceLock};

use base::pyjson::{self, Value};
use eqtext::py::{ci, float, format_g, pow, round, splitlines};
use indexmap::IndexMap;
use regex::Regex;
use serde::Serialize;
use ts_rs::TS;

use crate::py::{self, SPACE, WORD};

/// rigdata.json as the app ships it.
pub const SHIPPED: &str = include_str!("../data/rigdata.json");

/// Where two curves are set level, as rigdata.json's align_hz (Hz).
pub const ALIGN_HZ: (f64, f64) = (300.0, 1000.0);

/// The first line of a converted target's text.
pub const CONVERTED: &str = "* AutoEQ Studio changed this target for the rig of the measurement";

/// A conversion's error figures by band ("1000-3000": [without converting, after converting], dB on models it wasn't
/// made from).
pub type Bands = IndexMap<String, Vec<f64>>;

/// The bands a conversion's typical error is worked out over (1 to 10 kHz).
const ERROR_BANDS: [&str; 3] = ["1000-3000", "3000-6000", "6000-10000"];

/// A conversion's typical error from its bands, dB: after converting (`after`), or without it. None without the
/// bands it needs: such a conversion can't be judged or ranked, so it isn't used.
pub fn error_of(bands: Option<&Bands>, after: bool) -> Option<f64> {
    let bands = bands?;
    let at = usize::from(after);
    let mut squares = Vec::new();
    for key in ERROR_BANDS {
        if let Some(b) = bands.get(key) {
            squares.push(pow(*b.get(at)?, 2.0).ok()?);
        }
    }
    if squares.is_empty() {
        return None;
    }
    // (NumPy's mean of up to three values: added one after the other)
    Some((squares.iter().fold(-0.0, |sum, x| sum + x) / squares.len() as f64).sqrt())
}

/// A conversion by the measurement's own curve, for a measurement on one side of a pair: the difference is
/// `md + ((smoothed curve - mx) @ p) @ q`, plus a database's own part (`own`).
#[derive(Clone, Debug, PartialEq)]
pub struct Side {
    pub mx: Vec<f64>,
    pub md: Vec<f64>,
    /// 480 rows of k values, and k rows of 480 values.
    pub p: Vec<Vec<f64>>,
    pub q: Vec<Vec<f64>>,
    /// {database's unit key: its own part}.
    pub own: IndexMap<String, Vec<f64>>,
    pub models: i64,
    pub bands: Bands,
    pub uncertainty: Vec<f64>,
}

impl Side {
    /// Whether its arrays fit together (the curve's length n: mx, md n long; p n × k; q k × n).
    fn fits(&self) -> bool {
        let n = self.mx.len();
        let k = self.q.len();
        self.md.len() == n
            && self.p.len() == n
            && self.p.iter().all(|row| row.len() == k)
            && self.q.iter().all(|row| row.len() == n)
    }
}

/// The conversion between two rigs for a kind of device ("iem" or "headphone"): what to add to a curve made for
/// `from` to have it for `to`.
#[derive(Clone, Debug, PartialEq)]
pub struct Pair {
    pub device: String,
    pub from: String,
    pub to: String,
    /// The models measured on both rigs that it was made from.
    pub models: i64,
    pub conversion: Vec<f64>,
    pub uncertainty: Vec<f64>,
    /// How far a model's own difference was from the average (dB).
    pub mismatch: Vec<f64>,
    pub bands: Bands,
    /// The rig it goes through, for a pair with too few models of its own.
    pub via: Option<String>,
    /// Whether it has conversions by the curve (1.7.17's `p.get("shape")`).
    pub shaped: bool,
    /// The conversion by the curve for a measurement on the `to` side, and on the `from` side.
    pub shape_to: Option<Side>,
    pub shape_from: Option<Side>,
}

/// A database's own conversion from rig `from` to its measurements.
#[derive(Clone, Debug, PartialEq)]
pub struct Unit {
    /// The rig map's unit key.
    pub unit: String,
    pub name: String,
    pub device: String,
    pub from: String,
    /// The rig its measurements are on (None: none of the four, or not known).
    pub rig: Option<String>,
    pub models: i64,
    pub conversion: Vec<f64>,
    pub uncertainty: Vec<f64>,
    pub mismatch: Vec<f64>,
    pub bands: Bands,
}

/// A database's test of its own conversion (units_tested): what the same-rig spread is worked out from.
#[derive(Clone, Debug, PartialEq)]
struct Tested {
    device: Option<String>,
    rig: Option<String>,
    from: Option<String>,
    via: bool,
    /// error_1k_10k's first figure.
    error: Option<f64>,
}

/// A conversion as find, find_by_curve and find_unit give it.
#[derive(Clone, Debug, PartialEq)]
pub struct Conversion {
    pub device: String,
    pub from: Option<String>,
    pub to: Option<String>,
    pub models: i64,
    pub bands: Bands,
    pub conversion: Vec<f64>,
    pub uncertainty: Vec<f64>,
    pub mismatch: Vec<f64>,
    pub via: Option<String>,
    /// Made for one measurement from its own curve.
    pub by_curve: bool,
    /// A database's own conversion: the database's name and the rig of its measurements.
    pub name: Option<String>,
    pub rig: Option<String>,
}

/// How a measurement relates to a target's rig (expected_rig_error).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum How {
    /// On the target's rig.
    Same,
    /// Its database's own conversion.
    Own,
    /// The rigs' average (or the conversion by the curve).
    Rigs,
    /// On another rig, with no data for the pair.
    NoData,
    /// Its rig isn't known.
    Unknown,
}

/// How close a measurement can get to a target's rig, for ranking measurements and marking them in the search list:
/// the typical error left after converting (without converting, when Rig change is off), what the rig adds on top of
/// the usual spread of units and seatings, and the models the conversion was made from (errors 1 to 10 kHz, dB).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
pub struct Expected {
    pub how: How,
    pub error: Option<f64>,
    pub rig_part: Option<f64>,
    pub models: Option<i64>,
    pub enabled: Option<bool>,
}

/// A database's own conversion as the search list marks it: from which rig, for which kind of device, from how many
/// models, and its typical error after and before converting (dB, one decimal).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct UnitConv {
    pub from: String,
    pub device: String,
    pub models: i64,
    pub error: f64,
    pub before: f64,
}

/// rigdata.json read: the conversions the app uses.
#[derive(Debug)]
pub struct RigData {
    grid: Vec<f64>,
    /// log10 of the grid (convert_text and on_grid interpolate on it).
    grid_log10: Vec<f64>,
    pairs: Vec<Pair>,
    units: Vec<Unit>,
    tested: Vec<Tested>,
    /// same_rig_spread's figures for IEMs and headphones, worked out once.
    spread: OnceLock<[f64; 2]>,
}

fn floats(v: Option<&Value>) -> Option<Vec<f64>> {
    v?.as_list()?.iter().map(Value::as_f64).collect()
}

fn text(v: Option<&Value>) -> Option<String> {
    v?.as_str().map(str::to_owned)
}

/// A conversion's bands (a band that isn't a list of numbers is left out: no figure is read from it).
fn bands_of(v: Option<&Value>) -> Option<Bands> {
    Some(v?.as_dict()?.iter().filter_map(|(k, b)| Some((k.clone(), floats(Some(b))?))).collect())
}

fn side_of(v: Option<&Value>) -> Option<Side> {
    let d = v?.as_dict()?;
    let rows = |k: &str| -> Option<Vec<Vec<f64>>> { d.get(k)?.as_list()?.iter().map(|r| floats(Some(r))).collect() };
    let own = match d.get("own") {
        None | Some(Value::Null) => IndexMap::new(),
        Some(o) => o.as_dict()?.iter().map(|(k, x)| Some((k.clone(), floats(Some(x))?))).collect::<Option<_>>()?,
    };
    let side = Side {
        mx: floats(d.get("mx"))?,
        md: floats(d.get("md"))?,
        p: rows("p")?,
        q: rows("q")?,
        own,
        models: d.get("models")?.as_i64()?,
        bands: bands_of(d.get("bands"))?,
        uncertainty: floats(d.get("uncertainty"))?,
    };
    side.fits().then_some(side)
}

/// Whether a conversion of the data has the error figures it needs (one without isn't used, as 1.7.17 left it out).
fn judged(c: &Value) -> bool {
    error_of(bands_of(c.get("bands")).as_ref(), true).is_some()
}

fn pair_of(c: &Value) -> Option<Pair> {
    let shape = c.get("shape");
    Some(Pair {
        device: text(c.get("device"))?,
        from: text(c.get("from"))?,
        to: text(c.get("to"))?,
        models: c.get("models")?.as_i64()?,
        conversion: floats(c.get("conversion"))?,
        uncertainty: floats(c.get("uncertainty"))?,
        mismatch: floats(c.get("mismatch"))?,
        bands: bands_of(c.get("bands"))?,
        via: text(c.get("via")),
        shaped: shape.is_some_and(eqset::py::truthy),
        shape_to: side_of(shape.and_then(|s| s.get("to"))),
        shape_from: side_of(shape.and_then(|s| s.get("from"))),
    })
}

fn unit_of(c: &Value) -> Option<Unit> {
    Some(Unit {
        unit: text(c.get("unit"))?,
        name: text(c.get("name"))?,
        device: text(c.get("device"))?,
        from: text(c.get("from"))?,
        rig: text(c.get("rig")),
        models: c.get("models")?.as_i64()?,
        conversion: floats(c.get("conversion"))?,
        uncertainty: floats(c.get("uncertainty"))?,
        mismatch: floats(c.get("mismatch"))?,
        bands: bands_of(c.get("bands"))?,
    })
}

fn tested_of(u: &Value) -> Tested {
    Tested {
        device: text(u.get("device")),
        rig: text(u.get("rig")),
        from: text(u.get("from")),
        via: u.get("via").is_some_and(eqset::py::truthy),
        error: u.get("error_1k_10k").and_then(Value::as_list).and_then(|l| l.first()).and_then(Value::as_f64),
    }
}

/// `^\s*([0-9.]+(?:e[+-]?\d+)?)[\s,;]+(-?[0-9.]+(?:e[+-]?\d+)?)` (ignoring case): a frequency and a dB value at a
/// line's start (no sign on the frequency).
static NUMBERS: LazyLock<Regex> = LazyLock::new(|| {
    let e = ci("e");
    Regex::new(&format!(r"^[{SPACE}]*([0-9.]+(?:{e}[+-]?\d+)?)[{SPACE},;]+(-?[0-9.]+(?:{e}[+-]?\d+)?)"))
        .expect("a frequency and a value")
});

/// `\biem\b|in-?ear|\bie\b|harman ie|earphone|\b711\b` (ignoring case): words that say IEM.
static IEM: LazyLock<Regex> = LazyLock::new(|| {
    let (b, e) = (format!("(?:^|[^{WORD}])"), format!("(?:$|[^{WORD}])"));
    Regex::new(&format!(
        "{b}{iem}{e}|{in_}-?{ear}|{b}{ie}{e}|{harman} {ie}|{earphone}|{b}711{e}",
        iem = ci("iem"),
        in_ = ci("in"),
        ear = ci("ear"),
        ie = ci("ie"),
        harman = ci("harman"),
        earphone = ci("earphone"),
    ))
    .expect("the IEM words")
});

/// `over-?ear|\boe\b|headphone|on-?ear` (ignoring case): words that say headphone.
static HEADPHONE: LazyLock<Regex> = LazyLock::new(|| {
    let (b, e) = (format!("(?:^|[^{WORD}])"), format!("(?:$|[^{WORD}])"));
    Regex::new(&format!(
        "{over}-?{ear}|{b}{oe}{e}|{headphone}|{on}-?{ear}",
        over = ci("over"),
        ear = ci("ear"),
        oe = ci("oe"),
        headphone = ci("headphone"),
        on = ci("on"),
    ))
    .expect("the headphone words")
});

/// The median of some numbers (NumPy's: the middle one, or the two middle ones' mean).
fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 }
}

impl RigData {
    /// The conversions the app ships, read once.
    pub fn shipped() -> Arc<RigData> {
        static DATA: OnceLock<Arc<RigData>> = OnceLock::new();
        DATA.get_or_init(|| Arc::new(RigData::from_text(SHIPPED))).clone()
    }

    /// The conversions of rigdata.json's text; a text that can't be read gives none (a grid of 20 Hz and 20 kHz),
    /// as 1.7.17 read a broken file.
    pub fn from_text(text: &str) -> RigData {
        match pyjson::loads(text) {
            Ok(v) => RigData::from_value(&v),
            Err(_) => RigData::empty(),
        }
    }

    fn empty() -> RigData {
        RigData::new(vec![20.0, 20000.0], Vec::new(), Vec::new(), Vec::new())
    }

    fn new(grid: Vec<f64>, pairs: Vec<Pair>, units: Vec<Unit>, tested: Vec<Tested>) -> RigData {
        let grid_log10 = grid.iter().map(|f| f.log10()).collect();
        RigData { grid, grid_log10, pairs, units, tested, spread: OnceLock::new() }
    }

    /// The conversions of rigdata.json's value. A conversion without its error figures isn't used (working out its
    /// error stopped 1.7.17's start); one whose parts aren't all there isn't either.
    pub fn from_value(v: &Value) -> RigData {
        let Some(grid) = floats(v.get("grid")) else { return RigData::empty() };
        let list = |k: &str| v.get(k).and_then(Value::as_list).map(Vec::as_slice).unwrap_or_default();
        let pairs = list("pairs").iter().filter(|c| judged(c)).filter_map(pair_of).collect();
        let units = list("units").iter().filter(|c| judged(c)).filter_map(unit_of).collect();
        let tested = list("units_tested").iter().map(tested_of).collect();
        RigData::new(grid, pairs, units, tested)
    }

    /// The data's grid (Hz): every conversion's frequencies.
    pub fn grid(&self) -> &[f64] {
        &self.grid
    }

    pub fn pairs(&self) -> &[Pair] {
        &self.pairs
    }

    pub fn units(&self) -> &[Unit] {
        &self.units
    }

    /// The conversion from rig `frm` to rig `to` (what to add to a curve measured or made for `frm`) for a kind of
    /// device, with its uncertainty; a pair stored the other way round is taken away.
    pub fn find(&self, device: &str, frm: &str, to: &str) -> Option<Conversion> {
        for p in &self.pairs {
            if p.device != device {
                continue;
            }
            let sign = if (p.from.as_str(), p.to.as_str()) == (frm, to) {
                1.0
            } else if (p.from.as_str(), p.to.as_str()) == (to, frm) {
                -1.0
            } else {
                continue;
            };
            return Some(Conversion {
                device: device.to_owned(),
                from: Some(frm.to_owned()),
                to: Some(to.to_owned()),
                models: p.models,
                bands: p.bands.clone(),
                conversion: p.conversion.iter().map(|x| sign * x).collect(),
                uncertainty: p.uncertainty.clone(),
                mismatch: p.mismatch.clone(),
                via: p.via.clone(),
                by_curve: false,
                name: None,
                rig: None,
            });
        }
        None
    }

    /// The pair and side of a conversion by the curve for a target of rig `frm` and a measurement of rig `to`, with
    /// its sign (+1 on the pair's "to" side, -1 on its "from" side: taken away); None when the data has none for them.
    pub fn shape_side(&self, device: &str, frm: &str, to: &str) -> Option<(&Pair, &Side, f64)> {
        for p in &self.pairs {
            if p.device != device || !p.shaped {
                continue;
            }
            let ends = (p.from.as_str(), p.to.as_str());
            for (side, sign, key) in [(&p.shape_to, 1.0, (frm, to)), (&p.shape_from, -1.0, (to, frm))] {
                if let Some(s) = side
                    && ends == key
                    && error_of(Some(&s.bands), true).is_some()
                {
                    return Some((p, s, sign));
                }
            }
        }
        None
    }

    /// A curve on the data's grid averaged over a third of an octave around each frequency; None when it isn't on
    /// the grid.
    pub fn smooth(&self, curve: &[f64]) -> Option<Vec<f64>> {
        let grid = &self.grid;
        if curve.len() != grid.len() {
            return None;
        }
        let (down, up) = (2f64.powf(-1.0 / 6.0), 2f64.powf(1.0 / 6.0));
        let mut total = Vec::with_capacity(curve.len() + 1);
        total.push(0.0);
        for x in curve {
            total.push(total[total.len() - 1] + x);
        }
        Some(
            grid.iter()
                .map(|g| {
                    let lo = grid.partition_point(|v| *v < g * down);
                    let hi = grid.partition_point(|v| *v <= g * up);
                    (total[hi] - total[lo]) / (hi.saturating_sub(lo).max(1)) as f64
                })
                .collect(),
        )
    }

    /// find's conversion made for one measurement from its own curve (curve_of's), with its database's own part
    /// when the data has one for `unit`. None when the data has no such conversion for the rigs, or no curve.
    pub fn find_by_curve(
        &self,
        device: &str,
        frm: &str,
        to: &str,
        curve: Option<&[f64]>,
        unit: Option<&str>,
    ) -> Option<Conversion> {
        let (p, side, sign) = self.shape_side(device, frm, to)?;
        let curve = curve?;
        if curve.len() != side.mx.len() {
            return None;
        }
        let smoothed = self.smooth(curve)?;
        let k = side.q.len();
        let mut weights = vec![0.0; k];
        for ((s, mx), row) in smoothed.iter().zip(&side.mx).zip(&side.p) {
            let d = s - mx;
            for (w, pv) in weights.iter_mut().zip(row) {
                *w += d * pv;
            }
        }
        let mut diff: Vec<f64> = (0..side.md.len())
            .map(|i| side.md[i] + weights.iter().zip(&side.q).map(|(w, row)| w * row[i]).fold(0.0, |a, b| a + b))
            .collect();
        if let Some(own) = unit.and_then(|u| side.own.get(u)).filter(|own| own.len() == diff.len()) {
            for (d, o) in diff.iter_mut().zip(own) {
                *d += o;
            }
        }
        Some(Conversion {
            device: device.to_owned(),
            from: Some(frm.to_owned()),
            to: Some(to.to_owned()),
            models: side.models,
            bands: side.bands.clone(),
            conversion: diff.iter().map(|d| sign * d).collect(),
            uncertainty: side.uncertainty.clone(),
            mismatch: p.mismatch.clone(),
            via: None,
            by_curve: true,
            name: None,
            rig: None,
        })
    }

    /// The files' curves averaged on the data's grid, level 0 from 300 Hz to 1 kHz; None when a file has no curve
    /// from 40 Hz to 15 kHz (the conversion by the curve needs the whole of it), and when a number on a line can't
    /// be read (1.7.17 raised an error there, which its only caller took as no curve).
    pub fn curve_of(&self, texts: &[&str]) -> Option<Vec<f64>> {
        let grid = &self.grid;
        let log_grid: Vec<f64> = grid.iter().map(|g| g.ln()).collect();
        let mut curves: Vec<Vec<f64>> = Vec::new();
        for text in texts {
            let mut points = Vec::new();
            for line in splitlines(text) {
                if let Some(c) = NUMBERS.captures(line) {
                    let (f, v) = (float(c.get(1)?.as_str())?, float(c.get(2)?.as_str())?);
                    if f > 0.0 && v.is_finite() {
                        points.push((f, v));
                    }
                }
            }
            let low = points.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
            let high = points.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
            if points.len() < 20 || low > 40.0 || high < 15000.0 {
                return None;
            }
            // (in rising frequency; two of one frequency keep their order, where NumPy's sort may not)
            points.sort_by(|a, b| a.0.total_cmp(&b.0));
            let xp: Vec<f64> = points.iter().map(|p| p.0.ln()).collect();
            let fp: Vec<f64> = points.iter().map(|p| p.1).collect();
            curves.push(log_grid.iter().map(|&x| py::interp(x, &xp, &fp)).collect());
        }
        if curves.is_empty() {
            return None;
        }
        let mean: Vec<f64> =
            (0..grid.len()).map(|i| curves.iter().fold(0.0, |sum, c| sum + c[i]) / curves.len() as f64).collect();
        let band: Vec<f64> =
            grid.iter().zip(&mean).filter(|(g, _)| **g >= ALIGN_HZ.0 && **g <= ALIGN_HZ.1).map(|(_, m)| *m).collect();
        let level = py::np_sum(&band) / band.len() as f64;
        Some(mean.iter().map(|m| m - level).collect())
    }

    /// A database's own conversion from rig `frm` to its measurements.
    pub fn find_unit(&self, unit: &str, frm: &str) -> Option<Conversion> {
        let u = self.units.iter().find(|u| u.unit == unit && u.from == frm)?;
        Some(Conversion {
            device: u.device.clone(),
            from: None,
            to: None,
            models: u.models,
            bands: u.bands.clone(),
            conversion: u.conversion.clone(),
            uncertainty: u.uncertainty.clone(),
            mismatch: u.mismatch.clone(),
            via: None,
            by_curve: false,
            name: Some(u.name.clone()),
            rig: u.rig.clone(),
        })
    }

    /// The kinds of device the data has a conversion for between these two rigs (either way round).
    pub fn devices_for(&self, frm: Option<&str>, to: Option<&str>) -> Vec<String> {
        let (Some(frm), Some(to)) = (frm, to) else { return Vec::new() };
        self.pairs
            .iter()
            .filter(|p| (p.from == frm && p.to == to) || (p.from == to && p.to == frm))
            .map(|p| p.device.clone())
            .collect()
    }

    /// "iem" or "headphone": from the rigs (a 711 coupler only takes IEMs, a 43AG is for headphones), the target's
    /// and measurement's names or sources, else whichever the data has for this pair (IEMs if both).
    pub fn device_kind(
        &self,
        meas_rig: Option<&str>,
        target_rig: Option<&str>,
        target_name: &str,
        meas_hint: &str,
    ) -> String {
        if meas_rig == Some("711")
            || (meas_rig != Some("43AG") && target_rig == Some("711") && !HEADPHONE.is_match(target_name))
        {
            return "iem".to_owned();
        }
        if meas_rig == Some("43AG") {
            return "headphone".to_owned();
        }
        for words in [target_name, meas_hint] {
            if HEADPHONE.is_match(words) {
                return "headphone".to_owned();
            }
            if IEM.is_match(words) {
                return "iem".to_owned();
            }
        }
        if target_rig == Some("43AG") {
            return "headphone".to_owned();
        }
        let have = self.devices_for(meas_rig, target_rig);
        if have.len() == 1 { have[0].clone() } else { "iem".to_owned() }
    }

    /// How far a database's measurements of a model are from the reference sources' on the same rig (units and
    /// seating; the median over databases, dB): what a measurement from the target's own rig is off by anyway.
    pub fn same_rig_spread(&self, device: &str) -> f64 {
        let [iem, headphone] = *self.spread.get_or_init(|| {
            let one = |dev: &str, default: f64| {
                let v: Vec<f64> = self
                    .tested
                    .iter()
                    .filter(|u| u.device.as_deref() == Some(dev) && u.rig == u.from && !u.via)
                    .filter_map(|u| u.error)
                    .collect();
                if v.is_empty() { default } else { median(v) }
            };
            [one("iem", 1.9), one("headphone", 2.3)]
        });
        match device {
            "iem" => iem,
            "headphone" => headphone,
            _ => 2.0,
        }
    }

    /// How a measurement relates to a target's rig: "same", "own" (its database's own conversion), "rigs" (the rigs'
    /// average, or the conversion by the curve where the data has one: status converts by the curve when it can),
    /// "nodata" or "unknown"; with the error figures of the conversion it would get.
    pub fn expected_rig_error(
        &self,
        device: &str,
        target_rig: Option<&str>,
        meas_rig: Option<&str>,
        unit: Option<&str>,
        enabled: bool,
    ) -> Expected {
        fn known(r: Option<&str>) -> Option<&str> {
            r.filter(|r| !r.is_empty())
        }
        let (target, meas) = (known(target_rig), known(meas_rig));
        let own = match (known(unit), target) {
            (Some(u), Some(t)) => self.find_unit(u, t),
            _ => None,
        };
        // (the side's figures, for the pair's kind of device)
        let by_curve = match (meas, target) {
            (Some(m), Some(t)) if m != t => {
                let dev = own.as_ref().map(|o| o.device.as_str()).filter(|d| !d.is_empty()).unwrap_or(device);
                self.shape_side(dev, t, m).map(|(p, s, _)| (p.device.clone(), s.bands.clone(), s.models))
            }
            _ => None,
        };
        let (how, bands, models, dev) = if let Some(o) = &own {
            match &by_curve {
                Some((d, b, m)) => (How::Own, b.clone(), *m, d.clone()),
                None => (How::Own, o.bands.clone(), o.models, o.device.clone()),
            }
        } else if meas.is_some() && meas == target {
            return Expected { how: How::Same, error: None, rig_part: None, models: None, enabled: None };
        } else if meas.is_none() {
            return Expected { how: How::Unknown, error: None, rig_part: None, models: None, enabled: None };
        } else {
            match (&by_curve, target, meas) {
                (Some((d, b, m)), _, _) => (How::Rigs, b.clone(), *m, d.clone()),
                (None, Some(t), Some(m)) => match self.find(device, t, m) {
                    Some(c) => (How::Rigs, c.bands, c.models, c.device),
                    None => {
                        return Expected { how: How::NoData, error: None, rig_part: None, models: None, enabled: None };
                    }
                },
                _ => return Expected { how: How::NoData, error: None, rig_part: None, models: None, enabled: None },
            }
        };
        let error = error_of(Some(&bands), enabled);
        let spread = self.same_rig_spread(if dev.is_empty() { device } else { &dev });
        let rig_part = error.map(|e| {
            let left = e * e - spread * spread;
            (if left > 0.0 { left } else { 0.0 }).sqrt()
        });
        Expected { how, error, rig_part, models: Some(models), enabled: Some(enabled) }
    }

    /// {a database as the page names it (its name, or "AutoEq (GitHub)|<source> · <form>"): its own conversions},
    /// for the search list's marks.
    pub fn page_units(&self) -> IndexMap<String, Vec<UnitConv>> {
        let mut out: IndexMap<String, Vec<UnitConv>> = IndexMap::new();
        for u in &self.units {
            let name = match u.unit.strip_prefix("autoeq|") {
                Some(rest) => {
                    let (src, form) = rest.split_once('|').unwrap_or((rest, ""));
                    format!("AutoEq (GitHub)|{src} · {form}")
                }
                None => u.name.clone(),
            };
            let figure = |after| error_of(Some(&u.bands), after).map_or(f64::NAN, |e| round(e, 1));
            out.entry(name).or_default().push(UnitConv {
                from: u.from.clone(),
                device: u.device.clone(),
                models: u.models,
                error: figure(true),
                before: figure(false),
            });
        }
        out
    }

    /// The target file's text with the conversion added to every frequency/dB line (interpolated on a log scale;
    /// beyond the data's 20 Hz to 20 kHz, its end values), under a "*" line that says so; lines that aren't a
    /// frequency above 0 and a value are left out.
    pub fn convert_text(&self, text: &str, conversion: &[f64]) -> String {
        let mut out = vec![CONVERTED.to_owned()];
        for line in splitlines(text) {
            let mut parts = base::words::strip(line).split(|c: char| base::words::is_space(c) || c == ',');
            let (Some(f), Some(v)) = (parts.next().and_then(float), parts.find(|p| !p.is_empty()).and_then(float))
            else {
                continue;
            };
            if f <= 0.0 {
                continue;
            }
            let added = py::interp(f.log10(), &self.grid_log10, conversion);
            out.push(format!("{}\t{}", format_g(f), py::fixed3(v + added)));
        }
        out.join("\n") + "\n"
    }

    /// Values on the data's grid, on another frequency grid (the curves').
    pub fn on_grid(&self, values: &[f64], f: &[f64]) -> Vec<f64> {
        f.iter().map(|x| py::interp(x.log10(), &self.grid_log10, values)).collect()
    }
}
