//! EQ Switcher's profiles and choices brought over (app\switcher\core.py's has_profiles_from and bring_over, and
//! ui\app.py's first start): AutoEQ Studio took over from EQ Switcher, whose profiles are in Equalizer APO's "EQ
//! Switcher\profiles" folder and whose settings file says the devices' choices. At the very first start (no
//! settings.json yet), with APO found and no profile here yet, each profile's file is copied into AutoEQ Studio's
//! profiles folder under the same name, its record kept with its id but without its "From" (renaming would rename
//! that file: the owner, 2026-12-18), and its devices' ids, profiles and the one on go into the device records; its
//! notices and hotkey settings come too.

use std::io;
use std::path::Path;

use base::files;
use base::log;
use base::places::EQ_SWITCHER_FOLDER;
use base::pyjson::{Dict, Value};

use crate::apo::{device_id_ok, plain_profile_file};
use crate::py::{Call, py_str, truthy, worded};
use crate::settings::checked_profile;
use crate::state::{Switcher, Told, What, list_mut, text_of, texts_of};

/// EQ Switcher's settings file as a JSON object, or none (missing, damaged, or of another shape).
fn old_settings_of(path: &Path) -> Option<Dict> {
    match files::read_json(path)? {
        Value::Dict(d) => Some(d),
        _ => None,
    }
}

impl Switcher {
    /// Whether a profile here came over from EQ Switcher (the bring-over keeps its id): not any profile, which can be
    /// an imported file.
    pub fn has_profiles_from(&self, old_settings: &Path) -> bool {
        match old_settings_of(old_settings).as_ref().and_then(|old| old.get("profiles")) {
            Some(Value::Dict(ids)) => ids.keys().any(|id| self.profiles().contains_key(id)),
            _ => false,
        }
    }

    /// EQ Switcher's profiles (their files copied from `old_profiles`) and the devices' choices, when this app has no
    /// profiles yet. Returns how many profiles there are then (0: nothing to bring, or done already). An error: a
    /// profile's file that couldn't be copied, or settings that couldn't be saved.
    pub fn bring_over(&mut self, old_settings: &Path, old_profiles: &Path) -> io::Result<usize> {
        let Some(old) = old_settings_of(old_settings) else { return Ok(0) };
        let Some(Value::Dict(old_ids)) = old.get("profiles") else { return Ok(0) };
        if !self.profiles().is_empty() {
            return Ok(0);
        }
        let folder = self.apo.profiles();
        files::make_folder(&folder).map_err(worded(Call::Windows, &folder))?;
        for (pid, p) in old_ids {
            let Some(p) = p.as_dict() else { continue };
            let Some(file) = text_of(p, "file").filter(|f| plain_profile_file(f)) else { continue };
            if text_of(p, "name").is_none() {
                continue;
            }
            let src = old_profiles.join(file);
            if !src.is_file() {
                continue;
            }
            let raw = std::fs::read(&src).map_err(worded(Call::Open, &src))?;
            let target = folder.join(file);
            files::write_atomic(&target, &raw).map_err(worded(Call::Windows, &target))?;
            let mut record = p.clone();
            record.shift_remove("source");
            self.profiles_mut().insert(pid.clone(), Value::Dict(checked_profile(&record)));
        }
        if let Some(Value::Dict(devices)) = old.get("devices") {
            for (key, d) in devices {
                let Some(d) = d.as_dict() else { continue };
                let ids: Vec<Value> = match d.get("profiles") {
                    Some(Value::List(l)) => l
                        .iter()
                        .filter(|i| i.as_str().is_some_and(|i| self.profiles().contains_key(i)))
                        .cloned()
                        .collect(),
                    _ => Vec::new(),
                };
                let active = d.get("active").filter(|a| ids.contains(a)).cloned().unwrap_or(Value::Null);
                let label = match d.get("label") {
                    Some(v) if truthy(v) => py_str(v),
                    _ => key.clone(),
                };
                let rec = self.device_records_mut().entry(key.clone()).or_insert_with(|| {
                    let mut rec = Dict::new();
                    rec.insert("label".to_owned(), Value::Str(label));
                    rec.insert("guids".to_owned(), Value::List(Vec::new()));
                    rec.insert("profiles".to_owned(), Value::List(Vec::new()));
                    rec.insert("active".to_owned(), Value::Null);
                    Value::Dict(rec)
                });
                let Value::Dict(rec) = rec else { continue };
                // (each id against the record's ids as they were before these: the same id twice in EQ Switcher's
                // list comes twice, as in 1.7.17)
                let seen = texts_of(rec, "guids");
                let new: Vec<Value> = match d.get("guids") {
                    Some(Value::List(l)) => l
                        .iter()
                        .filter(|g| g.as_str().is_some_and(|g| device_id_ok(g) && !seen.iter().any(|s| s == g)))
                        .cloned()
                        .collect(),
                    _ => Vec::new(),
                };
                list_mut(rec, "guids").extend(new);
                rec.insert("profiles".to_owned(), Value::List(ids));
                rec.insert("active".to_owned(), active);
            }
        }
        for key in ["notify", "hotkey"] {
            let value = old.get(key).filter(|v| match key {
                "notify" => matches!(v, Value::Bool(_)),
                _ => matches!(v, Value::Str(_)),
            });
            if let Some(v) = value {
                self.s.insert(key.to_owned(), v.clone());
            }
        }
        self.save()?;
        self.apply(false);
        self.tell(Told::new(What::Profiles));
        Ok(self.profiles().len())
    }

    /// The very first start's bring-over (no settings.json before this start), with Equalizer APO found: from EQ
    /// Switcher's settings file (base::places' eq_switcher_settings) and its profiles in APO's "EQ Switcher\profiles".
    /// Said in the log; an error is logged, and nothing more happens (the start goes on). Returns how many profiles
    /// came over.
    pub fn bring_over_at_start(&mut self, old_settings: &Path) -> usize {
        let Some(config) = self.apo.config.clone().filter(|_| self.first_start && self.apo.found()) else { return 0 };
        let old_profiles = config.join(EQ_SWITCHER_FOLDER).join("profiles");
        match self.bring_over(old_settings, &old_profiles) {
            Ok(n) => {
                if n > 0 {
                    log::say(&format!("Brought over {n} profiles and the devices' choices from EQ Switcher"));
                }
                n
            }
            Err(e) => {
                log::say(&format!("Couldn't bring over EQ Switcher's profiles: {e}"));
                0
            }
        }
    }
}
