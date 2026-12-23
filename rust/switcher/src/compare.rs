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
//!
//! Without APO's config folder (APO not installed) it is refused, before anything changes: 1.7.17 made an "AutoEQ
//! Studio\profiles" folder in whatever folder the app was started from, for its compare file.

use std::io;
use std::path::PathBuf;

use base::files;
use serde::Serialize;
use ts_rs::TS;

use crate::py::{Call, truthy, worded};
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

/// A notice in the tray: its title (the device's name) and its words.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct Notice {
    pub title: String,
    pub text: String,
}

/// The notice of either hotkey on a device with no profiles (one text for both).
pub const NO_PROFILES: &str = "No profiles for this device. Open Devices to add one.";
/// A device's EQ line in the tray and the notifications when the EQ it has on can't play (Switcher::eq_blocked).
pub const NOT_PLAYING: &str = "EQ not playing. See Devices.";
/// The title of the window's bar while a device's EQ is off for now, and its button.
pub const BAR_TITLE: &str = "EQ off, to compare";
pub const ENABLE_AGAIN: &str = "Enable it again";
/// Why EQ off for now is refused without APO's config folder (Settings' words for that state).
pub const NO_APO_FOLDER: &str = "Equalizer APO isn't installed, or its config folder couldn't be found";

impl Switcher {
    /// The file a level-matched "off" plays.
    pub fn compare_path(&self) -> PathBuf {
        self.apo.profiles().join(COMPARE_FILE)
    }

    /// The device's EQ (the playing device's when `key` is none) off for now, or back on when it is off for now. With
    /// no EQ on, the EQ it had on last (else its first profile) is switched on instead. None: no such device (also no
    /// device playing, for `key` none), or nothing to switch on: on_onoff tells the two apart. Refused while read-only
    /// and without APO's config folder (NO_APO_FOLDER); an error also when the compare file can't be written (nothing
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
        if self.apo.config.is_none() {
            return Err(io::Error::new(io::ErrorKind::NotFound, NO_APO_FOLDER));
        }
        let matched = self.s.get("onoff_matched").is_none_or(truthy);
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

    /// The on/off hotkey, and the tray's "EQ off, to compare" (ui\app.py's on_onoff): the playing device's EQ off for
    /// now or back on (compare_toggle), and the notice for it, titled with the device's name. None: no device plays
    /// (nothing is done or said, as in 1.7.17), or nothing to say (notices are off). A device with nothing to switch
    /// says how to give it one, and an error is said, notices on or off.
    pub fn on_onoff(&mut self) -> Option<Notice> {
        let key = self.playing_key.clone()?;
        let title = shown(Some(self.record(&key).filter(|r| !r.is_empty())?));
        let text = match self.compare_toggle(Some(&key)) {
            Err(e) => format!("Couldn't change EQ: {e}"),
            Ok(None) => NO_PROFILES.to_owned(),
            Ok(Some(t)) => {
                if !self.s.get("notify").is_some_and(truthy) {
                    return None;
                }
                if matches!(t, Toggled::On { .. }) && self.eq_blocked(&key) {
                    NOT_PLAYING.to_owned()
                } else {
                    compare_text(&t, text_of(&self.s, "onoff_hotkey").unwrap_or(""))
                }
            }
        };
        Some(Notice { title, text })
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
