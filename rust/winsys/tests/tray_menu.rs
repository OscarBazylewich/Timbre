//! The tray's menu, words and look without a window (tests\ui\test_window_rules.py's, test_app.py's and
//! test_onoff_hotkey.py's tray checks, their names kept, and spike S7's model checks): the items built from the
//! switcher's state on a stand-in APO folder and devices, the tooltip and its cuts, and single items drawn into
//! pictures of their own (no window: nothing shows).

use std::path::{Path, PathBuf};

use base::files;
use base::pyjson::Value;
use switcher::devices::ACTIVE;
use switcher::{Apo, Endpoint, StandIn, Switcher};
use testkit::checks;
use winsys::registry::{self, Hive};
use winsys::tray::menu::{self, eq_notice, eq_text};
use winsys::tray::theme::{self, DARK, LIGHT, Rgb};
use winsys::tray::words::{self, cut, eq_line, tooltip};
use winsys::tray::{
    Action, Assets, Config, Item, Kind, Level, Mode, POPPINS, Playing, Profile, Tray, TrayState, icon, item_picture,
};

const KEY: &str = "Headset|EarPods";
const MINE: &[u8] =
    b"Preamp: -4 dB\r\nFilter 1: ON PK Fc 100 Hz Gain 6 dB Q 0.7\r\nFilter 2: ON PK Fc 3000 Hz Gain -4 dB Q 2\r\n";

fn put(path: &Path, bytes: &[u8]) -> PathBuf {
    files::write_atomic(path, bytes).expect("a test's file");
    path.to_path_buf()
}

/// tests\ui\conftest.py's devices_window, without the window: a stand-in APO folder, the headset playing, and
/// "Mine" on it (quieter than no EQ, so "off" is matched to it).
struct Setup {
    top: PathBuf,
    devices: StandIn,
    sw: Switcher,
}

fn setup(name: &str) -> Setup {
    let top = testkit::session().folder(name);
    let conf = top.join("apo").join("config");
    files::make_folder(&conf).expect("the stand-in APO folder");
    put(&conf.join("config.txt"), testkit::apo::CONFIG);
    put(&conf.join("EarPods.txt"), testkit::apo::EARPODS);
    let devices = StandIn::new(vec![Endpoint::new("{5}", "Headset", "EarPods", ACTIVE, true)], Some("{5}"));
    let mut sw = Switcher::new(&top.join("settings.json"), Apo::new(Some(conf), None), Box::new(devices.clone()))
        .expect("the switcher starts");
    sw.add_to_apo(false).expect("AutoEQ Studio's line in config.txt");
    let mine = put(&top.join("Mine.txt"), MINE);
    let pid = sw.import_profile(&mine, Some("Mine")).expect("Mine imported");
    sw.add_to_device(KEY, &pid, true, None, false).expect("Mine on the headset");
    Setup { top, devices, sw }
}

impl Setup {
    /// A profile of these words, imported and switched on.
    fn on(&mut self, name: &str, text: &[u8]) -> String {
        let path = put(&self.top.join(format!("{name}.txt")), text);
        let pid = self.sw.import_profile(&path, Some(name)).expect("imported");
        self.sw.add_to_device(KEY, &pid, true, None, false).expect("switched on");
        pid
    }

    fn state(&self) -> TrayState {
        TrayState::of(&self.sw)
    }
}

/// The menu's items as the app shows them (its name from names.rs).
fn items(state: &TrayState) -> Vec<Item> {
    menu::items(state, "AutoEQ Studio")
}

fn texts(m: &[Item]) -> Vec<String> {
    m.iter().map(|i| if i.kind == Kind::Separator { "-".into() } else { i.text.clone() }).collect()
}

fn item<'a>(m: &'a [Item], text: &str) -> Option<&'a Item> {
    m.iter().find(|i| i.text == text)
}

#[test]
fn the_tray_menu_open_first_quit_last() {
    let mut c = checks();
    let s = setup("open first");
    let m = items(&s.state());
    let default: Vec<&str> = m.iter().filter(|i| i.default).map(|i| i.text.as_str()).collect();
    c.check(
        "tray: Open AutoEQ Studio first and in bold (the icon's own click, as Windows' tray menus), Quit alone at the \
         end",
        m.first().map(|i| i.text.as_str()) == Some("Open AutoEQ Studio")
            && default == ["Open AutoEQ Studio"]
            && m.last().map(|i| i.text.as_str()) == Some("Exit AutoEQ Studio")
            && m.get(m.len() - 2).is_some_and(|i| i.kind == Kind::Separator),
        &texts(&m),
    );
    c.check(
        "tray: the menu has 1.7.17's items in its order from the switcher: the playing device's name as a heading, \
         Off and its EQs, “EQ off, to compare” apart with the on/off hotkey, a choice naming the device and the \
         profile",
        texts(&m)
            == [
                "Open AutoEQ Studio",
                "-",
                "Headset (EarPods)",
                "Off",
                "Mine",
                "-",
                "EQ off, to compare",
                "-",
                "Exit AutoEQ Studio",
            ]
            && m[2].kind == Kind::Heading
            && m[6].end == "Ctrl+Alt+Space"
            && matches!(&m[4].action, Some(Action::Choose { device, profile: Some(_) }) if device == KEY)
            && m[3].action == Some(Action::Choose { device: KEY.into(), profile: None }),
        &texts(&m),
    );
    let renamed = menu::items(&s.state(), "AutoEQ Test");
    c.check(
        "tray: the menu's Open and Exit name the app by the name the program gives (names.rs: a new name is one \
         change)",
        renamed.first().map(|i| i.text.as_str()) == Some("Open AutoEQ Test")
            && renamed.last().map(|i| i.text.as_str()) == Some("Exit AutoEQ Test"),
        &texts(&renamed),
    );
}

#[test]
fn the_tray_texts() {
    let mut c = checks();
    let mut s = setup("tray texts");
    s.sw.compare_toggle(Some(KEY)).expect("off to compare");
    let tip = s.state().tooltip("AutoEQ Studio");
    s.sw.compare_toggle(Some(KEY)).expect("back on");
    s.sw.set_onoff_matched(false).expect("not level-matched");
    s.sw.compare_toggle(Some(KEY)).expect("off to compare, unmatched");
    let plain = eq_text(&s.sw, KEY);
    c.check(
        "tray: the icon's tooltip has the device and its EQ on lines of their own, and an EQ off to compare uses the \
         survey's words",
        tip == "AutoEQ Studio\nHeadset (EarPods)\nCompare: EQ off (same level)"
            && plain.as_deref() == Some("Compare: EQ off"),
        &(tip, plain),
    );
}

#[test]
fn an_eq_that_cant_play_is_not_called_on() {
    let mut c = checks();
    let mut s = setup("not playing");
    let look = |s: &Setup| {
        let state = s.state();
        (
            state.icon_on(),
            state.eq_line().unwrap_or_default(),
            eq_notice(&s.sw, KEY).map(|n| n.text).unwrap_or_default(),
        )
    };
    let not = || (false, "EQ not playing. See Devices.".to_owned(), "EQ not playing. See Devices.".to_owned());
    let linked = look(&s);
    s.sw.remove_from_apo().expect("its line out of config.txt");
    let unlinked = look(&s);
    s.sw.compare_toggle(Some(KEY)).expect("off to compare");
    let comparing = look(&s);
    let back = s.sw.on_onoff().map(|n| n.text);
    s.sw.set_active(KEY, None).expect("Off");
    let off = look(&s);
    s.sw.add_to_apo(false).expect("its line in config.txt again");
    s.on("Second", MINE);
    let again = look(&s);
    s.devices.change(|e| *e = vec![Endpoint::new("{5}", "Headset", "EarPods", ACTIVE, false)]);
    s.sw.refresh(true).expect("the devices read again");
    let no_apo = look(&s);
    c.check(
        "tray: an EQ that can't play (config.txt doesn't include the app, or Equalizer APO isn't on the device) has the \
         grey icon, and the tooltip and the notifications say “EQ not playing. See Devices.”; an EQ off, or off to \
         compare, still says so",
        linked == (true, "EQ: Mine".to_owned(), "EQ: Mine".to_owned())
            && unlinked == not()
            && comparing.1 == "Compare: EQ off (same level)"
            && back.as_deref() == Some("EQ not playing. See Devices.")
            && off.1 == "EQ off (same level)"
            && again == (true, "EQ: Second".to_owned(), "EQ: Second".to_owned())
            && no_apo == not(),
        &(linked, unlinked, comparing, back, off, again, no_apo),
    );
}

#[test]
fn a_level_match_that_was_skipped_is_not_called_the_same_level() {
    let mut c = checks();
    let mut s = setup("level skipped");
    s.on("Loud", b"Filter 1: ON PK Fc 1000 Hz Gain 6 dB Q 0.7\r\n");
    s.sw.compare_toggle(Some(KEY)).expect("off to compare");
    let skipped = (s.sw.compare_bar().unwrap_or_default(), eq_text(&s.sw, KEY).unwrap_or_default());
    s.sw.compare_toggle(Some(KEY)).expect("back on");
    s.on("Flat", b"Preamp: 0 dB\r\n");
    s.sw.compare_toggle(Some(KEY)).expect("off to compare");
    let same = (s.sw.compare_bar().unwrap_or_default(), eq_text(&s.sw, KEY).unwrap_or_default());
    c.check(
        "compare: an EQ louder than no EQ (the level match skipped) is said so in the bar and in the tray, not \
         “same level”",
        skipped.0.contains("level match skipped to avoid clipping")
            && !skipped.0.contains("same level")
            && skipped.1 == "Compare: EQ off (level match skipped)",
        &skipped,
    );
    c.check(
        "compare: an EQ as loud as no EQ still says “same level”",
        same.0.contains("same level") && same.1 == "Compare: EQ off (same level)",
        &same,
    );
}

#[test]
fn the_trays_add_a_profile_asks_for_devices_on_the_playing_device() {
    let mut c = checks();
    let s = setup("add a profile");
    let mut state = s.state();
    if let Some(p) = state.playing.as_mut() {
        p.profiles.clear();
        p.active = None;
        p.active_name = None;
        p.plays_a_file = false;
    }
    let m = items(&state);
    let add = item(&m, "Add a profile");
    c.check(
        "tray: Add a profile, under the playing device when it has no profiles, asks for Devices on that device (the \
         tray's half of test_the_trays_add_a_profile_opens_devices_on_the_playing_device; Devices' half is the \
         window's), its words without “…” (the owner's chosen change)",
        texts(&m)[2..5] == ["Headset (EarPods)", "Off", "Add a profile"]
            && add.and_then(|a| menu::action_of(&m, a.id)) == Some(Action::AddProfile { device: KEY.into() }),
        &texts(&m),
    );
}

#[test]
fn the_tray_menu_item() {
    let mut c = checks();
    let mut s = setup("tray menu item");
    let m = items(&s.state());
    let at = m.iter().position(|i| i.text == "EQ off, to compare");
    let before = at.map(|i| (m[i].reader_text(), m[i].action.clone(), m[i].ticked));
    // (what the app does for the item: the on/off hotkey's act, on the device playing)
    let notice = s.sw.on_onoff();
    let after = items(&s.state()).into_iter().find(|i| i.text == "EQ off, to compare").map(|i| i.ticked);
    let compare_on = s.sw.compare().is_some_and(|c| c.key == KEY);
    s.sw.compare_end();
    c.check(
        "onoff: the tray menu has “EQ off for now, to compare” with the key beside it; chosen, the device's EQ is off \
         for now and the item ticked",
        before == Some(("EQ off, to compare\tCtrl+Alt+Space".to_owned(), Some(Action::Compare), false))
            && compare_on
            && after == Some(true),
        &(before, notice, compare_on, after),
    );
    c.check(
        "onoff: a line in the tray menu sets “EQ off, to compare” apart from the device's EQs",
        at.is_some_and(|i| i > 0 && m[i - 1].kind == Kind::Separator),
        &texts(&m),
    );
}

#[test]
fn the_tray_marks_its_eq_with_a_tick() {
    let mut c = checks();
    let mut s = setup("the tick");
    let second = s.on("Second", MINE);
    let m = items(&s.state());
    let ticked: Vec<&str> = m.iter().filter(|i| i.ticked).map(|i| i.text.as_str()).collect();
    s.sw.compare_toggle(Some(KEY)).expect("off to compare");
    let comparing: Vec<String> = items(&s.state()).into_iter().filter(|i| i.ticked).map(|i| i.text).collect::<Vec<_>>();
    s.sw.compare_end();
    s.sw.set_active(KEY, None).expect("Off");
    let off: Vec<String> = items(&s.state()).into_iter().filter(|i| i.ticked).map(|i| i.text).collect();
    // (the tick drawn at the right, in the accent's text colour)
    let tick = assets();
    let chosen = Item { ticked: true, ..m.iter().find(|i| i.text == "Second").cloned().expect("its item") };
    let drawn = item_picture(&tick, &chosen, Mode::Light, 1.0, false).ok();
    let right_side = drawn.as_ref().map(|(w, h, rgba)| {
        let accent = [LIGHT.chosen.0, LIGHT.chosen.1, LIGHT.chosen.2];
        let near = |p: [u8; 3]| p.iter().zip(accent).all(|(a, b)| (*a as i32 - b as i32).abs() <= 40);
        let count = |x0: u32, x1: u32| {
            (0..*h)
                .flat_map(|y| (x0..x1).map(move |x| (x, y)))
                .filter(|&(x, y)| {
                    let i = ((y * w + x) * 4) as usize;
                    near([rgba[i], rgba[i + 1], rgba[i + 2]])
                })
                .count()
        };
        (count(*w - 30, *w), count(0, *w - 30))
    });
    c.check(
        "tray: the device's EQs are one group, its chosen one ticked at the right in the accent's text colour (demo \
         J's tray menu, in place of 1.7.17's dot: plan 6.2, I3 q17); “EQ off, to compare” is ticked only while off",
        ticked == ["Second"]
            && comparing == ["Second", "EQ off, to compare"]
            && off == ["Off"]
            && right_side.is_some_and(|(right, words)| right > 4 && words > 20)
            && !second.is_empty(),
        &(ticked, comparing, off, right_side),
    );
}

#[test]
fn a_device_that_is_off_says_how_off_plays() {
    let mut c = checks();
    let mut s = setup("off level");
    s.sw.set_active(KEY, None).expect("Off");
    let matched = eq_text(&s.sw, KEY);
    let notice = eq_notice(&s.sw, KEY);
    s.sw.set_onoff_matched(false).expect("not level-matched");
    let plain = eq_text(&s.sw, KEY);
    let state = s.state();
    // (a last EQ as loud as no EQ: "off" plays it at 0 dB, nothing turned down, so no "same level")
    s.sw.set_onoff_matched(true).expect("level-matched");
    s.on("Flat", b"Preamp: 0 dB\r\n");
    s.sw.set_active(KEY, None).expect("Off");
    let flat = (s.sw.off_level(KEY).map(|o| (o.db, o.louder)), eq_text(&s.sw, KEY));
    c.check(
        "tray: a device that is Off with “Match loudness when EQ is off” says “EQ off (same level)” (the tray's half \
         of test_devices_says_how_off_plays), and a plain “EQ off” when its last EQ is as loud as none or the setting \
         is unticked; no “EQ off, to compare” and the grey icon while Off; a balloon about it has the device as its \
         title",
        matched.as_deref() == Some("EQ off (same level)")
            && plain.as_deref() == Some("EQ off")
            && flat == (Some((0.0, false)), Some("EQ off".to_owned()))
            && notice.as_ref().is_some_and(|n| n.title == "Headset (EarPods)" && n.text == "EQ off (same level)")
            && !state.icon_on()
            && items(&state).iter().all(|i| i.text != "EQ off, to compare"),
        &(matched, plain, notice, flat),
    );
}

#[test]
fn nothing_playing_and_the_settings_read() {
    let mut c = checks();
    let mut s = setup("nothing playing");
    s.sw.set("onoff_hotkey", Value::from(""), false).expect("no on/off hotkey");
    s.sw.set("notify", Value::Bool(false), false).expect("notices off");
    let quiet = s.state();
    let compare_item = items(&quiet).into_iter().find(|i| i.text == "EQ off, to compare").map(|i| i.reader_text());
    let nothing = TrayState { playing: None, onoff_hotkey: String::new(), notify: true };
    let m = items(&nothing);
    c.check(
        "tray: with nothing playing the menu says “No active device” (not choosable) and the tooltip says it; the \
         on/off hotkey's column is empty without a key, and Settings' notices tick is read",
        texts(&m) == ["Open AutoEQ Studio", "-", "No active device", "-", "Exit AutoEQ Studio"]
            && m[2].kind == Kind::Note
            && m[2].action.is_none()
            && nothing.tooltip("AutoEQ Studio") == "AutoEQ Studio\nNo active device"
            && !nothing.icon_on()
            && compare_item.as_deref() == Some("EQ off, to compare")
            && !quiet.notify
            && setup("notices on").state().notify,
        &(texts(&m), compare_item, quiet.notify),
    );
}

// ---------------------------------------------------------------- the model (spike S7)

fn profile(id: &str, name: &str) -> Profile {
    Profile { id: id.into(), name: name.into() }
}

fn headphones(active: Option<&str>, comparing: Option<Level>) -> TrayState {
    let profiles = vec![profile("p1", "Truthear GATe (Diffuse field)"), profile("p2", "Truthear GATe (HMS II.3)")];
    let active_name = profiles.iter().find(|p| Some(p.id.as_str()) == active).map(|p| p.name.clone());
    TrayState {
        playing: Some(Playing {
            key: "fiio".into(),
            name: "Headphones (FiiO KA17)".into(),
            profiles,
            active: active.map(String::from),
            active_name,
            blocked: false,
            comparing,
            off_level: Level::None,
            plays_a_file: active.is_some(),
        }),
        onoff_hotkey: "Ctrl+Alt+Space".into(),
        notify: true,
    }
}

#[test]
fn ids_map_back_to_their_actions_and_a_profile_gone_reads_as_off() {
    let mut c = checks();
    let full = items(&headphones(Some("p1"), None));
    let each = full.iter().filter(|i| i.action.is_some()).all(|i| menu::action_of(&full, i.id) == i.action);
    let ids: std::collections::BTreeSet<u32> = full.iter().filter(|i| i.action.is_some()).map(|i| i.id).collect();
    c.check(
        "tray: each item that acts has its own id, mapped back to its action; 0 is nothing chosen and the items that \
         can't be chosen",
        each && ids.len() == full.iter().filter(|i| i.action.is_some()).count()
            && full.iter().all(|i| (i.id == 0) == i.action.is_none())
            && menu::action_of(&full, 0).is_none(),
        &texts(&full),
    );
    let mut gone = headphones(None, None);
    if let Some(p) = gone.playing.as_mut() {
        p.active = Some("p9".into());
        p.plays_a_file = false;
    }
    let m = items(&gone);
    c.check(
        "tray: an EQ whose profile is gone reads as “EQ off” with the grey icon and nothing ticked, as 1.7.17's group",
        !gone.icon_on()
            && gone.tooltip("AutoEQ Studio") == "AutoEQ Studio\nHeadphones (FiiO KA17)\nEQ off"
            && m.iter().all(|i| !i.ticked)
            && m.iter().all(|i| i.text != "EQ off, to compare"),
        &texts(&m),
    );
    let mut rb = headphones(Some("p1"), None);
    if let Some(p) = rb.playing.as_mut() {
        p.name = "R&B Headphones".into();
        p.profiles = vec![profile("p1", "Bass & Treble"), profile("p2", "R&B")];
    }
    rb.onoff_hotkey = "Ctrl+&".into();
    let m = items(&rb);
    let reader: Vec<String> = m.iter().map(Item::reader_text).collect();
    c.check(
        "tray: an item's words reach Windows with each “&” doubled (a single one is Windows' mark of the item's key) \
         and are drawn as they are",
        reader[2..6] == ["R&&B Headphones", "Off", "Bass && Treble", "R&&B"]
            && reader[7] == "EQ off, to compare\tCtrl+&&"
            && m[4].text == "Bass & Treble",
        &reader,
    );
}

#[test]
fn the_tray_says_1717s_words_and_cuts_them_at_whole_letters() {
    let mut c = checks();
    c.check(
        "tray: the EQ line says 1.7.17's words: “EQ: <profile>”, “EQ off” with how off plays, “Compare: EQ off” with \
         the level match made or skipped",
        eq_line(Some("Truthear GATe (Diffuse field)"), None, Level::None) == "EQ: Truthear GATe (Diffuse field)"
            && eq_line(None, None, Level::Same) == "EQ off (same level)"
            && eq_line(None, None, Level::Skipped) == "EQ off (level match skipped)"
            && eq_line(None, None, Level::None) == "EQ off"
            && eq_line(Some("x"), Some(Level::Same), Level::None) == "Compare: EQ off (same level)"
            && eq_line(Some("x"), Some(Level::None), Level::None) == "Compare: EQ off"
            && tooltip("AutoEQ Studio", None) == "AutoEQ Studio\nNo active device"
            && words::RUNNING_IN_THE_TRAY
                == (
                    "Running in the system tray",
                    "Device EQs remain active. Right-click the tray icon to switch EQs or quit.",
                )
            && words::PICTURE_CAPTURED == "Graph screenshot captured"
            && words::ready_in_the_tracer("Tangzu XuanWu Gate") == "“Tangzu XuanWu Gate” is ready in the tracer",
        &eq_line(None, None, Level::Same),
    );
    let units = |s: &str| s.encode_utf16().count();
    let end = |text: String| -> String {
        String::from_utf16(&cut(&text, words::TIP_UNITS)).expect("whole code points").trim_start_matches('a').to_owned()
    };
    let headphones_emoji = end(format!("{}\u{1F3A7}", "a".repeat(126)));
    let flag = end(format!("{}\u{1F1EB}\u{1F1F7}", "a".repeat(124)));
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let family_short = end(format!("{}{family}", "a".repeat(123)));
    let family_fits = end(format!("{}{family}", "a".repeat(119)));
    let skin = end(format!("{}\u{1F44D}\u{1F3FD}", "a".repeat(124)));
    c.check(
        "tray: words longer than Windows' room are cut at the end of a whole letter or emoji (UAX #29's grapheme \
         clusters): an emoji, a flag, a family, a skin tone go whole or not at all (1.7.17's Qt left half of one)",
        headphones_emoji.is_empty()
            && flag.is_empty()
            && family_short.is_empty()
            && family_fits == family
            && skin.is_empty()
            && units(&String::from_utf16_lossy(&cut(&format!("{}\u{1F3A7}", "a".repeat(125)), words::TIP_UNITS)))
                == 127
            && cut("abc", 2) == "ab".encode_utf16().collect::<Vec<_>>()
            && (words::TIP_UNITS, words::TITLE_UNITS, words::INFO_UNITS) == (127, 63, 255),
        &(headphones_emoji, flag, family_short, family_fits, skin),
    );
    let mut field = [7u16; 4];
    words::fill(&mut field, &[1, 2, 3, 4, 5]);
    c.check("tray: a field of Windows' gets its words and its NUL", field == [1, 2, 3, 0], &field);
}

// ---------------------------------------------------------------- the look

/// G5's icon pictures (rust\app\icons), given as the program gives them, and the built-in fonts.
fn assets() -> Assets {
    let icons = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("app").join("icons");
    let pictures = icon::SIZES
        .iter()
        .flat_map(|&size| [(size, true, "blue"), (size, false, "grey")])
        .map(|(size, on, colour)| {
            (size, on, std::fs::read(icons.join(format!("{colour}-{size}.png"))).expect("G5's icon pictures"))
        })
        .collect();
    Assets::new(pictures)
}

/// How much of a row is dark (test_app.py's ink: pixels whose darkest channel is under 110).
fn ink((w, h, rgba): &(u32, u32, Vec<u8>)) -> usize {
    (0..w * h).filter(|i| rgba[(*i * 4) as usize..][..3].iter().min().is_some_and(|m| *m < 110)).count()
}

#[test]
fn the_tray_menus_headings_readable() {
    let mut c = checks();
    let a = assets();
    let m = items(&headphones(Some("p1"), None));
    let head = m.iter().find(|i| i.kind == Kind::Heading).cloned().expect("the heading");
    let drawn = item_picture(&a, &head, Mode::Light, 1.0, false).ok();
    let darkest =
        drawn.as_ref().map(|(_, _, rgba)| rgba.as_chunks::<4>().0.iter().map(|p| p[0].min(p[1]).min(p[2])).min());
    let muted = LIGHT.ink2.0;
    c.check(
        "tray: the menu's headings (the device playing, the EQ being tried) in the readable secondary colour, not the \
         grey of an item that can't be chosen",
        darkest.flatten().is_some_and(|d| (d as i32 - muted as i32).abs() <= 12),
        &(darkest, muted),
    );
    let open = m[0].clone();
    let plain = Item { default: false, ..open.clone() };
    let heavy = item_picture(&a, &open, Mode::Light, 1.0, false).map(|p| ink(&p)).unwrap_or(0);
    let light = item_picture(&a, &plain, Mode::Light, 1.0, false).map(|p| ink(&p)).unwrap_or(0);
    c.check(
        "tray: Open AutoEQ Studio first, the menu's default (the icon's own click), its words heavier than a plain \
         item's",
        m[0].text == "Open AutoEQ Studio" && m[0].default && heavy as f64 > 1.15 * light as f64 && light > 0,
        &(heavy, light),
    );
}

#[test]
fn the_menu_is_drawn_in_the_demos_colours_with_poppins() {
    let mut c = checks();
    let a = assets();
    let m = items(&headphones(Some("p1"), None));
    let off = m.iter().find(|i| i.text == "Off").cloned().expect("Off");
    let mut got = Vec::new();
    for (mode, colours) in [(Mode::Light, LIGHT), (Mode::Dark, DARK)] {
        for hot in [false, true] {
            let back = if hot { colours.hover } else { colours.menu };
            let p = item_picture(&a, &off, mode, 1.25, hot).ok();
            let share = p.as_ref().map(|(w, h, rgba)| {
                let near = rgba.as_chunks::<4>().0.iter().filter(|q| {
                    q[..3].iter().zip([back.0, back.1, back.2]).all(|(x, y)| (*x as i32 - y as i32).abs() <= 2)
                });
                near.count() as f64 / (w * h) as f64
            });
            got.push((mode.name(), hot, p.as_ref().map(|(w, h, _)| (*w, *h)), share));
        }
    }
    let poppins = winsys::tray::item_fonts(&a);
    c.check(
        "tray: an item is drawn in the page's colours (--menu, and --subtle-hover under the pointer), light and dark, \
         32 px rows (40 at 125 %) at least 178 px wide, in the page's Poppins (Segoe UI without its files)",
        got.iter().all(|(_, _, size, share)| {
            size.is_some_and(|(w, h)| h == 40 && w >= 222) && share.is_some_and(|s| s > 0.8)
        }) && poppins == ("Poppins", None)
            && winsys::tray::item_fonts(&Assets::default()).0 == "Segoe UI",
        &(got, poppins),
    );
}

#[test]
fn the_trays_pictures_and_fonts_are_built_into_the_program() {
    let mut c = checks();
    let fonts = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("web").join("src").join("theme");
    let page = ["Poppins-Regular.woff2", "Poppins-SemiBold.woff2"]
        .map(|f| std::fs::read(fonts.join("fonts").join(f)).unwrap_or_default());
    let given = Assets::new(Vec::new());
    c.check(
        "tray: the menu's Poppins is built into the program from the page's own files (web\\src\\theme\\fonts, no \
         second copy, no folder read when the app runs)",
        POPPINS == [page[0].as_slice(), page[1].as_slice()]
            && !page[0].is_empty()
            && given.font_files() == POPPINS
            && winsys::tray::item_fonts(&given) == ("Poppins", None),
        &(POPPINS.map(<[u8]>::len), page.map(|p| p.len())),
    );
    let (tx, _rx) = std::sync::mpsc::channel();
    let cfg =
        Config { app_name: "AutoEQ Studio".into(), mode: None, assets: std::sync::Arc::new(given), desktop: None };
    let nothing = TrayState { playing: None, onoff_hotkey: String::new(), notify: false };
    let refused = Tray::start(cfg, nothing, tx).err().map(|e| (e.kind(), e.to_string()));
    let blocked = base::guard::take_blocked("tray");
    let full = assets();
    c.check(
        "tray: a tray without the icon's pictures (blue and grey, given by the program) is refused at its start, \
         before any window",
        refused.as_ref().is_some_and(|(kind, _)| *kind == std::io::ErrorKind::InvalidInput)
            && blocked.is_empty()
            && full.has_icons()
            && full.icons.len() == 18,
        &(refused, blocked.len()),
    );
}

#[test]
fn the_menus_colours_keep_their_contrast_and_follow_windows_app_mode() {
    let mut c = checks();
    fn ratio(a: Rgb, b: Rgb) -> f64 {
        let lum = |c: Rgb| {
            let ch = |v: u8| {
                let v = v as f64 / 255.0;
                if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * ch(c.0) + 0.7152 * ch(c.1) + 0.0722 * ch(c.2)
        };
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }
    let mut low = Vec::new();
    for (name, c) in [("light", LIGHT), ("dark", DARK)] {
        for (what, ink) in [("ink", c.ink), ("ink2", c.ink2), ("chosen", c.chosen)] {
            for (on, bg) in [("menu", c.menu), ("hover", c.hover)] {
                if ratio(ink, bg) < 4.5 {
                    low.push(format!("{name}: {what} on {on} is {:.2}:1", ratio(ink, bg)));
                }
            }
        }
    }
    c.check("tray: every word of the menu keeps 4.5:1 on its row, light and dark", low.is_empty(), &low);
    let reg = registry::StandIn::new();
    let none = theme::windows_mode(&reg);
    reg.put_dword(Hive::CurrentUser, theme::APP_MODE_KEY, theme::APP_MODE_VALUE, 0);
    let dark = theme::windows_mode(&reg);
    reg.put_dword(Hive::CurrentUser, theme::APP_MODE_KEY, theme::APP_MODE_VALUE, 1);
    let light = theme::windows_mode(&reg);
    let contrast = theme::contrast_on();
    c.check(
        "tray: the menu follows Windows' app mode (AppsUseLightTheme 0: dark; 1 or missing: light), read only, and a \
         contrast theme's colours when one is on",
        if contrast {
            [none, dark, light] == [Mode::Contrast; 3]
        } else {
            [none, dark, light] == [Mode::Light, Mode::Dark, Mode::Light]
        } && Rgb(0x12, 0x34, 0x56).colorref() == 0x0056_3412,
        &(none, dark, light, contrast),
    );
}
