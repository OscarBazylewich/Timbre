//! The tray menu's model: the items 1.7.17's app.py build_menu makes from the playing device, in the order and with
//! the words it has (SH-TR-05 to 12), as plain data that the drawing (draw.rs) and the checks read. Built anew at
//! each opening. The one word that changes is the owner's chosen change: no "…" after a menu item's name, so
//! "Add a profile" (plan 6.2, I1 q9). The EQ in use gets a tick at the right, as demo J's tray menu (plan 6.2,
//! I3 q17), in place of 1.7.17's dot.

use crate::words::Level;

/// What a chosen item asks of the app. A choice names the device and the profile the menu showed, as 1.7.17's
/// build_menu ties each item to both: another device can start playing while the menu is open (the poll, a headset
/// plugged in), and the click must still set the EQ that was shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// "Open AutoEQ Studio": the window in front.
    Open,
    /// "Off" (profile None) or a profile, by the device's key and the profile's id.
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
    /// Its shown name (nickname, else Windows' name and connection).
    pub name: String,
    pub profiles: Vec<Profile>,
    /// The profile in use, by its id; None: Off.
    pub active: Option<String>,
    /// Off to compare, and how its level was matched.
    pub comparing: Option<Level>,
    /// How "off" plays when the EQ is Off (Match loudness when EQ is off).
    pub off_level: Level,
}

impl Playing {
    /// The name of the profile in use: None when Off, or when no profile of the device has its id (a deleted one:
    /// 1.7.17's profile_name gives None for it too, so "EQ off" and the grey icon).
    pub fn active_name(&self) -> Option<&str> {
        let id = self.active.as_deref()?;
        self.profiles.iter().find(|p| p.id == id).map(|p| p.name.as_str())
    }

    /// The device's EQ line (app.py eq_text): the tooltip's last line and a balloon's words.
    pub fn eq_line(&self) -> String {
        crate::words::eq_line(self.active_name(), self.comparing, self.off_level)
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
    /// The EQ line of the playing device (None: nothing plays).
    pub fn eq_line(&self) -> Option<String> {
        self.playing.as_ref().map(Playing::eq_line)
    }

    /// Blue while the playing device has an EQ on and is not off to compare (SH-TR-01).
    pub fn icon_on(&self) -> bool {
        self.playing.as_ref().is_some_and(|p| p.active_name().is_some() && p.comparing.is_none())
    }

    pub fn tooltip(&self, app_name: &str) -> String {
        let eq = self.eq_line();
        crate::words::tooltip(app_name, self.playing.as_ref().map(|p| p.name.as_str()).zip(eq.as_deref()))
    }
}

/// The menu's items, top to bottom (app.py build_menu).
pub fn items(state: &TrayState) -> Vec<Item> {
    let mut m = vec![Item { default: true, ..Item::command("Open AutoEQ Studio", Action::Open) }];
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
            // (the on/off hotkey's act, apart from the group of EQs: shown while an EQ is on or off to compare)
            if p.comparing.is_some() || p.active_name().is_some() {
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
    m.push(Item::command("Exit AutoEQ Studio", Action::Exit));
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

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(id: &str, name: &str) -> Profile {
        Profile { id: id.into(), name: name.into() }
    }

    /// Demo J's device, its profiles with ids as the switcher gives them ("p1", "p2"); `active` by id.
    fn headphones(active: Option<&str>, comparing: Option<Level>) -> TrayState {
        TrayState {
            playing: Some(Playing {
                key: "fiio".into(),
                name: "Headphones (FiiO KA17)".into(),
                profiles: vec![
                    profile("p1", "Truthear GATe (Diffuse field)"),
                    profile("p2", "Truthear GATe (HMS II.3)"),
                ],
                active: active.map(String::from),
                comparing,
                off_level: Level::None,
            }),
            onoff_hotkey: "Ctrl+Alt+Space".into(),
            notify: true,
        }
    }

    fn texts(m: &[Item]) -> Vec<String> {
        m.iter().map(|i| if i.kind == Kind::Separator { "-".into() } else { i.text.clone() }).collect()
    }

    #[test]
    fn the_menu_has_1717s_items_in_its_order() {
        let m = items(&headphones(Some("p1"), None));
        assert_eq!(
            texts(&m),
            [
                "Open AutoEQ Studio",
                "-",
                "Headphones (FiiO KA17)",
                "Off",
                "Truthear GATe (Diffuse field)",
                "Truthear GATe (HMS II.3)",
                "-",
                "EQ off, to compare",
                "-",
                "Exit AutoEQ Studio"
            ]
        );
        assert!(m[0].default && m.iter().filter(|i| i.default).count() == 1, "Open is the one default");
        assert_eq!(m[2].kind, Kind::Heading);
        let ticked: Vec<&str> = m.iter().filter(|i| i.ticked).map(|i| i.text.as_str()).collect();
        assert_eq!(ticked, ["Truthear GATe (Diffuse field)"], "the EQ in use is the one ticked");
        assert_eq!(m[7].end, "Ctrl+Alt+Space", "the on/off hotkey at the right");
        assert_eq!(m[7].reader_text(), "EQ off, to compare\tCtrl+Alt+Space");
    }

    #[test]
    fn off_to_compare_ticks_its_item_and_keeps_the_eq_in_use_ticked() {
        let m = items(&headphones(Some("p2"), Some(Level::Same)));
        let ticked: Vec<&str> = m.iter().filter(|i| i.ticked).map(|i| i.text.as_str()).collect();
        assert_eq!(ticked, ["Truthear GATe (HMS II.3)", "EQ off, to compare"]);
        assert!(!headphones(Some("p2"), Some(Level::Same)).icon_on(), "grey while off to compare");
        assert_eq!(
            headphones(Some("p2"), Some(Level::Same)).tooltip("AutoEQ Studio"),
            "AutoEQ Studio\nHeadphones (FiiO KA17)\nCompare: EQ off (same level)"
        );
    }

    #[test]
    fn off_has_no_compare_item_and_a_device_without_profiles_offers_add_a_profile() {
        let off = items(&headphones(None, None));
        assert!(off.iter().all(|i| i.text != "EQ off, to compare"), "no EQ on: no compare item");
        assert!(off.iter().any(|i| i.text == "Off" && i.ticked));
        let mut none = headphones(None, None);
        none.playing.as_mut().unwrap().profiles.clear();
        let m = items(&none);
        assert_eq!(texts(&m)[2..5], ["Headphones (FiiO KA17)", "Off", "Add a profile"]);
        assert_eq!(action_of(&m, m[4].id), Some(Action::AddProfile { device: "fiio".into() }), "on the device shown");
    }

    #[test]
    fn nothing_playing_says_so_and_ids_map_back_to_their_actions() {
        let state = TrayState { playing: None, onoff_hotkey: String::new(), notify: true };
        let m = items(&state);
        assert_eq!(texts(&m), ["Open AutoEQ Studio", "-", "No active device", "-", "Exit AutoEQ Studio"]);
        assert_eq!(m[2].kind, Kind::Note);
        assert_eq!(state.tooltip("AutoEQ Studio"), "AutoEQ Studio\nNo active device");
        let full = items(&headphones(Some("p1"), None));
        for i in full.iter().filter(|i| i.action.is_some()) {
            assert_eq!(action_of(&full, i.id), i.action, "{}", i.text);
        }
        let ids: std::collections::BTreeSet<u32> = full.iter().filter(|i| i.action.is_some()).map(|i| i.id).collect();
        assert_eq!(ids.len(), full.iter().filter(|i| i.action.is_some()).count(), "each item its own id");
        assert!(full.iter().all(|i| (i.id == 0) == i.action.is_none()), "0 only for items that can't be chosen");
        assert_eq!(action_of(&full, 0), None, "0 is nothing chosen");
    }

    #[test]
    fn a_choice_names_the_device_and_the_profile_its_menu_showed() {
        let shown = items(&headphones(Some("p1"), None));
        let hms = shown.iter().find(|i| i.text == "Truthear GATe (HMS II.3)").map(|i| i.id).unwrap_or(0);
        let off = shown.iter().find(|i| i.text == "Off").map(|i| i.id).unwrap_or(0);
        // (what the app hears for a click, whatever plays by then: the menu's own items say it)
        assert_eq!(action_of(&shown, hms), Some(Action::Choose { device: "fiio".into(), profile: Some("p2".into()) }));
        assert_eq!(action_of(&shown, off), Some(Action::Choose { device: "fiio".into(), profile: None }));
        assert_eq!(action_of(&shown, shown[7].id), Some(Action::Compare), "EQ off, to compare names no device");
    }

    #[test]
    fn an_eq_whose_profile_is_gone_reads_as_off_with_the_grey_icon() {
        let gone = headphones(Some("p9"), None);
        assert!(!gone.icon_on(), "grey: no profile of that id");
        assert_eq!(gone.tooltip("AutoEQ Studio"), "AutoEQ Studio\nHeadphones (FiiO KA17)\nEQ off");
        let m = items(&gone);
        assert!(m.iter().all(|i| !i.ticked), "nothing ticked, as 1.7.17's group: {:?}", texts(&m));
        assert!(m.iter().all(|i| i.text != "EQ off, to compare"), "no EQ on: no compare item");
    }

    #[test]
    fn names_with_an_ampersand_reach_windows_with_it_doubled() {
        let mut rb = headphones(Some("p1"), None);
        let p = rb.playing.as_mut().unwrap();
        p.name = "R&B Headphones".into();
        p.profiles = vec![profile("p1", "Bass & Treble"), profile("p2", "R&B")];
        rb.onoff_hotkey = "Ctrl+&".into();
        let m = items(&rb);
        let words: Vec<String> = m.iter().map(Item::reader_text).collect();
        assert_eq!(words[2..6], ["R&&B Headphones", "Off", "Bass && Treble", "R&&B"]);
        assert_eq!(words[7], "EQ off, to compare\tCtrl+&&");
        assert_eq!(m[4].text, "Bass & Treble", "drawn as it is");
    }
}
