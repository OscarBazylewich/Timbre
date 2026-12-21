//! An average of some of the last comparison's measurements (compare.py's average and service.py's compare_average):
//! two or more on one known rig, each levelled (the curves' own levelling, then 200 Hz to 2 kHz), averaged in dB with
//! the same weight for each (a source with ten seatings counts once, as one with two), saved as a new measurement
//! "<name> (average of N, <rig>).txt" under a header of "*" lines that names them, with the record of what it is made
//! of (so its rig is known).

use base::files;
use base::pyjson::{Dict, Value};
use base::words;
use store::StoreError;
use store::inputs::{Added, Inputs, Kind};
use store::sources::Sources;

use crate::rank::{Compare, lock};
use crate::score::name_of;

/// An average asked for with no measurements named.
pub const SELECT_TO_AVERAGE: &str = "Select measurements to average";
/// Fewer than 2 of the last comparison's measurements named.
pub const AT_LEAST_2: &str = "Select at least 2 measurements";
/// Measurements of several rigs, or of no known rig.
pub const SAME_RIG_ONLY: &str = "Only measurements from the same known rig can be averaged";
/// The name an average gets when none is given.
pub const DEFAULT_NAME: &str = "Average";

/// An average made: its file's name and text, its rig, and what it is made of ("<name> (<source>)" each).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Average {
    pub file_name: String,
    pub text: String,
    pub rig: String,
    pub of: Vec<String>,
}

/// format(x, ".Nf") as Python writes it ("nan", "inf" and "-inf" for what isn't a number).
fn fixed(x: f64, places: usize) -> String {
    if x.is_nan() {
        "nan".to_owned()
    } else if x.is_infinite() {
        if x > 0.0 { "inf" } else { "-inf" }.to_owned()
    } else {
        format!("{x:.places$}")
    }
}

impl Average {
    /// The record of where the file came from, under the name it was saved as (sources.json).
    pub fn record(&self, saved_as: &str) -> Dict {
        let mut d = Dict::new();
        d.insert("name".to_owned(), Value::from(saved_as));
        d.insert("site".to_owned(), Value::from("average"));
        d.insert("rig".to_owned(), Value::from(self.rig.as_str()));
        d.insert("of".to_owned(), Value::List(self.of.iter().map(|o| Value::from(o.as_str())).collect()));
        d
    }

    /// The average saved into Measurements (a different file of its name is kept: this one becomes "… (2)"), with its
    /// record. Its name, and whether it is new (an Undo removes only a new file).
    pub fn save(&self, inputs: &Inputs, sources: &Sources) -> Result<Added, StoreError> {
        let there = inputs.names(Kind::Measurement).unwrap_or_default();
        let names = inputs.add_files(Kind::Measurement, &[(self.file_name.clone(), self.text.clone())])?;
        let name = names.first().cloned().unwrap_or_default();
        sources.record(std::slice::from_ref(&name), &self.record(&name));
        let created = if there.contains(&name) { Vec::new() } else { vec![name.clone()] };
        Ok(Added { names: vec![name], created })
    }
}

impl Compare {
    /// The average of these measurements of the last comparison (by their hashes), named `name` ("Average" when
    /// none or blank). `keys` None: none were named.
    pub fn average(&self, keys: Option<&[String]>, name: Option<&str>) -> Result<Average, String> {
        let keys = keys.ok_or_else(|| SELECT_TO_AVERAGE.to_owned())?;
        let name = name.map(words::strip).filter(|n| !n.is_empty()).unwrap_or(DEFAULT_NAME);
        let last = lock(&self.last);
        let got: Vec<_> = keys.iter().filter_map(|k| last.get(k)).collect();
        if got.len() < 2 {
            return Err(AT_LEAST_2.to_owned());
        }
        let rig = match &got[0].rig {
            Some(r) if got.iter().all(|c| c.rig.as_ref() == Some(r)) => r.clone(),
            _ => return Err(SAME_RIG_ONLY.to_owned()),
        };
        let rows: Vec<&[f64]> = got.iter().map(|c| c.vals.as_slice()).collect();
        let vals = crate::numpy::mean_rows(&rows);
        let of: Vec<String> = got.iter().map(|c| format!("{} ({})", c.name, c.source)).collect();
        let n = got.len();
        // (Windows-safe as Add files keeps it)
        let file_name = files::safe_name(&format!("{name} (average of {n}, {rig}).txt"), "Average.txt", 150, true);
        let mut text = format!("* The average of {n} measurements on the {}, made with AutoEQ Studio\n", name_of(&rig));
        for o in &of {
            text.push_str(&format!("*   {o}\n"));
        }
        text.push_str(
            "* First, the app sets the level of each across 200 Hz - 2 kHz. Then, it calculates the average in dB (the \
             same weight for each)\n",
        );
        for (f, v) in curves::grid::grid().iter().zip(&vals) {
            text.push_str(&format!("{f:.2}\t{}\n", fixed(*v, 3)));
        }
        Ok(Average { file_name, text, rig, of })
    }
}
