//! EQ off for now, to compare (app\switcher\core.py's compare_toggle and compare_end; the words of ui\app.py's notices
//! and ui\window.py's bar): the on/off hotkey, the tray's "EQ off, to compare" and the bar's "Enable it again" switch
//! the device's EQ off until they are used again. It is never saved: a start, any other choice for that device, its
//! removal, deleting its profile and quitting (compare_end) end it, and switcher.txt is written as the settings say.
//!
//! Level-matched ("Match loudness when EQ is off", on at first): the device plays COMPARE_FILE in place of its EQ, a
//! pre-amp alone that turns it down to the EQ's loudness as it plays (eqtext's measure, with the device's profiles
//! at the same loudness), so the louder one doesn't win for being louder; never a boost: an EQ louder than none by
//! more than 0.05 dB gets "Preamp: 0.0 dB", and its level match is said to be skipped. Without the setting, "off"
//! plays no EQ at all.

use std::io;
use std::path::PathBuf;

use base::files;
use serde::Serialize;
use ts_rs::TS;

use crate::py::{Call, worded};
use crate::state::{COMPARE_FILE, Compare, Switcher, Told, at_most_zero, round1, shown, text_of, texts_of};

/// What the on/off hotkey did.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "now", rename_all = "snake_case")]
pub enum Toggled {
    /// The device's EQ is off for now.
    Off { compare: Compare },
    /// Its EQ is on again; or, with no EQ on, the one it had on last (else its first profile) was switched on: the
    /// EQ's name.
    On { name: Option<String> },
}

/// The notice of either hotkey on a device with no profiles (one text for both).
pub const NO_PROFILES: &str = "No profiles for this device. Open Devices to add one.";
/// The title of the window's bar while a device's EQ is off for now, and its button.
pub const BAR_TITLE: &str = "EQ off, to compare";
pub const ENABLE_AGAIN: &str = "Enable it again";

impl Switcher {
    /// The file a level-matched "off" plays.
    pub fn compare_path(&self) -> PathBuf {
        self.apo.profiles().join(COMPARE_FILE)
    }

    /// The device's EQ (the playing device's when `key` is none) off for now, or back on when it is off for now. With
    /// no EQ on, the EQ it had on last (else its first profile) is switched on instead. None: no such device, or
    /// nothing to switch on. Refused while read-only; an error also when the compare file can't be written (nothing
    /// changes then).
    pub fn compare_toggle(&mut self, key: Option<&str>) -> io::Result<Option<Toggled>> {
        let Some(key) = key.filter(|k| !k.is_empty()).map(str::to_owned).or_else(|| self.playing_key.clone()) else {
            return Ok(None);
        };
        let Some(d) = self.record(&key).filter(|d| !d.is_empty()) else { return Ok(None) };
        if self.compare.as_ref().is_some_and(|c| c.key == key) {
            self.compare = None;
            self.apply(false);
            self.tell(Told::active(&key));
            return Ok(Some(Toggled::On { name: self.eq_name(&key) }));
        }
        let Some(path) = self.eq_file(&key) else {
            let ids = texts_of(d, "profiles");
            let last = text_of(d, "last").filter(|l| ids.iter().any(|i| i == l)).map(str::to_owned);
            let Some(pid) = last.or_else(|| ids.first().cloned()) else { return Ok(None) };
            self.set_active(&key, Some(&pid))?;
            return Ok(Some(Toggled::On { name: self.profile_name(&pid) }));
        };
        self.require_writable()?;
        let matched = self.s.get("onoff_matched").is_none_or(crate::py::truthy);
        let mut c = Compare { key: key.clone(), matched, db: None, louder: false, complete: true };
        if matched {
            let level = eqtext::level(&files::read(&path).unwrap_or_default(), eqtext::FS);
            // (the EQ as it plays: turned down to the device's quietest profile when its profiles are matched)
            let db = level.db + self.profile_cut(&key, None);
            c.db = Some(round1(at_most_zero(db)));
            c.louder = db > 0.05;
            c.complete = level.complete;
            let folder = self.apo.profiles();
            files::make_folder(&folder).map_err(worded(Call::Windows, &folder))?;
            let target = self.compare_path();
            // (1.7.17 wrote it as text, so its line end is Windows')
            let text = format!("Preamp: {:.1} dB\r\n", c.db.unwrap_or(0.0));
            files::write_atomic(&target, text.as_bytes()).map_err(worded(Call::Windows, &target))?;
        }
        self.compare = Some(c.clone());
        self.apply(false);
        self.tell(Told::active(&key));
        Ok(Some(Toggled::Off { compare: c }))
    }

    /// EQ off for now ended (the app quits): the device's EQ back in switcher.txt.
    pub fn compare_end(&mut self) {
        if let Some(c) = self.compare.take() {
            self.apply(false);
            self.tell(Told::active(&c.key));
        }
    }

    /// The words of the window's bar while a device's EQ is off for now (after its title, BAR_TITLE), or none: whose,
    /// how "off" plays, and the on/off hotkey that turns it back on.
    pub fn compare_bar(&self) -> Option<String> {
        let c = self.compare.as_ref()?;
        let db = c.db.filter(|db| *db != 0.0);
        let how = if !c.matched {
            "fully off".to_owned()
        } else if c.louder {
            // (an EQ louder than none: "off" is not turned up to it, so the two are not at the same level)
            "level match skipped to avoid clipping".to_owned()
        } else if let Some(db) = db {
            format!("same level: {:.1} dB lower, for the same loudness as the EQ", db.abs())
        } else {
            "same level".to_owned()
        };
        let key = text_of(&self.s, "onoff_hotkey").filter(|k| !k.is_empty());
        let back = key.map_or_else(String::new, |k| format!(" Press {k} to turn EQ back on."));
        Some(format!("{}: {how}.{back}", shown(self.record(&c.key))))
    }
}

/// The on/off hotkey's notice for what it did (ui\app.py's compare_text). `hotkey`: the on/off hotkey as saved ("":
/// none).
pub fn compare_text(got: &Toggled, hotkey: &str) -> String {
    let c = match got {
        Toggled::On { name: Some(name) } if !name.is_empty() => return format!("EQ on: {name}"),
        Toggled::On { .. } => return "EQ on".to_owned(),
        Toggled::Off { compare } => compare,
    };
    let hotkey = if hotkey.is_empty() { "the on/off hotkey" } else { hotkey };
    let back = format!("Press {hotkey} to turn back on.");
    if !c.matched {
        return format!("EQ off to compare. {back}");
    }
    // (an EQ louder than none isn't level-matched ("off" never plays louder), so no number then (it read "0.0 dB
    // lower"), only the sentence about clipping: the owner)
    let mut extra = String::new();
    if c.louder {
        extra.push_str(" Level match skipped to avoid clipping.");
    }
    if !c.complete {
        extra.push_str(" (Approximate level match: some filters couldn't be measured.)");
    }
    let lower = if c.louder { String::new() } else { format!(" ({:.1} dB lower)", c.db.unwrap_or(0.0).abs()) };
    format!("EQ off to compare{lower}. {back}{extra}")
}

/// The notice the on/off hotkey (or the tray's "EQ off, to compare") gives for compare_toggle's answer on the playing
/// device (ui\app.py's on_onoff), with the device's name as its title; none when there is nothing to say (notices are
/// off: `notify`). A device with nothing to switch says how to give it one, and an error is said, notices on or off.
pub fn onoff_notice(got: &io::Result<Option<Toggled>>, hotkey: &str, notify: bool) -> Option<String> {
    match got {
        Err(e) => Some(format!("Couldn't change EQ: {e}")),
        Ok(None) => Some(NO_PROFILES.to_owned()),
        Ok(Some(t)) => notify.then(|| compare_text(t, hotkey)),
    }
}
