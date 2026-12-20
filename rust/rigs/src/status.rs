//! The rig state the curves carry (rigconv.status, and pipeline.rig_status, which never fails): the measurement's and
//! the target's rigs, and the conversion between them when the target is converted. The graph draws the conversion's
//! uncertainty around a converted target, and the Measurement field's note says the rigs.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};

use base::files;
use base::pyjson::{Dict, Value};
use base::words;
use eqset::py::{str_of, truthy};
use serde::Serialize;
use ts_rs::TS;

use crate::py;
use crate::rigconv::Bands;
use crate::tags::{Rigs, record};

/// What the rig note says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum RigState {
    /// The measurement is on the target's rig.
    Same,
    /// A conversion exists ("applied" says whether Rig change uses it).
    Available,
    /// A rig isn't known (or the measurement's files are of one rig and of none known).
    Unknown,
    /// The measurement's files come from several rigs.
    Mixed,
    /// The rigs differ and the data has no conversion for them.
    NoData,
}

/// The rig state the curves carry. The arrays are on the conversions' own grid (RigData::grid), dB.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct RigStatus {
    pub state: RigState,
    /// Whether the target is converted: Rig change on and a conversion available.
    pub applied: bool,
    /// Rig change's tick.
    pub enabled: bool,
    pub meas_rig: Option<String>,
    pub meas_sure: bool,
    pub target_rig: Option<String>,
    /// How the target's rig was known ("from its name", "from <database>", "unknown").
    pub target_how: String,
    /// "iem" or "headphone": the kind of device the conversion is for.
    pub device: Option<String>,
    /// The database whose own conversion is used.
    pub unit: Option<String>,
    /// Converted by the measurement's own curve.
    pub by_curve: Option<bool>,
    /// The models the conversion was made from, and its error figures by band.
    pub models: Option<i64>,
    pub bands: Option<Bands>,
    /// What is added to the target, how far off that may be, and how far a model's own difference was from it.
    pub conversion: Option<Vec<f64>>,
    pub uncertainty: Option<Vec<f64>>,
    pub mismatch: Option<Vec<f64>>,
    /// The rig the rigs' average goes through, for a pair with too few models of its own.
    pub via: Option<String>,
    /// Why the rigs couldn't be worked out (rig_status only: a fault, which never stops the curves loading).
    pub error: Option<String>,
}

impl RigStatus {
    fn new(enabled: bool, meas_sure: bool, target_rig: Option<String>, target_how: String) -> RigStatus {
        RigStatus {
            state: RigState::Unknown,
            applied: false,
            enabled,
            meas_rig: None,
            meas_sure,
            target_rig,
            target_how,
            device: None,
            unit: None,
            by_curve: None,
            models: None,
            bands: None,
            conversion: None,
            uncertainty: None,
            mismatch: None,
            via: None,
            error: None,
        }
    }

    /// The state when working out the rigs failed: unknown, not converted, with the fault's words.
    pub fn failed(words: String) -> RigStatus {
        RigStatus { error: Some(words), ..RigStatus::new(false, false, None, String::new()) }
    }
}

/// Rig change's tick in Make an EQ's settings ("rig_convert.enabled", on when it isn't there).
pub fn convert_enabled(cfg: &Value) -> bool {
    cfg.get("rig_convert").and_then(Value::as_dict).and_then(|d| d.get("enabled")).is_none_or(truthy)
}

/// Each value once, in the order met (1.7.17's sets of rigs and units).
fn add_new<T: PartialEq>(set: &mut Vec<T>, v: T) {
    if !set.contains(&v) {
        set.push(v);
    }
}

/// The words of a record's part for the kind of device: its text (as Python's str()), "" when empty.
fn part_words(rec: &Dict, key: &str) -> String {
    rec.get(key).filter(|v| truthy(v)).map(str_of).unwrap_or_default()
}

impl Rigs {
    /// The measurement files' curve on the data's grid (curve_of), or None when one can't be read.
    fn measured_curve(&self, measurements: &[PathBuf]) -> Option<Vec<f64>> {
        let texts: Vec<String> = measurements.iter().map(|p| files::read_fr(p).ok()).collect::<Option<_>>()?;
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        self.data().curve_of(&texts)
    }

    /// What the Measurement field's rig note shows, and whether the target is converted: the measurement's database
    /// has a conversion of its own from the target's rig (it knows that database's setup better than the rigs'
    /// average does); else the measurement's rig against the target's, the target converted to the measurement's
    /// rig by the measurement's own curve when the data and the files allow, else by the rigs' average.
    pub fn status(&self, enabled: bool, target: &Path, measurements: &[PathBuf]) -> RigStatus {
        let recorded = self.sources();
        let target_path = target.to_string_lossy();
        let target_name = py::basename(&target_path);
        let trig = self.target_rig(target_name, &recorded);
        let (mut found, mut units) = (Vec::new(), Vec::new());
        let (mut sure, mut hint) = (true, String::new());
        for p in measurements {
            let p = p.to_string_lossy();
            let (name, folder) = (py::basename(&p), py::dirname(&p));
            let rig = self.file_rig(name, Some(Path::new(&folder)), &recorded);
            sure = sure && rig.sure;
            add_new(&mut found, rig.key);
            add_new(&mut units, self.file_unit(name, Some(Path::new(&folder)), &recorded));
            if hint.is_empty() {
                // (no record: the folder, e.g. "downloads\Earphones Archive headphones (5128)")
                let words = match record(&recorded, name) {
                    Some(rec) => format!("{} {}", part_words(rec, "site"), part_words(rec, "sub")),
                    None => String::new(),
                };
                let words = words::strip(&words);
                hint = if words.is_empty() { folder } else { words.to_owned() };
            }
        }
        let mut out = RigStatus::new(enabled, sure, trig.rig.clone(), trig.how.clone());
        let target_rig = trig.rig.as_deref().filter(|r| !r.is_empty());
        let unit = if units.len() == 1 { units[0].clone() } else { None };
        let unit = unit.as_deref().filter(|u| !u.is_empty());
        let own = unit.zip(target_rig).and_then(|(u, t)| self.data().find_unit(u, t));
        if let Some(own) = own
            && found.len() == 1
        {
            let meas_rig = found[0].clone();
            let by_curve = match (meas_rig.as_deref(), target_rig) {
                (Some(m), Some(t))
                    if !m.is_empty() && m != t && self.data().shape_side(&own.device, t, m).is_some() =>
                {
                    let curve = self.measured_curve(measurements);
                    self.data().find_by_curve(&own.device, t, m, curve.as_deref(), unit)
                }
                _ => None,
            };
            out.meas_rig = meas_rig;
            out.state = RigState::Available;
            out.applied = enabled;
            out.device = Some(own.device.clone());
            out.unit = own.name.clone();
            out.by_curve = Some(by_curve.is_some());
            let c = by_curve.unwrap_or(own);
            (out.models, out.bands) = (Some(c.models), Some(c.bands));
            (out.conversion, out.uncertainty, out.mismatch) =
                (Some(c.conversion), Some(c.uncertainty), Some(c.mismatch));
            return out;
        }
        if found.len() != 1 || found.contains(&None) {
            let rigs = found.iter().filter(|r| r.is_some()).count();
            out.state = if rigs > 1 { RigState::Mixed } else { RigState::Unknown };
            return out;
        }
        let meas_rig = found.remove(0).unwrap_or_default();
        out.meas_rig = Some(meas_rig.clone());
        let Some(target_rig) = target_rig else {
            out.state = RigState::Unknown;
            return out;
        };
        if meas_rig == target_rig {
            out.state = RigState::Same;
            return out;
        }
        let device = self.data().device_kind(Some(&meas_rig), Some(target_rig), target_name, &hint);
        let by_curve = if self.data().shape_side(&device, target_rig, &meas_rig).is_some() {
            let curve = self.measured_curve(measurements);
            self.data().find_by_curve(&device, target_rig, &meas_rig, curve.as_deref(), unit)
        } else {
            None
        };
        let by_curve_found = by_curve.is_some();
        let conversion = by_curve.or_else(|| self.data().find(&device, target_rig, &meas_rig));
        out.device = Some(device);
        let Some(c) = conversion else {
            out.state = RigState::NoData;
            return out;
        };
        out.state = RigState::Available;
        out.applied = enabled;
        out.by_curve = Some(by_curve_found);
        (out.models, out.bands, out.via) = (Some(c.models), Some(c.bands), c.via);
        (out.conversion, out.uncertainty, out.mismatch) = (Some(c.conversion), Some(c.uncertainty), Some(c.mismatch));
        out
    }

    /// status, never failing: a fault while the rigs are worked out mustn't stop the curves loading (the state is
    /// then unknown, with the fault's words).
    pub fn rig_status(&self, enabled: bool, target: &Path, measurements: &[PathBuf]) -> RigStatus {
        catch_unwind(AssertUnwindSafe(|| self.status(enabled, target, measurements))).unwrap_or_else(|fault| {
            let words = fault
                .downcast_ref::<&str>()
                .map(|w| (*w).to_owned())
                .or_else(|| fault.downcast_ref::<String>().cloned())
                .unwrap_or_default();
            RigStatus::failed(words)
        })
    }
}
