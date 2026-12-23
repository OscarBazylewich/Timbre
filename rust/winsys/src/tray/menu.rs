//! The tray menu's model: the items 1.7.17's app.py build_menu makes from the playing device, in its order and with
//! its words (SH-TR-05 to 12), as plain data that the drawing (draw.rs) and the checks read. Built anew at each
//! opening, from the switcher's state (`TrayState::of`). The one word that changes is the owner's chosen change: no
//! "…" after a menu item's name, so "Add a profile" (plan 6.2, I1 q9). The EQ in use gets a tick at the right, as
//! demo J's tray menu (plan 6.2, I3 q17), in place of 1.7.17's dot.

use switcher::Switcher;

use super::words::{self, Level};

/// What a chosen item asks of the app. A choice names the device and the profile the menu showed, as 1.7.17's
/// build_menu ties each item to both: another device can start playing while the menu is open (the poll, a headset
/// plugged in), and the click must still set the EQ that was shown (measured, spike S7).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// "Open AutoEQ Studio": the window in front.
    Open,
    /// "Off" (profile None) or a profile, by the device's key and the profile's id: the switcher's set_active for
    /// that device; nothing when that device or profile is gone by then.
    Choose { device: String, profile: Option<String> },
    /// "Add a profile": Devices, on the device the menu showed.
    AddProfile { device: String },
    /// "EQ off, to compare": what the on/off hotkey does, on the device playing at the click (1.7.17's).
    Compare,
    /// "Exit AutoEQ Studio".
    Exit,
}

/// How an item looks and acts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A line between groups.
    Separator,
    /// The playing device's name: a heading, not clickable, readable (not the unavailable grey).
    Heading,
    /// A note that can't be chosen ("No active device").
    Note,
    /// An item that acts.
    Command,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub kind: Kind,
    pub text: String,
    /// The right-hand column: the on/off hotkey of "EQ off, to compare".
    pub end: String,
    /// The menu's default (semibold): "Open AutoEQ Studio", the icon's own click.
    pub default: bool,
    /// Ticked: the EQ in use, or "EQ off, to compare" while off to compare.
    pub ticked: bool,
    pub action: Option<Action>,
    /// The item's id for Windows (TrackPopupMenu gives it back): its place in the menu plus 1 for an item that acts,
    /// 0 (Windows' "nothing chosen") for the others.
    pub id: u32,
}

impl Item {
    fn of(kind: Kind, text: &str) -> Item {
        Item { kind, text: text.to_owned(), end: String::new(), default: false, ticked: false, action: None, id: 0 }
    }

    fn command(text: &str, action: Action) -> Item {
        Item { action: Some(action), ..Item::of(Kind::Command, text) }
    }

    /// The words Windows keeps with the item and a screen reader reads: the hotkey after a tab, as a menu's shortcut
    /// column (Windows' menus and MSAA split it there), and each "&" doubled: a single one is Windows' mark of the
    /// item's key (measured: MSAA read "R&B" as "RB", and Space was the key of "Bass & Treble").
    pub fn reader_text(&self) -> String {
        let words = if self.end.is_empty() { self.text.clone() } else { format!("{}\t{}", self.text, self.end) };
        words.replace('&', "&&")
    }
}

/// A profile of a device: its id in the switcher's records (what a choice names) and its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    pub id: String,
    pub name: String,
}

/// The playing device as the tray sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct Playing {
    /// Its key in the switcher's records (what a choice names).
    pub key: String,
    /// Its shown name (your name for it, else Windows').
    pub name: String,
    /// Its profiles in the device's own order.
    pub profiles: Vec<Profile>,
    /// The profile in use, by its id; None: Off.
    pub active: Option<String>,
    /// The name of the profile in use; None when Off, or when no profile has its id or its name is empty (1.7.17's
    /// "if name": "EQ off" and the grey icon then).
    pub active_name: Option<String>,
    /// The EQ in use can't play (the switcher's eq_blocked).
    pub blocked: bool,
    /// Off to compare, and how its level was matched.
    pub comparing: Option<Level>,
    /// How "off" plays when the EQ is Off (Match loudness when EQ is off).
    pub off_level: Level,
    /// Whether the device plays a profile's file now (the switcher's eq_file): "EQ off, to compare" shows then, and
    /// while it is off to compare.
    pub plays_a_file: bool,
}

impl Playing {
    /// The device's EQ line (app.py eq_text): the tooltip's last line and a balloon's words.
    pub fn eq_line(&self) -> String {
        if self.blocked && self.comparing.is_none() {
            return switcher::compare::NOT_PLAYING.to_owned();
        }
        words::eq_line(self.active_name.as_deref(), self.comparing, self.off_level)
    }
}

/// Everything the tray shows: the menu, the tooltip and the icon's colour come from it.
#[derive(Clone, Debug, PartialEq)]
pub struct TrayState {
    pub playing: Option<Playing>,
    /// The on/off hotkey in Qt's text ("Ctrl+Alt+Space"), shown at the right of "EQ off, to compare".
    pub onoff_hotkey: String,
    /// Settings' "Show a notification when the EQ changes".
    pub notify: bool,
}

impl TrayState {
    /// The state of the switcher now (app.py's update_tray_icon and build_menu read the same).
    pub fn of(sw: &Switcher) -> TrayState {
        let playing = match sw.playing() {
            (Some(key), Some(rec)) if !rec.is_empty() => Some(playing_of(sw, key)),
            _ => None,
        };
        TrayState {
            playing,
            onoff_hotkey: sw.get("onoff_hotkey").and_then(|v| v.as_str()).unwrap_or("").to_owned(),
            notify: sw.get("notify").is_some_and(switcher::py::truthy),
        }
    }

    /// The EQ line of the playing device (None: nothing plays).
    pub fn eq_line(&self) -> Option<String> {
        self.playing.as_ref().map(Playing::eq_line)
    }

    /// Blue while the playing device has an EQ on that can play and is not off to compare (SH-TR-01).
    pub fn icon_on(&self) -> bool {
        self.playing.as_ref().is_some_and(|p| p.active_name.is_some() && !p.blocked && p.comparing.is_none())
    }

    pub fn tooltip(&self, app_name: &str) -> String {
        let eq = self.eq_line();
        words::tooltip(app_name, self.playing.as_ref().map(|p| p.name.as_str()).zip(eq.as_deref()))
    }
}

fn playing_of(sw: &Switcher, key: &str) -> Playing {
    let rec = sw.device_record(key);
    let profiles = rec
        .as_ref()
        .map(|r| {
            r.profiles
                .iter()
                .map(|id| Profile { id: id.clone(), name: sw.profile_name(id).unwrap_or_default() })
                .collect()
        })
        .unwrap_or_default();
    let comparing = sw.compare().filter(|c| c.key == key).map(|c| {
        if !c.matched {
            Level::None
        } else if c.louder {
            Level::Skipped
        } else {
            Level::Same
        }
    });
    // (an "off" at the loudness of the device's last EQ: "same level" only when it is turned down at all)
    let off_level = match sw.off_level(key) {
        None => Level::None,
        Some(o) if o.louder => Level::Skipped,
        Some(o) if o.db != 0.0 => Level::Same,
        Some(_) => Level::None,
    };
    Playing {
        key: key.to_owned(),
        name: switcher::shown(sw.record(key)),
        profiles,
        active: rec.and_then(|r| r.active),
        active_name: sw.eq_name(key).filter(|n| !n.is_empty()),
        blocked: sw.eq_blocked(key),
        comparing,
        off_level,
        plays_a_file: sw.eq_file(key).is_some(),
    }
}

/// The EQ line of any device (app.py eq_text), for a balloon after a choice, a hotkey or another device starting to
/// play; None when the switcher has no record of it.
pub fn eq_text(sw: &Switcher, key: &str) -> Option<String> {
    sw.record(key).filter(|r| !r.is_empty())?;
    Some(playing_of(sw, key).eq_line())
}

/// A balloon about a device's EQ (app.py tray_message(shown(rec), eq_text(rec))): its name as the title, its EQ line
/// as the words.
pub fn eq_notice(sw: &Switcher, key: &str) -> Option<switcher::compare::Notice> {
    let text = eq_text(sw, key)?;
    Some(switcher::compare::Notice { title: switcher::shown(sw.record(key)), text })
}

/// The menu's items, top to bottom (app.py build_menu), with the app's shown name (the program's, names.rs) in Open
/// and Exit.
pub fn items(state: &TrayState, app_name: &str) -> Vec<Item> {
    let mut m = vec![Item { default: true, ..Item::command(&format!("Open {app_name}"), Action::Open) }];
    m.push(Item::of(Kind::Separator, ""));
    match &state.playing {
        Some(p) => {
            m.push(Item::of(Kind::Heading, &p.name));
            let choose = |profile: Option<&Profile>| Action::Choose {
                device: p.key.clone(),
                profile: profile.map(|x| x.id.clone()),
            };
            m.push(Item { ticked: p.active.is_none(), ..Item::command("Off", choose(None)) });
            for profile in &p.profiles {
                let ticked = p.active.as_ref() == Some(&profile.id);
                m.push(Item { ticked, ..Item::command(&profile.name, choose(Some(profile))) });
            }
            if p.profiles.is_empty() {
                m.push(Item::command("Add a profile", Action::AddProfile { device: p.key.clone() }));
            }
            // (the on/off hotkey's act, apart from the group of EQs: shown while a profile plays or off to compare)
            if p.comparing.is_some() || p.plays_a_file {
                m.push(Item::of(Kind::Separator, ""));
                m.push(Item {
                    end: state.onoff_hotkey.clone(),
                    ticked: p.comparing.is_some(),
                    ..Item::command("EQ off, to compare", Action::Compare)
                });
            }
        }
        None => m.push(Item::of(Kind::Note, "No active device")),
    }
    m.push(Item::of(Kind::Separator, ""));
    m.push(Item::command(&format!("Exit {app_name}"), Action::Exit));
    for (place, item) in m.iter_mut().enumerate() {
        if item.action.is_some() {
            item.id = place as u32 + 1;
        }
    }
    m
}

/// The action of a menu id that Windows gave back (0: nothing chosen), from the items the menu was built with.
pub fn action_of(items: &[Item], id: u32) -> Option<Action> {
    if id == 0 {
        return None;
    }
    items.iter().find(|i| i.id == id).and_then(|i| i.action.clone())
}
