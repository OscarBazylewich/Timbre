//! The tray live (spike S7's checks): the real tray thread, its window, icon, balloons, menu and keys, on a Windows
//! desktop of the check's own with a stand-in taskbar there (tests\desk), so nothing reaches your screen, taskbar,
//! notifications, keys or focus; a watch on your desktop checks that throughout. Skipped, with the reason, where
//! Windows makes no desktop. The icon's pictures are G5's (rust\app\icons), the fonts the page's, built in.

mod desk;

use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use desk::*;
use testkit::checks;
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN, WM_CONTEXTMENU, WM_HOTKEY};
use winsys::hotkey::{OnThread, Registrar, Which, to_windows};
use winsys::tray::{
    Action, Assets, Config, Event, Level, Mode, Playing, Profile, Tray, TrayState, WM_TRAY, icon, words,
};

const NIN_SELECT: u32 = 0x400;
const NIN_KEYSELECT: u32 = 0x401;
const BLUE: [u8; 3] = [0x2f, 0x6f, 0xde];
const GREY: [u8; 3] = [0x7a, 0x7f, 0x87];

/// G5's icon pictures (rust\app\icons), given as the program gives them.
fn assets() -> Arc<Assets> {
    let icons = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("app").join("icons");
    let pictures = icon::SIZES
        .iter()
        .flat_map(|&size| [(size, true, "blue"), (size, false, "grey")])
        .map(|(size, on, colour)| {
            (size, on, std::fs::read(icons.join(format!("{colour}-{size}.png"))).expect("G5's icon pictures"))
        })
        .collect();
    Arc::new(Assets::new(pictures))
}

fn profile(id: &str, name: &str) -> Profile {
    Profile { id: id.into(), name: name.into() }
}

/// Demo J's device with its two EQs; `active` by id.
fn demo(active: Option<&str>, comparing: Option<Level>) -> TrayState {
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

/// The events of one tray, kept as they come.
struct Events {
    rx: Receiver<Event>,
    seen: Vec<Event>,
}

impl Events {
    /// The next event `pick` says yes to, waited for (the others kept).
    fn wait(&mut self, within: Duration, pick: impl Fn(&Event) -> bool) -> Option<Event> {
        let until = Instant::now() + within;
        while let Ok(e) = self.rx.recv_timeout(until.saturating_duration_since(Instant::now())) {
            self.seen.push(e.clone());
            if pick(&e) {
                return Some(e);
            }
        }
        None
    }
}

/// The icon's colour where no slider is (10 % in, half way down).
fn icon_colour(icon: &Option<(u32, Vec<u8>)>) -> String {
    let Some((size, rgba)) = icon else { return "none".into() };
    let p = pixel(rgba, *size, size / 10, size / 2);
    if near(p, BLUE, 6) {
        "blue".into()
    } else if near(p, GREY, 6) {
        "grey".into()
    } else {
        format!("#{:02x}{:02x}{:02x}", p[0], p[1], p[2])
    }
}

struct Live {
    // (dropped in this order: the tray, then its taskbar, then the desktop)
    tray: Tray,
    events: Events,
    shell: Shell,
    desk: Desktop,
}

fn start(tag: &str, state: TrayState, mode: Option<Mode>, answer: bool) -> Result<Live, String> {
    let desk = Desktop::new(tag)?;
    let shell = Shell::start(&desk, answer)?;
    let (tx, rx) = channel();
    let cfg = Config { app_name: "AutoEQ Studio".into(), mode, assets: assets(), desktop: Some(desk.raw()) };
    let tray = Tray::start(cfg, state, tx).map_err(|e| format!("the tray didn't start: {e}"))?;
    Ok(Live { tray, events: Events { rx, seen: Vec::new() }, shell, desk })
}

/// The point a tray icon's right-click gives: the screen's bottom right (the menu opens up and left from there).
fn corner() -> (i32, i32) {
    unsafe { (GetSystemMetrics(SM_CXSCREEN) - 120, GetSystemMetrics(SM_CYSCREEN) - 30) }
}

/// The menu opened by a right-click on the icon and drawn: its window.
fn open_menu(l: &mut Live) -> Option<isize> {
    let (x, y) = corner();
    tray_message(l.tray.hwnd(), WM_TRAY, WM_CONTEXTMENU, x, y);
    l.events.wait(limit(10.0), |e| matches!(e, Event::Drawn { .. }))?;
    // (Windows draws the first items before it shows the menu's window)
    let until = Instant::now() + limit(5.0);
    loop {
        if let Some(menu) = l.tray.menu_window() {
            return Some(menu);
        }
        if Instant::now() >= until {
            return None;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The menu closed with Esc, waited for.
fn close_menu(l: &mut Live, menu: isize) {
    menu_key(menu, VK_ESCAPE);
    l.events.wait(limit(5.0), |e| matches!(e, Event::MenuClosed | Event::Chosen(_)));
}

const NAMES: [&str; 14] = [
    "tray: the icon goes in with Windows' version 4, 1.7.17's id 0 and no GUID, asks for the plain tooltip \
     (NIF_SHOWTIP), and is the blue icon at the small icon size of the tray's DPI, drawn per monitor",
    "tray: a tooltip longer than Windows' 127 UTF-16 units is cut at the end of a whole letter or emoji (a family \
     emoji of five code points stays whole or goes), never inside one",
    "tray: a balloon is handed to Windows as 1.7.17's (NIF_INFO with the plain tooltip, Windows' large user icon, \
     4 s), its title and words cut at 63 and 255 UTF-16 units, with the 256 px blue icon",
    "tray: an EQ off to compare turns the icon grey and the tooltip says “Compare: EQ off (same level)”",
    "tray: a click on the icon, and Enter or Space on it, ask for the window (SH-TR-04)",
    "tray: the menu is Windows' own with each item drawn by the app: 1.7.17's items in its order, the words a \
     screen reader reads (the hotkey after a tab), Open the default, the EQ in use ticked, the heading not choosable",
    "tray: the menu's frame is the page's line colour round the page's menu colour, light and dark",
    "tray: the keys move through the menu (stopping on the heading, as Windows' menus do) and Enter chooses the \
     second EQ, named by its device and profile",
    "tray: a choice names the device and the profile its menu showed, also when another device starts playing while \
     the menu is open (the tooltip follows the new one meanwhile)",
    "tray: names with an ampersand reach Windows with it doubled, so a screen reader reads them as drawn",
    "tray: the hotkeys live on the tray's window and its thread; WM_HOTKEY there is the app's hotkey",
    "tray: Explorer starting again (\u{201c}TaskbarCreated\u{201d}) puts the icon back; at the stop the icon goes \
     (NIM_DELETE) and nothing of the tray was on your desktop or took your focus",
    "tray: a hotkey on the tray's window is the tray's while it runs and let go at its stop (Exit): then any program \
     can take it",
    "tray: a second right-click on the icon while its menu is open opens no second menu: the open one still draws its \
     items and still returns its choice",
];

/// Whether a key (Qt's text) is free: registered for a moment by a thread of the check's own, then let go.
fn key_free(text: &str) -> bool {
    let Some((mods, vk)) = to_windows(text) else { return false };
    std::thread::spawn(move || {
        let free = OnThread.register(0xBEE, mods, vk).is_ok();
        if free {
            OnThread.unregister(0xBEE);
        }
        free
    })
    .join()
    .unwrap_or(false)
}

#[test]
fn the_tray_on_a_desktop_of_its_own() {
    let mut c = checks();
    // (this thread reads the menu's place and size in pixels, as the tray draws them)
    unsafe {
        windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(
            windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        )
    };
    let watch = Watch::start();
    let mut l = match start("main", demo(Some("p1"), None), Some(Mode::Light), true) {
        Ok(l) => l,
        Err(why) => {
            let _ = watch.end();
            return c.skipped(&why, &NAMES);
        }
    };

    // the icon goes in
    let added = l.events.wait(limit(5.0), |e| matches!(e, Event::Added { .. }));
    let add = l.shell.last(limit(5.0), |r| r.message == 0);
    let version = l.shell.last(limit(5.0), |r| r.message == 4);
    let icon_px = match added {
        Some(Event::Added { icon_px, .. }) => icon_px as u32,
        _ => 0,
    };
    c.check(
        NAMES[0],
        matches!(added, Some(Event::Added { ok: true, version_ok: true, per_monitor_v2: true, .. }))
            && add.as_ref().is_some_and(|a| {
                a.signature == TRAY_SIGNATURE
                    && a.flags == 0x87
                    && a.uid == 0
                    && a.guid == [0; 16]
                    && a.callback == WM_TRAY
                    && a.tip_text() == "AutoEQ Studio\nHeadphones (FiiO KA17)\nEQ: Truthear GATe (Diffuse field)"
                    && a.icon.as_ref().map(|i| i.0) == Some(icon_px)
                    && icon_colour(&a.icon) == "blue"
            })
            && version.as_ref().is_some_and(|v| v.timeout_or_version == 4),
        &(
            added,
            add.map(|a| (a.flags, a.uid, a.tip_text(), icon_colour(&a.icon))),
            version.map(|v| v.timeout_or_version),
        ),
    );

    // a tooltip too long: "AutoEQ Studio\n" is 14 units, so 110 more put the family emoji at units 125 to 135
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let long =
        format!("{}{family} and more words after it", "Headphones with a long name ".repeat(5)[..110].to_owned());
    let mut state = demo(Some("p1"), None);
    if let Some(p) = state.playing.as_mut() {
        p.name = long.clone();
    }
    let n = l.shell.records().len();
    l.tray.set_state(state);
    l.shell.wait(limit(5.0), |r| r.len() > n && r[n..].iter().any(|x| x.message == 1));
    let tip = l.shell.records().into_iter().rev().find(|r| r.message == 1).map(|r| r.tip);
    let asked = words::tooltip("AutoEQ Studio", Some((&long, "EQ: Truthear GATe (Diffuse field)")));
    let cut_ok = tip.as_ref().is_some_and(|t| {
        let text = String::from_utf16(t).unwrap_or_default();
        t.len() <= 127 && asked.starts_with(&text) && !text.contains('\u{1F468}') && text.len() > 100
    });
    c.check(NAMES[1], cut_ok && asked.encode_utf16().count() > 127, &tip.map(|t| String::from_utf16_lossy(&t)));

    // a balloon
    let title = format!("{} end", "A device with a long name ".repeat(3));
    let text = "word ".repeat(60);
    let n = l.shell.records().len();
    l.tray.set_state(demo(Some("p1"), None));
    l.tray.balloon(&title, &text);
    l.shell.wait(limit(5.0), |r| r[n.min(r.len())..].iter().any(|x| x.flags & 0x10 != 0));
    let balloon = l.shell.records().into_iter().rev().find(|r| r.flags & 0x10 != 0);
    c.check(
        NAMES[2],
        balloon.as_ref().is_some_and(|b| {
            b.message == 1
                && b.flags == 0x90
                && b.info_flags == 0x24
                && b.timeout_or_version == 4000
                && b.info_title == words::cut(&title, 63)
                && b.info == words::cut(&text, 255)
                && b.info_title.len() <= 63
                && b.info.len() <= 255
                && b.balloon_icon.as_ref().map(|i| i.0) == Some(256)
                && icon_colour(&b.balloon_icon) == "blue"
        }),
        &balloon.map(|b| (b.flags, b.info_flags, b.timeout_or_version, b.title_text(), b.info.len())),
    );

    // off to compare
    let n = l.shell.records().len();
    l.tray.set_state(demo(Some("p1"), Some(Level::Same)));
    l.shell.wait(limit(5.0), |r| r[n.min(r.len())..].iter().any(|x| x.message == 1));
    let grey = l.shell.records().into_iter().rev().find(|r| r.message == 1);
    c.check(
        NAMES[3],
        grey.as_ref().is_some_and(|g| {
            icon_colour(&g.icon) == "grey"
                && g.tip_text() == "AutoEQ Studio\nHeadphones (FiiO KA17)\nCompare: EQ off (same level)"
        }),
        &grey.map(|g| (icon_colour(&g.icon), g.tip_text())),
    );
    l.tray.set_state(demo(Some("p1"), None));

    // clicks
    let (x, y) = corner();
    tray_message(l.tray.hwnd(), WM_TRAY, NIN_SELECT, x, y);
    let click = l.events.wait(limit(5.0), |e| *e == Event::Open);
    tray_message(l.tray.hwnd(), WM_TRAY, NIN_KEYSELECT, x, y);
    let key = l.events.wait(limit(5.0), |e| *e == Event::Open);
    c.check(NAMES[4], click.is_some() && key.is_some(), &(click, key));

    // the menu, read back and pictured, in light then dark
    let mut frames = Vec::new();
    let mut items = Vec::new();
    for mode in [Mode::Light, Mode::Dark] {
        l.tray.set_mode(Some(mode));
        let Some(menu) = open_menu(&mut l) else {
            frames.push(format!("{}: no menu", mode.name()));
            continue;
        };
        if mode == Mode::Light {
            items = menu_items(menu);
        }
        let colours = winsys::tray::theme::colours(mode);
        let rgb = |c: winsys::tray::theme::Rgb| [c.0, c.1, c.2];
        // (from a thread on the menu's desktop: from yours the picture comes out black)
        let pic = faded_in(menu, limit(5.0)).then(|| l.desk.on_it(move || picture(menu)).ok().flatten()).flatten();
        let ok = pic.as_ref().is_some_and(|(w, h, rgba)| {
            let (w, h) = (*w, *h);
            [(w / 2, 0), (w / 2, h - 1), (0, h / 2), (w - 1, h / 2)]
                .iter()
                .all(|&(x, y)| near(pixel(rgba, w, x, y), rgb(colours.line), 1))
                && near(pixel(rgba, w, w / 2, 3), rgb(colours.menu), 1)
                && count_near(rgba, w, (0, 0, w, h), rgb(colours.menu), 2) * 2 > (w * h) as usize
        });
        if let Some((w, h, rgba)) = &pic {
            keep_picture(&format!("tray-menu-{}", mode.name()), *w, *h, rgba);
        }
        let seen = pic.as_ref().map(|(w, h, rgba)| {
            let (w, h) = (*w, *h);
            [(w / 2, 0), (w / 2, h - 1), (0, h / 2), (w - 1, h / 2), (w / 2, 3)].map(|(x, y)| pixel(rgba, w, x, y))
        });
        let report = l.events.seen.iter().rev().find_map(|e| match e {
            Event::Frame { report, .. } => Some(*report),
            _ => None,
        });
        frames.push(if ok { format!("{}: ok", mode.name()) } else { format!("{}: {seen:?} {report:?}", mode.name()) });
        close_menu(&mut l, menu);
    }
    let words: Vec<&str> = items.iter().map(|i| i.text.as_str()).collect();
    let owner_drawn = items.iter().all(|i| i.kind & 0x100 != 0);
    let separators: Vec<usize> =
        items.iter().enumerate().filter(|(_, i)| i.kind & 0x800 != 0).map(|(n, _)| n).collect();
    let default: Vec<usize> = items.iter().enumerate().filter(|(_, i)| i.state & 0x1000 != 0).map(|(n, _)| n).collect();
    let ticked: Vec<usize> = items.iter().enumerate().filter(|(_, i)| i.state & 0x8 != 0).map(|(n, _)| n).collect();
    let unavailable: Vec<usize> =
        items.iter().enumerate().filter(|(_, i)| i.state & 0x3 != 0 && i.kind & 0x800 == 0).map(|(n, _)| n).collect();
    c.check(
        NAMES[5],
        words
            == [
                "Open AutoEQ Studio",
                "",
                "Headphones (FiiO KA17)",
                "Off",
                "Truthear GATe (Diffuse field)",
                "Truthear GATe (HMS II.3)",
                "",
                "EQ off, to compare\tCtrl+Alt+Space",
                "",
                "Exit AutoEQ Studio",
            ]
            && owner_drawn
            && separators == [1, 6, 8]
            && default == [0]
            && ticked == [4]
            && unavailable == [2],
        &(words, owner_drawn, separators, default, ticked, unavailable),
    );
    c.check(NAMES[6], frames == ["light: ok", "dark: ok"], &frames);

    // the keys: Down to the second EQ, then Enter
    let path = match open_menu(&mut l) {
        Some(menu) => walk_menu(menu, 5),
        None => Vec::new(),
    };
    let chosen = l.events.wait(limit(5.0), |e| matches!(e, Event::Chosen(_) | Event::MenuClosed));
    c.check(
        NAMES[7],
        path.contains(&2)
            && path.last() == Some(&5)
            && chosen == Some(Event::Chosen(Action::Choose { device: "fiio".into(), profile: Some("p2".into()) })),
        &(path, chosen),
    );

    // another device starts playing while the menu is open
    let other = TrayState {
        playing: Some(Playing {
            key: "realtek".into(),
            name: "Speakers (Realtek)".into(),
            profiles: vec![profile("s1", "Speaker EQ A"), profile("s2", "Speaker EQ B")],
            active: Some("s1".into()),
            active_name: Some("Speaker EQ A".into()),
            blocked: false,
            comparing: None,
            off_level: Level::None,
            plays_a_file: true,
        }),
        ..demo(Some("p1"), None)
    };
    let (path, followed, chosen) = match open_menu(&mut l) {
        Some(menu) => {
            let n = l.shell.records().len();
            l.tray.set_state(other.clone());
            let followed = l.shell.wait(limit(5.0), |r| {
                r[n.min(r.len())..].iter().any(|x| x.message == 1 && x.tip_text().contains("Speakers (Realtek)"))
            });
            let path = walk_menu(menu, 5);
            (path, followed, l.events.wait(limit(5.0), |e| matches!(e, Event::Chosen(_) | Event::MenuClosed)))
        }
        None => (Vec::new(), false, None),
    };
    c.check(
        NAMES[8],
        followed
            && path.last() == Some(&5)
            && chosen == Some(Event::Chosen(Action::Choose { device: "fiio".into(), profile: Some("p2".into()) })),
        &(followed, path, chosen),
    );

    // a second right-click while the menu is open (the other device's menu now), then a click: once the click's Open
    // comes, the tray's thread has handled the right-click
    let second = match open_menu(&mut l) {
        Some(menu) => {
            let drawn = |desk: &Desktop| {
                faded_in(menu, limit(5.0)).then(|| desk.on_it(move || picture(menu)).ok().flatten()).flatten()
            };
            let before = drawn(&l.desk);
            let n = l.events.seen.len();
            let (x, y) = corner();
            tray_message(l.tray.hwnd(), WM_TRAY, WM_CONTEXTMENU, x, y);
            tray_message(l.tray.hwnd(), WM_TRAY, NIN_SELECT, x, y);
            let handled = l.events.wait(limit(5.0), |e| *e == Event::Open).is_some();
            let opened_again = l.events.seen[n..].iter().any(|e| matches!(e, Event::MenuOpening { .. }));
            let after = drawn(&l.desk);
            let path = walk_menu(menu, 5);
            let chosen = l.events.wait(limit(5.0), |e| matches!(e, Event::Chosen(_) | Event::MenuClosed));
            Some((before, after, handled, opened_again, path, chosen))
        }
        None => None,
    };
    let menu_colour = winsys::tray::theme::colours(Mode::Dark).menu;
    let ink = |pic: &Option<(u32, u32, Vec<u8>)>| {
        pic.as_ref().map(|(w, h, rgba)| {
            (w * h) as usize - count_near(rgba, *w, (0, 0, *w, *h), [menu_colour.0, menu_colour.1, menu_colour.2], 8)
        })
    };
    let seen = second.as_ref().map(|(before, after, handled, opened_again, path, chosen)| {
        (ink(before), ink(after), before == after, *handled, *opened_again, path.clone(), chosen.clone())
    });
    c.check(
        NAMES[13],
        seen.as_ref().is_some_and(|(ink_before, _, same, handled, opened_again, path, chosen)| {
            ink_before.is_some_and(|n| n > 500)
                && *same
                && *handled
                && !opened_again
                && path.last() == Some(&5)
                && *chosen
                    == Some(Event::Chosen(Action::Choose { device: "realtek".into(), profile: Some("s2".into()) }))
        }),
        &seen,
    );

    // ampersands
    let mut rb = demo(Some("p1"), None);
    if let Some(p) = rb.playing.as_mut() {
        p.name = "R&B Headphones".into();
        p.profiles = vec![profile("p1", "Bass & Treble"), profile("p2", "R&B")];
        p.active_name = Some("Bass & Treble".into());
    }
    l.tray.set_state(rb);
    let amp: Vec<String> = match open_menu(&mut l) {
        Some(menu) => {
            let got = menu_items(menu).into_iter().map(|i| i.text).collect();
            close_menu(&mut l, menu);
            got
        }
        None => Vec::new(),
    };
    c.check(NAMES[9], amp.get(2..6).is_some_and(|w| w == ["R&&B Headphones", "Off", "Bass && Treble", "R&&B"]), &amp);

    // the hotkeys: on the tray's thread; WM_HOTKEY to its window
    let on_thread = l
        .tray
        .hotkeys(|h| (std::thread::current().name().map(str::to_owned), h.current(Which::Next).map(str::to_owned)));
    post(l.tray.hwnd(), WM_HOTKEY, 2);
    let pressed = l.events.wait(limit(5.0), |e| matches!(e, Event::Hotkey(_)));
    c.check(
        NAMES[10],
        on_thread == Some((Some("tray".to_owned()), None)) && pressed == Some(Event::Hotkey(Which::OnOff)),
        &(on_thread, pressed),
    );

    // a test key on the tray's window until the stop (the first one free: other programs may hold some)
    let held = l
        .tray
        .hotkeys(|h| {
            let mut keys = ["Ctrl+Alt+Shift+", "Ctrl+Alt+", "Meta+", ""]
                .into_iter()
                .flat_map(|mods| (13..=24).rev().map(move |n| format!("{mods}F{n}")));
            keys.find(|text| h.set(Which::Next, text))
        })
        .flatten();
    let free_while_held = held.as_deref().map(key_free);

    // Explorer again, then the stop
    let taskbar_created =
        unsafe { windows::Win32::UI::WindowsAndMessaging::RegisterWindowMessageW(windows::core::w!("TaskbarCreated")) };
    let n = l.shell.records().len();
    post(l.tray.hwnd(), taskbar_created, 0);
    let readded = l.events.wait(limit(5.0), |e| matches!(e, Event::Readded { .. }));
    let again = l.shell.wait(limit(5.0), |r| r[n.min(r.len())..].iter().any(|x| x.message == 0));
    let Live { tray, mut events, shell, desk } = l;
    tray.stop();
    let stopped = events.wait(limit(5.0), |e| matches!(e, Event::Stopped { .. }));
    let free_after = held.as_deref().map(key_free);
    let deleted = shell.records().last().is_some_and(|r| r.message == 2);
    drop(shell);
    drop(desk);
    let (looks, windows, focus) = watch.end();
    c.check(
        NAMES[11],
        readded == Some(Event::Readded { ok: true })
            && again
            && stopped == Some(Event::Stopped { deleted: true })
            && deleted
            && looks > 0
            && windows == 0
            && focus == 0,
        &(readded, again, stopped, deleted, looks, windows, focus),
    );
    match held {
        Some(key) => {
            c.check(NAMES[12], free_while_held == Some(false) && free_after == Some(true), &(key, free_after));
        }
        None => c.skipped("every test key (F13 to F24) is held by another program here", &[NAMES[12]]),
    }
}

#[test]
fn a_tray_started_before_the_taskbar_comes_in_when_the_taskbar_says_so() {
    const NAME: &str = "tray: a tray started before the taskbar (Windows' sign-in with --tray) is refused at first, \
                        and its icon goes in when the taskbar says it started (\u{201c}TaskbarCreated\u{201d})";
    let mut c = checks();
    let mut l = match start("late", demo(None, None), Some(Mode::Light), false) {
        Ok(l) => l,
        Err(why) => return c.skipped(&why, &[NAME]),
    };
    let first = l.events.wait(limit(5.0), |e| matches!(e, Event::Added { .. }));
    l.shell.answer(true);
    let taskbar_created =
        unsafe { windows::Win32::UI::WindowsAndMessaging::RegisterWindowMessageW(windows::core::w!("TaskbarCreated")) };
    post(l.tray.hwnd(), taskbar_created, 0);
    let later = l.events.wait(limit(5.0), |e| matches!(e, Event::Readded { .. }));
    let tip =
        l.shell.records().into_iter().rev().find(|r| r.message == 0).map(|r| (r.tip_text(), icon_colour(&r.icon)));
    c.check(
        NAME,
        matches!(first, Some(Event::Added { ok: false, .. }))
            && later == Some(Event::Readded { ok: true })
            && tip == Some(("AutoEQ Studio\nHeadphones (FiiO KA17)\nEQ off".to_owned(), "grey".to_owned())),
        &(first, later, tip),
    );
}

#[test]
fn the_tray_shows_only_on_a_desktop_of_its_own_while_the_guard_is_on() {
    let mut c = checks();
    let here = winsys::system::may_show_here("the tray icon");
    let blocked = base::guard::take_blocked(std::thread::current().name().unwrap_or_default());
    let there = match Desktop::new("guard") {
        Ok(d) => d.on_it(|| winsys::system::may_show_here("the tray icon").is_ok()),
        Err(why) => Err(why),
    };
    c.check(
        "tray: while the tests' guard is on, the tray, its menu, a balloon or a flash is refused on your desktop \
         (recorded, so the test that tried fails) and shown only on a desktop of its own",
        here.is_err() && blocked.len() == 1 && there == Ok(true),
        &(here.err().map(|e| e.to_string()), blocked.len(), there),
    );
}
