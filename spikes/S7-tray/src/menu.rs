//! The tray menu's model: the items 1.7.17's app.py build_menu makes from the playing device, in the order and with
//! the words it has (SH-TR-05 to 12), as plain data that the drawing (draw.rs) and the checks read. Built anew at
//! each opening. The one word that changes is the owner's chosen change: no "…" after a menu item's name, so
//! "Add a profile" (plan 6.2, I1 q9). The EQ in use gets a tick at the right, as demo J's tray menu (plan 6.2,
//! I3 q17), in place of 1.7.17's dot.

use crate::words::Level;

/// What a chosen item asks of the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// "Open AutoEQ Studio": the window in front.
    Open,
    /// "Off" (None) or a profile of the playing device, by its place in the device's list.
    Choose(Option<usize>),
    /// "Add a profile": Devices, on the playing device.
    AddProfile,
    /// "EQ off, to compare": what the on/off hotkey does.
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
}

impl Item {
    fn of(kind: Kind, text: &str) -> Item {
        Item { kind, text: text.to_owned(), end: String::new(), default: false, ticked: false, action: None }
    }

    fn command(text: &str, action: Action) -> Item {
        Item { action: Some(action), ..Item::of(Kind::Command, text) }
    }

    /// The menu item's id for Windows (TrackPopupMenu gives it back): never 0, which means "nothing chosen".
    pub fn id(&self) -> u32 {
        match self.action {
            None => 0,
            Some(Action::Open) => 1,
            Some(Action::Choose(None)) => 2,
            Some(Action::Choose(Some(i))) => 3 + i as u32,
            Some(Action::AddProfile) => 0xF001,
            Some(Action::Compare) => 0xF002,
            Some(Action::Exit) => 0xF003,
        }
    }

    /// The words a screen reader reads, and Windows keeps with the item: the hotkey after a tab, as a menu's
    /// shortcut column (Windows' menus and MSAA split it there).
    pub fn reader_text(&self) -> String {
        if self.end.is_empty() { self.text.clone() } else { format!("{}\t{}", self.text, self.end) }
    }
}

/// The playing device as the tray sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct Playing {
    /// Its shown name (nickname, else Windows' name and connection).
    pub name: String,
    pub profiles: Vec<String>,
    /// The profile in use, by its place; None: Off.
    pub active: Option<usize>,
    /// Off to compare, and how its level was matched.
    pub comparing: Option<Level>,
    /// How "off" plays when the EQ is Off (Match loudness when EQ is off).
    pub off_level: Level,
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
        let p = self.playing.as_ref()?;
        let name = p.active.and_then(|i| p.profiles.get(i)).map(String::as_str);
        Some(crate::words::eq_line(name, p.comparing, p.off_level))
    }

    /// Blue while the playing device has an EQ on and is not off to compare (SH-TR-01).
    pub fn icon_on(&self) -> bool {
        self.playing.as_ref().is_some_and(|p| p.active.is_some() && p.comparing.is_none())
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
            m.push(Item { ticked: p.active.is_none(), ..Item::command("Off", Action::Choose(None)) });
            for (i, name) in p.profiles.iter().enumerate() {
                m.push(Item { ticked: p.active == Some(i), ..Item::command(name, Action::Choose(Some(i))) });
            }
            if p.profiles.is_empty() {
                m.push(Item::command("Add a profile", Action::AddProfile));
            }
            // (the on/off hotkey's act, apart from the group of EQs: shown while an EQ is on or off to compare)
            if p.comparing.is_some() || p.active.is_some() {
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
    m
}

/// The action of a menu id that Windows gave back (0: nothing chosen).
pub fn action_of(items: &[Item], id: u32) -> Option<Action> {
    if id == 0 {
        return None;
    }
    items.iter().find(|i| i.id() == id).and_then(|i| i.action)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headphones(active: Option<usize>, comparing: Option<Level>) -> TrayState {
        TrayState {
            playing: Some(Playing {
                name: "Headphones (FiiO KA17)".into(),
                profiles: vec!["Truthear GATe (Diffuse field)".into(), "Truthear GATe (HMS II.3)".into()],
                active,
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
        let m = items(&headphones(Some(0), None));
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
        let m = items(&headphones(Some(1), Some(Level::Same)));
        let ticked: Vec<&str> = m.iter().filter(|i| i.ticked).map(|i| i.text.as_str()).collect();
        assert_eq!(ticked, ["Truthear GATe (HMS II.3)", "EQ off, to compare"]);
        assert!(!headphones(Some(1), Some(Level::Same)).icon_on(), "grey while off to compare");
        assert_eq!(
            headphones(Some(1), Some(Level::Same)).tooltip("AutoEQ Studio"),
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
        assert_eq!(action_of(&m, m[4].id()), Some(Action::AddProfile));
    }

    #[test]
    fn nothing_playing_says_so_and_ids_map_back_to_their_actions() {
        let state = TrayState { playing: None, onoff_hotkey: String::new(), notify: true };
        let m = items(&state);
        assert_eq!(texts(&m), ["Open AutoEQ Studio", "-", "No active device", "-", "Exit AutoEQ Studio"]);
        assert_eq!(m[2].kind, Kind::Note);
        assert_eq!(state.tooltip("AutoEQ Studio"), "AutoEQ Studio\nNo active device");
        let full = items(&headphones(Some(0), None));
        for i in full.iter().filter(|i| i.action.is_some()) {
            assert_eq!(action_of(&full, i.id()), i.action, "{}", i.text);
        }
        assert_eq!(action_of(&full, 0), None, "0 is nothing chosen");
    }
}
