//! Devices (plan 2.7's sw_* of the device list and card, and the switcher's event; ui\devices_screen.py's reads and
//! acts): the list (connected first, then A to Z by the name shown), the chosen device's card in today's words, its
//! EQ chosen, renamed, removed with Undo, its profiles added and taken off with Undo, Equalizer APO's own check of
//! whether its EQ applies, and the compare bar's "Enable it again". For W2 and W1.

use serde::{Deserialize, Serialize};
use switcher::Switcher;
use switcher::check::{self, Answer, Look};
use switcher::py::truthy;
use switcher::remove::Removed;
use ts_rs::TS;

use crate::contract::{CmdError, Command, Event, NoArgs};
use crate::eq::{Studio, lock, words};
use crate::shell::{SwitcherChange, shell, text_of};

/// sw_devices' argument: the device chosen in the list (none: the window opens, and the device playing is chosen).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DevicesArgs {
    #[serde(default)]
    #[ts(optional)]
    pub key: Option<String>,
}

/// A row of the device list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct DeviceRow {
    pub key: String,
    /// Your name for it, or Windows'.
    pub name: String,
    /// "Active", "Connected" or "Not connected".
    pub state: String,
    /// "EQ: <profile>", "EQ off", "Compare: EQ off" or "EQ not playing".
    pub eq: String,
    /// The dot: "playing", "connected", "away", or "blocked" (its EQ can't play).
    pub dot: String,
    /// Both lines, and "Windows name: <name>" when you renamed it.
    pub tip: String,
}

/// A profile on the chosen device's card.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct CardProfile {
    pub id: String,
    pub name: String,
    /// "<n> filter(s), pre-amp <dB> dB" or "GraphicEQ, pre-amp <dB> dB", + "  (missing from APO folder)".
    pub line: String,
    pub on: bool,
}

/// A profile to add (Add a profile's menu).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct ProfileChoice {
    pub id: String,
    pub name: String,
}

/// The chosen device's card.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct DeviceCard {
    pub key: String,
    pub name: String,
    /// "<Active|Connected|Not connected>" + " (not in Windows device list)" + " · Windows name: <name>".
    pub state: String,
    /// Windows' name (the Rename dialog's placeholder) and yours (its box).
    pub label: String,
    pub nickname: Option<String>,
    /// A device Windows lists without Equalizer APO: the warning bar's words.
    pub no_apo: Option<String>,
    /// APO's Configurator is there (the warning bar's "Open APO's Configurator").
    pub configurator: bool,
    /// Off is chosen.
    pub off: bool,
    /// Under Off (Match loudness when EQ is off): how "off" plays.
    pub off_note: Option<String>,
    pub profiles: Vec<CardProfile>,
    /// The profiles not on this device, A to Z (numbers as numbers).
    pub add: Vec<ProfileChoice>,
    /// Its EQ is off for now, to compare (no check then: APO plays the flat file).
    pub comparing: bool,
    /// The line "does the EQ apply?" shows (APO found, the device in Windows' list, not off to compare): ask sw_check.
    pub check: bool,
    /// The card's last line, gray: how to switch profiles.
    pub last_line: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct DevicesView {
    pub rows: Vec<DeviceRow>,
    /// The device chosen: the one asked when it is listed, else (at the window's opening) the one playing, else the
    /// first row.
    pub chosen: Option<String>,
    pub card: Option<DeviceCard>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SetActive {
    pub key: String,
    /// The profile chosen (none: Off).
    #[serde(default)]
    #[ts(optional)]
    pub profile: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RenameDevice {
    pub key: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceKey {
    pub key: String,
}

/// What Remove did: the message with Undo (and what Undo needs), or the bubble at Remove for a connected device.
/// Neither: nothing changed (read-only settings).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct DeviceRemoved {
    pub words: Option<String>,
    pub undo: Option<Removed>,
    pub refused: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct RestoreDevice {
    /// What sw_remove_device answered.
    #[serde(default)]
    #[ts(optional)]
    pub undo: Option<Removed>,
}

/// A profile added to a device (Add a profile, Import for a device, and the Undo of a profile taken off it: then it
/// goes back in its place, on only if it was, its last-EQ mark too).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AddToDevice {
    pub key: String,
    pub id: String,
    /// Switched on (Add a profile: true; Undo: as it was; a device's only profile is switched on anyway).
    #[serde(default)]
    #[ts(optional)]
    pub switch_on: Option<bool>,
    /// Undo: its place in the device's list.
    #[serde(default)]
    #[ts(optional)]
    pub at: Option<i64>,
    /// Undo: it was the device's last EQ (the on/off hotkey's way back).
    #[serde(default)]
    #[ts(optional)]
    pub last: Option<bool>,
    /// Undo: the profile's name, for "Can't undo: … was deleted from Profiles".
    #[serde(default)]
    #[ts(optional)]
    pub name: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceProfile {
    pub key: String,
    pub id: String,
}

/// A profile taken off a device: the message, and what its Undo sends to sw_add_to_device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct TakenOff {
    pub words: String,
    pub undo: AddToDevice,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct CheckArgs {
    pub key: String,
    /// Check again: asked now, whatever was answered before (else the answer kept while nothing it depends on
    /// changed).
    #[serde(default)]
    #[ts(optional)]
    pub force: Option<bool>,
}

/// The line "does the EQ apply?": its words ("✓ <first sentence>" …), its look, and the whole answer (its tooltip,
/// and Check again's bubble).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct CheckLine {
    pub words: String,
    pub look: Look,
    pub answer: String,
}

pub const COMMANDS: &[Command] = &[
    Command::new::<DevicesArgs, DevicesView>("sw_devices"),
    Command::new::<SetActive, bool>("sw_set_active"),
    Command::new::<RenameDevice, ()>("sw_rename_device"),
    Command::new::<DeviceKey, DeviceRemoved>("sw_remove_device"),
    Command::new::<RestoreDevice, Option<String>>("sw_restore_device"),
    Command::new::<AddToDevice, Option<String>>("sw_add_to_device"),
    Command::new::<DeviceProfile, Option<TakenOff>>("sw_remove_from_device"),
    Command::new::<CheckArgs, CheckLine>("sw_check"),
    Command::new::<DeviceKey, ()>("sw_compare_off"),
];

/// sw_compare_toggle (the compare bar's "Enable it again"): its row is in windows.rs's table.
pub const SW_COMPARE_TOGGLE: Command = Command::new::<NoArgs, ()>("sw_compare_toggle");

/// switcher: what changed (devices, profiles, active, settings, apo), after every change: also from the poll, the
/// tray and the hotkeys. Every open window draws what it shows again.
pub const EVENTS: &[Event] = &[Event::new::<SwitcherChange>("switcher")];

/// An error of the switcher's in its words (the boxes show them).
fn worded<E: std::fmt::Display>(e: E) -> CmdError {
    words(e.to_string())
}

// ---------------------------------------------------------------- the list and the card

/// (where, its EQ) of a device: "Active", "Connected" or "Not connected"; "EQ: <name>", "EQ not playing" (it can't:
/// the switcher's eq_blocked), "EQ off" or "Compare: EQ off".
fn device_state(sw: &Switcher, key: &str) -> (String, String) {
    let connected = sw.device(key).is_some_and(switcher::Device::connected);
    let place = if sw.playing_key() == Some(key) {
        "Active"
    } else if connected {
        "Connected"
    } else {
        "Not connected"
    };
    if sw.compare().is_some_and(|c| c.key == key) {
        return (place.to_owned(), "Compare: EQ off".to_owned());
    }
    let eq = match sw.eq_name(key) {
        Some(_) if sw.eq_blocked(key) => "EQ not playing".to_owned(),
        Some(name) if !name.is_empty() => format!("EQ: {name}"),
        _ => "EQ off".to_owned(),
    };
    (place.to_owned(), eq)
}

/// A profile's EQ in a few words (ui\window_parts.py's profile_line): "5 filters, pre-amp -3.2 dB", "GraphicEQ, …";
/// `preamp_last`: "5 filters, -3.2 dB pre-amp" (the tooltip of Use on device's Update rows).
pub fn profile_line(p: &switcher::Profile, preamp_last: bool) -> String {
    let n = p.filters;
    let what = if p.graphic && n == 0 { "GraphicEQ".to_owned() } else { format!("{n} filter{}", plural(n)) };
    let amp = format!("{} dB", eqset::py::fmt_g(p.preamp));
    if preamp_last { format!("{what}, {amp} pre-amp") } else { format!("{what}, pre-amp {amp}") }
}

fn plural(n: u64) -> &'static str {
    if n == 1 { "" } else { "s" }
}

/// The profiles' ids by their names, A to Z with numbers as numbers.
pub(crate) fn sorted_profiles(sw: &Switcher, ids: impl Iterator<Item = String>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> =
        ids.map(|id| (sw.profile_name(&id).unwrap_or_default(), id)).map(|(n, id)| (id, n)).collect();
    out.sort_by_cached_key(|(_, name)| base::words::NaturalKey::whole_numbers(name));
    out
}

fn card(sw: &Switcher, key: &str) -> Option<DeviceCard> {
    let rec = sw.device_record(key)?;
    let d = sw.device(key);
    let name = switcher::shown(sw.record(key));
    let (place, _) = device_state(sw, key);
    let mut state = place;
    if d.is_none() {
        state.push_str(" (not in Windows device list)");
    }
    if rec.nickname.is_some() {
        state.push_str(&format!(" · Windows name: {}", rec.label));
    }
    let off_note = sw.off_level(key).filter(|lv| lv.db != 0.0 || lv.louder).map(|lv| {
        if lv.louder {
            "Level match skipped to avoid clipping".to_owned()
        } else {
            let approximate = if lv.complete { "" } else { " (approximate)" };
            format!("Pre-amp {} dB, for the same loudness as “{}”{approximate}", eqset::py::fmt_g(lv.db), lv.name)
        }
    });
    let profiles = rec
        .profiles
        .iter()
        .filter_map(|pid| {
            let p = sw.profile(pid)?;
            let missing = if sw.profile_missing(pid) { "  (missing from APO folder)" } else { "" };
            Some(CardProfile {
                id: pid.clone(),
                line: format!("{}{missing}", profile_line(&p, false)),
                on: rec.active.as_deref() == Some(pid.as_str()),
                name: p.name,
            })
        })
        .collect();
    let others = sw.profiles().keys().filter(|id| !rec.profiles.contains(id)).cloned();
    let add = sorted_profiles(sw, others).into_iter().map(|(id, name)| ProfileChoice { id, name }).collect();
    let comparing = sw.compare().is_some_and(|c| c.key == key);
    let hk = text_of(sw, "hotkey");
    let onoff = text_of(sw, "onoff_hotkey");
    let mut last_line = String::from("Switch profiles in the tray menu");
    last_line.push_str(&if hk.is_empty() { ".".to_owned() } else { format!(" or with {hk} while active.") });
    if !onoff.is_empty() {
        last_line.push_str(&format!(" {onoff}: EQ off/on."));
    }
    Some(DeviceCard {
        key: key.to_owned(),
        name,
        state,
        label: rec.label,
        nickname: rec.nickname,
        no_apo: d.filter(|d| !d.apo()).map(|_| {
            "Equalizer APO isn't installed on this device, so EQ won't apply. Enable it in APO Configurator, then \
             restart Windows."
                .to_owned()
        }),
        configurator: sw.apo().configurator().is_some(),
        off: rec.active.is_none(),
        off_note,
        profiles,
        add,
        comparing,
        check: sw.apo().found() && d.is_some() && !comparing,
        last_line,
    })
}

/// The device list and the chosen device's card (SH-DV-01 to 24): each device Windows lists (not one you removed) and
/// each it no longer lists that has profiles; connected first, then A to Z by the name shown.
pub fn sw_devices(s: &Studio, a: DevicesArgs) -> Result<DevicesView, CmdError> {
    let part = shell(s)?;
    Ok(part.with_sw(s, |sw| {
        let keys = sw.listed();
        let rows: Vec<DeviceRow> = keys
            .iter()
            .map(|key| {
                let rec = sw.record(key);
                let name = switcher::shown(rec);
                let (state, eq) = device_state(sw, key);
                let connected = sw.device(key).is_some_and(switcher::Device::connected);
                let dot = if sw.eq_blocked(key) && sw.compare().is_none_or(|c| c.key != *key) {
                    "blocked"
                } else if sw.playing_key() == Some(key.as_str()) {
                    "playing"
                } else if connected {
                    "connected"
                } else {
                    "away"
                };
                let mut tip = format!("{name}\n{state} · {eq}");
                if let Some(rec) = rec.filter(|r| r.get("nickname").is_some_and(truthy)) {
                    tip.push_str(&format!(
                        "\nWindows name: {}",
                        rec.get("label").map(switcher::py::py_str).unwrap_or_default()
                    ));
                }
                DeviceRow { key: key.clone(), name, state, eq, dot: dot.to_owned(), tip }
            })
            .collect();
        let listed = |k: &str| keys.iter().any(|x| x == k);
        let chosen = match a.key.as_deref() {
            Some(k) if listed(k) => Some(k.to_owned()),
            Some(_) => keys.first().cloned(),
            None => sw.playing_key().filter(|k| listed(k)).map(str::to_owned).or_else(|| keys.first().cloned()),
        };
        let card = chosen.as_deref().and_then(|k| card(sw, k));
        DevicesView { rows, chosen, card }
    }))
}

// ---------------------------------------------------------------- what the card does

/// A device's EQ chosen on its card (a profile, or Off): set at once, ending its EQ off for now. True when anything
/// changed.
pub fn sw_set_active(s: &Studio, a: SetActive) -> Result<bool, CmdError> {
    shell(s)?.with_sw(s, |sw| sw.set_active(&a.key, a.profile.as_deref())).map_err(worded)
}

/// Rename the device: your name for it (60 letters at most); blank, or Windows' own name, takes yours away.
pub fn sw_rename_device(s: &Studio, a: RenameDevice) -> Result<(), CmdError> {
    shell(s)?.with_sw(s, |sw| sw.set_nickname(&a.key, &a.name)).map_err(worded)
}

/// Remove: a device that is not connected off the lists, its profiles kept (the message has Undo); a connected one
/// stays, and the bubble at Remove says why. Windows' list is read again first (the poll can be 1.5 s old).
pub fn sw_remove_device(s: &Studio, a: DeviceKey) -> Result<DeviceRemoved, CmdError> {
    shell(s)?.with_sw(s, |sw| {
        let removed = sw.remove_device(&a.key).map_err(worded)?;
        Ok(match removed {
            Some(r) => DeviceRemoved { words: Some(r.words()), undo: Some(r), refused: None },
            None => {
                let connected = sw.device(&a.key).is_some_and(switcher::Device::connected);
                let refused = connected.then(|| switcher::remove::DISCONNECT_FIRST.to_owned());
                DeviceRemoved { words: None, undo: None, refused }
            }
        })
    })
}

/// Undo of Remove: the device back in its place with its profiles, the one on, its last EQ and your name; connected
/// again meanwhile: "Can't undo: “<name>” was reconnected" (nothing changes).
pub fn sw_restore_device(s: &Studio, a: RestoreDevice) -> Result<Option<String>, CmdError> {
    let undo = a.undo.ok_or_else(|| CmdError::Missing { field: "undo".to_owned() })?;
    let done = shell(s)?.with_sw(s, |sw| sw.restore_device(&undo)).map_err(worded)?;
    Ok(done.words(&undo.name()))
}

/// A profile added to a device (switched on when asked, or when it's the device's only one; switching one on ends
/// the device's EQ off for now: F3, the owner's choice). An Undo whose profile was deleted meanwhile says so.
pub fn sw_add_to_device(s: &Studio, a: AddToDevice) -> Result<Option<String>, CmdError> {
    shell(s)?.with_sw(s, |sw| {
        if !sw.profiles().contains_key(&a.id) {
            return Ok(a.name.as_ref().map(|n| format!("Can't undo: “{n}” was deleted from Profiles")));
        }
        let on = a.switch_on.unwrap_or(false);
        sw.add_to_device(&a.key, &a.id, on, a.at, a.last.unwrap_or(false)).map(|()| None).map_err(worded)
    })
}

/// A profile's ✕ on the card: off this device (it stays in Profiles), with Undo in the message. Taken off already (a
/// second click before the card was drawn again): nothing.
pub fn sw_remove_from_device(s: &Studio, a: DeviceProfile) -> Result<Option<TakenOff>, CmdError> {
    shell(s)?.with_sw(s, |sw| {
        let Some(rec) = sw.device_record(&a.key) else { return Ok(None) };
        let Some(at) = rec.profiles.iter().position(|p| *p == a.id) else { return Ok(None) };
        let name = sw.profile_name(&a.id).unwrap_or_default();
        let undo = AddToDevice {
            key: a.key.clone(),
            id: a.id.clone(),
            switch_on: Some(rec.active.as_deref() == Some(a.id.as_str())),
            at: Some(at as i64),
            last: Some(rec.last.as_deref() == Some(a.id.as_str())),
            name: Some(name.clone()),
        };
        // (named: the message stays in sight on the other screens, which show no device)
        let device = switcher::shown(sw.record(&a.key));
        sw.remove_from_device(&a.key, &a.id).map_err(worded)?;
        Ok(Some(TakenOff { words: format!("Removed “{name}” from {device}"), undo }))
    })
}

/// "Does the EQ apply?" (SH-DV-20 to 23): Equalizer APO's Benchmark asked about the device (up to 60 s, off the
/// window's thread), unless its answer is kept and nothing it depends on changed (the EQ on, APO on the device,
/// connected, config.txt's and switcher.txt's times). An answer is dropped and asked again when the EQ changed during
/// the ask. Each device is asked on its own: a kept answer shows at once while APO is asked about another. Check again
/// (force) asks now, after the ask running for this device; for a device Windows doesn't list it says so.
pub fn sw_check(s: &Studio, a: CheckArgs) -> Result<CheckLine, CmdError> {
    let part = shell(s)?;
    let force = a.force.unwrap_or(false);
    // (the line known without asking, or what to ask)
    let look = || {
        let (job, sig, apo) = part.with_sw(s, |sw| (sw.check_job(&a.key), sw.check_sig(&a.key), sw.apo().clone()));
        let Some(job) = job else {
            let line = check::NOT_CONNECTED.to_owned();
            return Err(if force {
                Err(words(check::NOT_FOUND))
            } else {
                Ok(CheckLine { words: line.clone(), look: Look::Muted, answer: line })
            });
        };
        match lock(&part.checks).get(&a.key) {
            Some((was, kept)) if !force && *was == sig => Err(Ok(line_of(kept))),
            _ => Ok((job, sig, apo)),
        }
    };
    // (a device just unplugged says so at once, also while APO is still asked about it)
    if let Err(line) = look() {
        return line;
    }
    let one = lock(&part.asking).entry(a.key.clone()).or_default().clone();
    let _one = lock(&one);
    let mut tries = 0;
    loop {
        // (looked at again: the ask waited for may have answered)
        let (job, sig, apo) = match look() {
            Ok(ask) => ask,
            Err(line) => return line,
        };
        // (the answer before isn't shown while a new one is asked for)
        lock(&part.checks).remove(&a.key);
        let found = winsys::programs::run_benchmark(&*s.shell, &apo, &job.guid, &s.places.temp);
        let answer = job.answer(found.as_ref().map_err(String::as_str));
        tries += 1;
        let now = part.with_sw(s, |sw| sw.check_sig(&a.key));
        if now == sig || tries >= 3 {
            let line = line_of(&answer);
            lock(&part.checks).insert(a.key.clone(), (now, answer));
            return Ok(line);
        }
    }
}

fn line_of(a: &Answer) -> CheckLine {
    let (words, answer, look) = check::device_line(a.ok, &a.text, a.line.as_ref().map(|(ok, w)| (*ok, w.as_str())));
    CheckLine { words, look, answer }
}

/// The compare bar's "Enable it again": the device's EQ that is off for now back on; "Couldn't change EQ: <error>".
pub fn sw_compare_toggle(s: &Studio) -> Result<(), CmdError> {
    shell(s)?.with_sw(s, |sw| {
        let Some(key) = sw.compare().map(|c| c.key.clone()) else { return Ok(()) };
        sw.compare_toggle(Some(&key)).map(|_| ()).map_err(|e| words(format!("Couldn't change EQ: {e}")))
    })
}

/// Listen's Disable it: the device's EQ off for now, until the compare bar's "Enable it again" (or what else ends it:
/// rust\switcher\src\compare.rs). Off already, for now or not: nothing changes, where compare_toggle would switch an EQ
/// on (a second click, or Off chosen in the tray just before).
pub fn sw_compare_off(s: &Studio, a: DeviceKey) -> Result<(), CmdError> {
    shell(s)?.with_sw(s, |sw| {
        let for_now = sw.compare().is_some_and(|c| c.key == a.key);
        if for_now || sw.eq_file(&a.key).is_none() {
            return Ok(());
        }
        sw.compare_toggle(Some(&a.key)).map(|_| ()).map_err(|e| words(format!("Couldn't change EQ: {e}")))
    })
}
