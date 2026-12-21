//! A device off the lists, and Undo of it (app\switcher\core.py's remove_device, restore_device and _place; the words
//! of ui\devices_screen.py's Remove). After an update of Equalizer APO or a driver, Windows can give a device a new
//! entry, and the old one stayed in Devices for good. Only a device that is not connected can go: one Windows no
//! longer lists (its record goes), or one it lists as not connected (also hidden, hidden_devices, until it connects
//! again: then it is a new device, with no profiles and its EQ off). Its profiles stay in Profiles. Undo puts the
//! record back as it was, in its place among the others (switcher.txt lists the devices in that order).

use std::io;

use base::pyjson::{Dict, Value};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::devices::Device;
use crate::state::{Switcher, Told, What, list_mut, shown};

/// What Undo of Remove needs: remove_device's answer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct Removed {
    pub key: String,
    /// The device's record as it was, its keys in their order.
    #[ts(type = "Record<string, unknown>")]
    pub rec: Value,
    /// The keys of the device records when it was removed, in their order.
    pub order: Vec<String>,
    /// Windows still listed it: it is hidden until it connects again.
    pub hidden: bool,
}

impl Removed {
    /// The device's name as the lists showed it (yours, or Windows').
    pub fn name(&self) -> String {
        shown(self.rec.as_dict())
    }

    /// Remove's message, which has Undo.
    pub fn words(&self) -> String {
        let back = if self.hidden { " It will reappear when reconnected." } else { "" };
        format!("Removed “{}” from Devices.{back}", self.name())
    }
}

/// What Undo of Remove did.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum Restored {
    Done,
    /// The device was connected meanwhile: it has a record again (a new device), and nothing changed.
    Reconnected,
}

impl Restored {
    /// What the window says of it, for the device of this name (none when Undo was done).
    pub fn words(self, name: &str) -> Option<String> {
        (self == Restored::Reconnected).then(|| format!("Can't undo: “{name}” was reconnected"))
    }
}

/// Remove's answer for a connected device: a bubble at the button.
pub const DISCONNECT_FIRST: &str = "Disconnect this device before removing it";

/// Where Undo puts `key` back in `now` (the keys of the records at this time); `order` is the keys at its removal.
/// After the nearest record before it that is there, and after each record that was not there at its removal (one
/// put back by an earlier Undo: two removals, then their Undos in either sequence, give the first order); else before
/// the nearest record after it that is there; else last.
fn place(order: &[String], key: &str, now: &[String]) -> usize {
    let Some(at) = order.iter().position(|k| k == key) else { return now.len() };
    for k in order[..at].iter().rev() {
        if let Some(found) = now.iter().position(|n| n == k) {
            let mut i = found + 1;
            while i < now.len() && !order.contains(&now[i]) {
                i += 1;
            }
            return i;
        }
    }
    order[at + 1..].iter().find_map(|k| now.iter().position(|n| n == k)).unwrap_or(now.len())
}

impl Switcher {
    /// A device off the lists (Devices' Remove): its record and its part of switcher.txt go, its profiles stay; while
    /// Windows still lists it, it is hidden until it connects again. Its EQ off for now ends, and it is no longer the
    /// device playing. Windows' list is read again first: the last poll can be 1.5 s old, and a device connected since
    /// then stays (the listeners are told it is connected). None, and nothing changed: no record, a connected device,
    /// or read-only settings.
    pub fn remove_device(&mut self, key: &str) -> io::Result<Option<Removed>> {
        self.refresh(false)?;
        let connected = self.device(key).map(Device::connected);
        let Some(rec) = self.record(key).filter(|r| !r.is_empty()).cloned() else { return Ok(None) };
        if self.read_only || connected == Some(true) {
            return Ok(None);
        }
        self.clear_compare(key);
        let order: Vec<String> = self.device_records().map_or_else(Vec::new, |d| d.keys().cloned().collect());
        let hidden = connected.is_some();
        self.device_records_mut().shift_remove(key);
        if hidden {
            let list = list_mut(&mut self.s, "hidden_devices");
            if !list.iter().any(|k| k.as_str() == Some(key)) {
                list.push(Value::from(key));
            }
            self.devices.retain(|d| d.key != key);
        }
        // (Windows names only a connected device as the one playing; a stand-in can name another)
        if self.playing_key.as_deref() == Some(key) {
            self.playing_key = None;
        }
        self.save()?;
        // (no EQ changed: with the settings set aside (hold), switcher.txt keeps the devices' EQs)
        self.apply(true);
        self.tell(Told::new(What::Devices));
        Ok(Some(Removed { key: key.to_owned(), rec: Value::Dict(rec), order, hidden }))
    }

    /// Undo of remove_device: the record as it was, in its place among the others, with its profiles in their order,
    /// the one on, the one on last and your name (a profile deleted meanwhile stays out), and out of hidden_devices.
    /// Refused while read-only.
    pub fn restore_device(&mut self, before: &Removed) -> io::Result<Restored> {
        let key = before.key.as_str();
        if self.device_records().is_some_and(|d| d.contains_key(key)) {
            return Ok(Restored::Reconnected);
        }
        self.require_writable()?;
        let mut rec: Dict = before.rec.as_dict().cloned().unwrap_or_default();
        let ids: Vec<Value> = match rec.get("profiles") {
            Some(Value::List(l)) => {
                l.iter().filter(|i| i.as_str().is_some_and(|i| self.profiles().contains_key(i))).cloned().collect()
            }
            _ => Vec::new(),
        };
        if !rec.get("active").is_some_and(|a| ids.contains(a)) {
            rec.insert("active".to_owned(), Value::Null);
        }
        if !rec.get("last").is_some_and(|l| ids.contains(l)) {
            rec.shift_remove("last");
        }
        rec.insert("profiles".to_owned(), Value::List(ids));
        let now: Vec<String> = self.device_records().map_or_else(Vec::new, |d| d.keys().cloned().collect());
        let at = place(&before.order, key, &now);
        self.device_records_mut().shift_insert(at, key.to_owned(), Value::Dict(rec));
        let list = list_mut(&mut self.s, "hidden_devices");
        if let Some(i) = list.iter().position(|k| k.as_str() == Some(key)) {
            list.remove(i);
        }
        // (Windows' list read again: a device it lists is among the devices again)
        self.refresh(true)?;
        self.save()?;
        self.apply(true);
        self.tell(Told::new(What::Devices));
        Ok(Restored::Done)
    }
}

#[cfg(test)]
mod tests {
    use super::place;

    fn keys(k: &[&str]) -> Vec<String> {
        k.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn a_place_after_the_record_before_it_else_before_the_one_after_it() {
        let order = keys(&["A", "B", "C", "D"]);
        assert_eq!(place(&order, "C", &keys(&["A", "B", "D"])), 2);
        assert_eq!(place(&order, "B", &keys(&["C", "D"])), 0);
        assert_eq!(place(&order, "D", &keys(&[])), 0);
        // (after B, and after E, which wasn't there when C went)
        assert_eq!(place(&order, "C", &keys(&["A", "B", "E", "D"])), 3);
        assert_eq!(place(&order, "Z", &keys(&["A"])), 1);
    }
}
