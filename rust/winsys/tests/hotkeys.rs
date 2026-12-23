//! The hotkeys (tests\ui\test_winsys.py's hotkey checks, and the words of ui\app.py's _set_key and poll): Qt's key
//! text read and written as 1.7.17's Qt did, Windows' codes for each text, the refusal words, Qt's key names, the
//! key box's text of a pressed key, and the registration with Windows: test keys only (F13 to F24, which no usual
//! keyboard has; a hotkey is the whole Windows session's), refused by the guard for any other key on its text alone.

mod common;

use std::sync::{Arc, Mutex};

use common::*;
use testkit::checks;
use winsys::hotkey::qt::{self, Combo};
use winsys::hotkey::{
    Hotkeys, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, MOD_WIN, OnThread, Registrar, Which, blocks_a_shortcut,
    guard_check, layout_name, refusal, text_of_key, to_windows,
};

/// Whether this thread's keyboard layout is the one the fixture was recorded on (the punctuation keys depend on it).
fn same_layout() -> bool {
    layout_name() == text(part("layout"))
}

/// A text's key with a punctuation character (found through the keyboard layout).
fn punctuation(text: &str) -> bool {
    qt::keys(text)
        .first()
        .is_some_and(|k| (0x21..=0x7E).contains(&k.key) && !k.key.to_be_bytes()[3].is_ascii_alphanumeric())
}

#[test]
fn key_texts_as_qt_reads_and_writes_them() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for h in list(part("hotkeys")) {
        let t = text(h.get("text").unwrap());
        let keys = qt::keys(t);
        let first = keys.first().copied();
        let want_key = h.get("key").filter(|v| !v.is_null()).map(|v| int(v) as u32);
        let want_mods = h.get("mods").filter(|v| !v.is_null()).map(|v| int(v) as u32);
        let got = (keys.len() as i64, qt::normal(t), first.map(|k| k.key), first.map(|k| k.mods));
        let want = (int(h.get("count").unwrap()), text(h.get("portable").unwrap()).to_owned(), want_key, want_mods);
        if got != want {
            wrong.push((t.to_owned(), got, want));
        }
    }
    c.check(
        "hotkey: each text read as Qt 6.11.2 read it (its keys, the first one's key and modifiers) and written back as \
         its PortableText, the odd ones too (spaces, capitals, several keys, unknown keys)",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn windows_codes_and_refusal_words_as_1717_gave_them() {
    let mut c = checks();
    let layout = same_layout();
    let (mut wrong, mut words) = (Vec::new(), Vec::new());
    for h in list(part("hotkeys")) {
        let t = text(h.get("text").unwrap());
        let want = h.get("windows").and_then(|v| v.as_list()).map(|l| (int(&l[0]) as u32, int(&l[1]) as u32));
        if (layout || !punctuation(t)) && to_windows(t) != want {
            wrong.push((t.to_owned(), to_windows(t), want));
        }
        if (layout || !punctuation(t)) && refusal(t) != text(h.get("problem").unwrap()) {
            words.push((t.to_owned(), refusal(t)));
        }
    }
    c.check(
        "hotkey: the Windows codes of each text as ui\\winsys.py's to_windows gave them (punctuation on the keyboard \
         layout it was recorded on)",
        wrong.is_empty(),
        &(layout, wrong),
    );
    c.check(
        "hotkey: Settings' words for a key Windows refused, as ui\\app.py's _set_key said them (a typing key alone, or \
         another program has it)",
        words.is_empty(),
        &words,
    );
    let mods = part("mods");
    c.check(
        "hotkey: Windows' modifier flags as 1.7.17 gave them",
        [("MOD_ALT", MOD_ALT), ("MOD_CONTROL", MOD_CONTROL), ("MOD_SHIFT", MOD_SHIFT), ("MOD_WIN", MOD_WIN)]
            .iter()
            .chain(&[("MOD_NOREPEAT", MOD_NOREPEAT)])
            .all(|(n, v)| mods.get(n).map(int) == Some(i64::from(*v))),
        mods,
    );
}

#[test]
fn ctrl_alt_e() {
    let mut c = checks();
    let k = to_windows("Ctrl+Alt+E");
    c.check("hotkey: Ctrl+Alt+E as Windows takes it", k == Some((MOD_NOREPEAT | MOD_CONTROL | MOD_ALT, 0x45)), &k);
}

#[test]
fn f13_shift_win_9_none() {
    let mut c = checks();
    let got = (to_windows("F13"), to_windows("Shift+Meta+9"), to_windows(""));
    c.check(
        "hotkey: F13, Shift+Win+9, none",
        got == (Some((MOD_NOREPEAT, 0x7C)), Some((MOD_NOREPEAT | MOD_SHIFT | MOD_WIN, 0x39)), None),
        &got,
    );
}

#[test]
fn punctuation_keys() {
    let mut c = checks();
    // (Ctrl+Alt+, and every other punctuation key had no Windows code in 1.7.17 once, so Settings said
    // "Windows rejected …. Another app or hotkey may already use it" for each of them)
    let mods = MOD_NOREPEAT | MOD_CONTROL | MOD_ALT;
    let got: Vec<(char, Option<(u32, u32)>)> = [',', '.', '/', ';', '[', ']', '-', '=']
        .iter()
        .map(|&ch| (ch, to_windows(&format!("Ctrl+Alt+{ch}"))))
        .collect();
    let mut keys: Vec<u32> = got.iter().filter_map(|(_, k)| k.map(|k| k.1)).collect();
    keys.sort();
    keys.dedup();
    c.check(
        "hotkey: Ctrl+Alt with a punctuation key (, . / ; [ ] - =) is a hotkey that Windows can take: the key of this \
         keyboard that types it",
        got.iter().all(|(_, k)| k.is_some_and(|k| k.0 == mods && (0xBA..=0xE2).contains(&k.1)))
            && keys.len() == got.len(),
        &got,
    );
    c.check(
        "hotkey: a punctuation key without Ctrl, Alt or Win is refused, as a letter is",
        to_windows(",").is_none() && to_windows("Shift+,").is_none(),
        &to_windows(","),
    );
}

#[test]
fn typing_keys_need_ctrl_alt_or_win() {
    let mut c = checks();
    let alone: Vec<_> = ["E", "Shift+E", "Space", "Down"].iter().map(|t| to_windows(t)).collect();
    c.check(
        "hotkey: a typing key without Ctrl, Alt or Win refused (it would be taken from every program); F-keys and \
         media keys alone are fine",
        alone.iter().all(Option::is_none) && to_windows("Ctrl+Space").is_some() && to_windows("Media Play").is_some(),
        &(alone, to_windows("Ctrl+Space"), to_windows("Media Play")),
    );
}

#[test]
fn qt_key_names_as_qt_has_them() {
    let mut c = checks();
    let recorded: Vec<(u32, String)> = part("qt_keys")
        .as_dict()
        .expect("Qt's keys")
        .values()
        .map(|v| {
            let l = list(v);
            (int(&l[0]) as u32, text(&l[1]).to_owned())
        })
        .filter(|(_, t)| {
            t.chars().count() > 1
                && !(t.starts_with('F') && t[1..].bytes().all(|b| b.is_ascii_digit()))
                && t.chars().all(|ch| (' '..='~').contains(&ch))
        })
        .collect();
    let missing: Vec<_> = recorded
        .iter()
        .filter(|(code, name)| !winsys::hotkey::names::NAMES.iter().any(|(k, n)| k == code && n == name))
        .collect();
    let extra: Vec<_> = winsys::hotkey::names::NAMES
        .iter()
        .filter(|(k, n)| !recorded.iter().any(|(code, name)| code == k && name == n))
        .collect();
    let written: Vec<_> = part("qt_keys")
        .as_dict()
        .unwrap()
        .values()
        .map(list)
        .filter(|l| {
            int(&l[0]) < 0x0100_0000 || winsys::hotkey::names::NAMES.iter().any(|(k, _)| i64::from(*k) == int(&l[0]))
        })
        .filter(|l| qt::key_name(int(&l[0]) as u32) != text(&l[1]))
        .map(|l| (int(&l[0]), text(&l[1]).to_owned()))
        .collect();
    c.check(
        "hotkey: every key Qt names, with its code, and each key of one character or a name written as Qt writes it",
        missing.is_empty() && extra.is_empty() && written.is_empty(),
        &(missing, extra, written),
    );
}

#[test]
fn a_pressed_key_as_the_key_box_writes_it() {
    let mut c = checks();
    let cases = [
        ((0x45, true, true, false, false), Some("Ctrl+Alt+E")),
        ((0x20, true, true, false, false), Some("Ctrl+Alt+Space")),
        ((0x39, false, false, true, true), Some("Meta+Shift+9")),
        ((0x7C, false, false, false, false), Some("F13")),
        ((0x87, true, true, true, false), Some("Ctrl+Alt+Shift+F24")),
        ((0xAD, false, false, false, false), Some("Volume Mute")),
        ((0xB3, false, false, false, false), Some("Media Play")),
        ((0xB0, true, false, false, false), Some("Ctrl+Media Next")),
        ((0x2E, true, true, false, false), Some("Ctrl+Alt+Del")),
        ((0x21, true, false, false, false), Some("Ctrl+PgUp")),
        ((0x10, true, false, true, false), None),
        ((0x11, true, false, false, false), None),
        ((0x60, true, false, false, false), None),
    ];
    let wrong: Vec<_> = cases
        .iter()
        .filter(|((vk, ctrl, alt, shift, win), want)| text_of_key(*vk, *ctrl, *alt, *shift, *win).as_deref() != *want)
        .map(|((vk, ..), want)| (vk, want, text_of_key(*vk, true, true, false, false)))
        .collect();
    // (each punctuation key of this layout: written as the character it types; that text's key, written again, is
    // the same text (two keys can type one character: the text holds the character, not the key))
    let round: Vec<_> = (0xBA..=0xE2)
        .filter_map(|vk| text_of_key(vk, true, true, false, false).map(|t| (vk, t)))
        .filter(|(_, t)| to_windows(t).and_then(|k| text_of_key(k.1, true, true, false, false)).as_deref() != Some(t))
        .collect();
    c.check(
        "hotkey: a pressed key written as Qt's key text, read back as the same Windows key (a modifier alone and the \
         number pad's keys are none)",
        wrong.is_empty() && round.is_empty(),
        &(wrong, round),
    );
}

#[test]
fn the_ids_and_settings_of_the_two_hotkeys() {
    let mut c = checks();
    c.check(
        "hotkey: the two hotkeys' ids on the tray's window (1 and 2) and their settings",
        Which::of_id(1) == Some(Which::Next)
            && Which::of_id(2) == Some(Which::OnOff)
            && Which::of_id(3).is_none()
            && Which::Next.setting() == "hotkey"
            && Which::OnOff.setting() == "onoff_hotkey",
        &"",
    );
}

#[test]
fn the_guard_refuses_any_key_but_f13_to_f24() {
    let mut c = checks();
    let refused: Vec<bool> = ["Ctrl+Alt+E", "Ctrl+Alt+Space", "Ctrl+Alt+F12"]
        .iter()
        .map(|t| guard_check(t, to_windows(t).expect("a key").1).is_err())
        .collect();
    let blocked = base::guard::take_blocked(std::thread::current().name().unwrap_or_default());
    let taken =
        ["F13", "Ctrl+Alt+Shift+F24", "Meta+F20"].iter().all(|t| guard_check(t, to_windows(t).unwrap().1).is_ok());
    c.check(
        "hotkey: while the tests' guard is on, a key other than F13 to F24 is refused on its text alone (never \
         registered: a hotkey is the whole Windows session's) and recorded; test keys pass",
        refused == [true; 3] && blocked.len() == 3 && taken,
        &(refused, blocked),
    );
}

/// The hotkeys of a thread of its own: each test's thread registers and lets go of its own.
fn on_a_thread<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::spawn(work).join().expect("the thread ends")
}

const ERROR_HOTKEY_ALREADY_REGISTERED: u32 = 1409;
/// No desktop to take a hotkey (a service's session: ERROR_REQUIRES_INTERACTIVE_WINDOWSTATION), or access denied.
const NO_DESKTOP: [u32; 2] = [1459, 5];

#[test]
fn windows_takes_the_key() {
    // (Windows registers a hotkey for a thread with no window: a key nobody uses, registered, then let go at once.
    // Hotkeys are the whole session's: another program, or a second test run at the same moment, may hold
    // Ctrl+Alt+Shift+F24, so F23 down to F13 are tried after it. Windows answering "held by another program" still
    // means it understood the key as written.)
    let name = "hotkey: Windows takes the key as written";
    let mut c = checks();
    let got = on_a_thread(|| {
        let mut taken = Vec::new();
        for n in (13..=24).rev() {
            let text = format!("Ctrl+Alt+Shift+F{n}");
            let (mods, vk) = to_windows(&text).expect("a test key");
            match OnThread.register(0xBEE, mods, vk) {
                Ok(()) => {
                    OnThread.unregister(0xBEE);
                    // (let go: registering it again works)
                    let again = OnThread.register(0xBEE, mods, vk).is_ok();
                    OnThread.unregister(0xBEE);
                    return Ok((text, again));
                }
                Err(ERROR_HOTKEY_ALREADY_REGISTERED) => taken.push(text),
                Err(e) => return Err((e, text)),
            }
        }
        Err((ERROR_HOTKEY_ALREADY_REGISTERED, taken.join(", ")))
    });
    match got {
        Err((e, _)) if NO_DESKTOP.contains(&e) => {
            c.skipped(&format!("no interactive desktop here: Windows refused every hotkey (error {e})"), &[name])
        }
        Err((ERROR_HOTKEY_ALREADY_REGISTERED, taken)) => {
            // (the same check, another outcome)
            c.check(name, true, &format!("every key tried is held by another program: {taken}"));
        }
        other => {
            c.check(name, matches!(other, Ok((_, true))), &other);
        }
    }
}

/// A registrar that remembers what is registered and refuses the keys a test says another program holds (shared, so
/// the test can let one go).
#[derive(Default, Clone)]
struct Keys {
    held_elsewhere: Arc<Mutex<Vec<u32>>>,
    registered: Arc<Mutex<Vec<(i32, u32, u32)>>>,
}

impl Keys {
    fn holding(vks: &[u32]) -> Keys {
        let k = Keys::default();
        k.held_elsewhere.lock().unwrap().extend(vks);
        k
    }
}

impl Registrar for Keys {
    fn register(&mut self, id: i32, mods: u32, vk: u32) -> Result<(), u32> {
        let mut registered = self.registered.lock().unwrap();
        if self.held_elsewhere.lock().unwrap().contains(&vk) || registered.iter().any(|r| r.1 == mods && r.2 == vk) {
            return Err(ERROR_HOTKEY_ALREADY_REGISTERED);
        }
        registered.push((id, mods, vk));
        Ok(())
    }
    fn unregister(&mut self, id: i32) {
        self.registered.lock().unwrap().retain(|r| r.0 != id);
    }
}

#[test]
fn a_saved_key_refused_at_start_is_tried_again_at_each_poll() {
    let mut c = checks();
    // (F23: EQ Switcher still running holds it, say; F22 the on/off key, free)
    let shared = Keys::holding(&[0x86]);
    let mut keys = Hotkeys::new(shared.clone());
    keys.start(Which::Next, "Ctrl+Alt+F23");
    keys.start(Which::OnOff, "Ctrl+Alt+F22");
    let at_start = (
        keys.problem(Which::Next).to_owned(),
        keys.problem(Which::OnOff).to_owned(),
        keys.current(Which::Next).map(str::to_owned),
    );
    let while_held = keys.retry(Which::Next, "Ctrl+Alt+F23");
    shared.held_elsewhere.lock().unwrap().clear();
    let once_free = keys.retry(Which::Next, "Ctrl+Alt+F23");
    let after = (keys.problem(Which::Next).to_owned(), keys.current(Which::Next).map(str::to_owned));
    let again = keys.retry(Which::Next, "Ctrl+Alt+F23");
    let registered = shared.registered.lock().unwrap().clone();
    c.check(
        "hotkey: a saved key Windows refused at start keeps its note and is tried again at each poll; once free it is \
         taken and its note goes; the other key works meanwhile",
        at_start.0 == refusal("Ctrl+Alt+F23")
            && at_start.1.is_empty()
            && at_start.2.is_none()
            && !while_held
            && once_free
            && after == (String::new(), Some("Ctrl+Alt+F23".to_owned()))
            && !again
            && registered.iter().map(|r| r.0).collect::<Vec<_>>() == [2, 1],
        &(at_start, while_held, once_free, after, registered),
    );
    let mut none = Hotkeys::new(Keys::default());
    none.start(Which::Next, "");
    let got = (none.problem(Which::Next).to_owned(), none.current(Which::Next).map(str::to_owned));
    c.check("hotkey: no key saved is no hotkey and no note", got == (String::new(), None), &got);
}

#[test]
fn a_refused_new_key_keeps_the_saved_one() {
    let mut c = checks();
    let shared = Keys::holding(&[0x85]);
    let mut keys = Hotkeys::new(shared.clone());
    keys.start(Which::Next, "Ctrl+Alt+F23");
    let kept = keys.change(Which::Next, "Ctrl+Alt+F22", "Ctrl+Alt+F23");
    let note = keys.problem(Which::Next).to_owned();
    let current = keys.current(Which::Next).map(str::to_owned);
    let alone = keys.change(Which::Next, "F", "Ctrl+Alt+F23");
    let alone_note = keys.problem(Which::Next).to_owned();
    let new = keys.change(Which::Next, "Ctrl+Alt+F21", "Ctrl+Alt+F23");
    let retried = keys.retry(Which::Next, "Ctrl+Alt+F21");
    keys.release();
    let left = shared.registered.lock().unwrap().len();
    c.check(
        "hotkey: a new key Windows refuses keeps the saved one (registered again, and saved), with Settings' note in \
         1.7.17's words; a typing key alone is told to take Ctrl, Alt or Win; a key taken clears the note; at quit \
         both are let go",
        kept == "Ctrl+Alt+F23"
            && note == "Windows rejected Ctrl+Alt+F22. Another app or hotkey may already use it. Try a different combination."
            && current.as_deref() == Some("Ctrl+Alt+F23")
            && alone == "Ctrl+Alt+F23"
            && alone_note == "Add Ctrl, Alt, or Win to F. Using F alone blocks it in other apps."
            && new == "Ctrl+Alt+F21"
            && keys.problem(Which::Next).is_empty()
            && !retried
            && left == 0,
        &(kept, note, current, alone, alone_note, new, left),
    );
}

#[test]
fn ctrl_with_only_a_letter_or_a_digit_is_refused_in_settings() {
    let mut c = checks();
    let shared = Keys::default();
    let mut keys = Hotkeys::new(shared.clone());
    keys.start(Which::Next, "Ctrl+Alt+F23");
    let mut got = Vec::new();
    for text in ["Ctrl+C", "Ctrl+1"] {
        let kept = keys.change(Which::Next, text, "Ctrl+Alt+F23");
        got.push((kept, keys.problem(Which::Next).to_owned()));
    }
    let registered: Vec<u32> = shared.registered.lock().unwrap().iter().map(|r| r.2).collect();
    let want = |k: &str| {
        let note = format!("Add Alt, Shift, or Win to {k}. Using {k} alone blocks it in other apps.");
        ("Ctrl+Alt+F23".to_owned(), note)
    };
    c.check(
        "hotkey: Ctrl with only a letter or a digit isn't taken from Settings (Copy would stop in every program): the \
         saved key stays registered, and the note says what to add",
        got == [want("Ctrl+C"), want("Ctrl+1")] && registered == [0x86],
        &(got, registered),
    );
    // (asked of the rule: a test never registers these)
    let pass = ["Ctrl+Shift+C", "Ctrl+Alt+1", "Meta+Ctrl+C", "Ctrl+F5", "F5", "Ctrl+Space", "C", ""];
    let refused: Vec<&str> = pass.into_iter().filter(|t| blocks_a_shortcut(t).is_some()).collect();
    c.check(
        "hotkey: Ctrl with Alt, Shift or Win too, or with another key, and an F-key alone aren't refused for that",
        refused.is_empty(),
        &refused,
    );
    let saved = to_windows("Ctrl+C");
    c.check(
        "hotkey: a Ctrl+letter hotkey saved before this rule is still one that the app registers at start",
        saved.is_some(),
        &saved,
    );
}

#[test]
fn hotkeys_registered_on_this_thread_reach_it() {
    // (the two test keys registered as the app registers its two, then WM_HOTKEY posted as Windows posts it for a
    // key press: a desktop never gets the keys of a test, so the press is stood in; ids say which hotkey)
    let mut c = checks();
    let got = on_a_thread(|| {
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        use windows::Win32::System::Threading::GetCurrentThreadId;
        use windows::Win32::UI::WindowsAndMessaging::{
            MSG, PM_NOREMOVE, PM_REMOVE, PeekMessageW, PostThreadMessageW, WM_HOTKEY,
        };
        let mut msg = MSG::default();
        // SAFETY: plain call: this thread's message queue made, nothing taken.
        let _ = unsafe { PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE) };
        let mut keys = Hotkeys::new(OnThread);
        // (the first two test keys free on this PC: programs of the PC may hold some, as Windows' own say)
        let mut free = Vec::new();
        for mods in ["Ctrl+Alt+", "Ctrl+Alt+Shift+", "Meta+", ""] {
            for n in (13..=24).rev() {
                let text = format!("{mods}F{n}");
                let which = if free.is_empty() { Which::Next } else { Which::OnOff };
                if free.len() < 2 && keys.set(which, &text) {
                    free.push(text);
                }
            }
        }
        let ok = (keys.current(Which::Next).is_some(), keys.current(Which::OnOff).is_some());
        // SAFETY: plain calls on this thread's own queue.
        let posted = unsafe { PostThreadMessageW(GetCurrentThreadId(), WM_HOTKEY, WPARAM(2), LPARAM(0)) }.is_ok();
        // SAFETY: as above.
        let seen = unsafe { PeekMessageW(&mut msg, None, WM_HOTKEY, WM_HOTKEY, PM_REMOVE) }.as_bool();
        keys.release();
        (ok, posted, seen && Which::of_id(msg.wParam.0) == Some(Which::OnOff))
    });
    let name = "hotkey: both hotkeys are registered with Windows on one thread (ids 1 and 2), and a press is told by \
                its id";
    match got.0 {
        (true, true) => {
            c.check(name, got.1 && got.2, &got);
        }
        // (another program, or another run at the same moment, holds a test key)
        _ => c.skipped(&format!("a test key is held by another program here ({:?})", got.0), &[name]),
    }
}

/// A registrar that says each time it is asked.
struct Telling;

impl Registrar for Telling {
    fn register(&mut self, id: i32, _mods: u32, _vk: u32) -> Result<(), u32> {
        say(&format!("asked to register {id}"));
        Ok(())
    }
    fn unregister(&mut self, id: i32) {
        say(&format!("asked to let go of {id}"));
    }
}

#[test]
#[ignore = "run by no_hotkeys_at_all_for_a_test_copy"]
fn a_copy_with_no_hotkeys() {
    if helper_asked().is_none() {
        return;
    }
    let mut keys = Hotkeys::new(Telling);
    let ok = keys.set(Which::Next, "Ctrl+Alt+Shift+F19");
    say(&format!("set {ok} current {:?}", keys.current(Which::Next)));
}

#[test]
fn no_hotkeys_at_all_for_a_test_copy() {
    let mut c = checks();
    let (code, lines, _) = run_helper("a_copy_with_no_hotkeys", "go", &[("AUTOEQSTUDIO_NO_HOTKEYS", "1")]);
    c.check(
        "hotkey: a test copy started with AUTOEQSTUDIO_NO_HOTKEYS=1 registers no key at all, and says it took it (no \
         warning shows)",
        code == 0 && lines == ["set true current Some(\"Ctrl+Alt+Shift+F19\")"],
        &(code, lines),
    );
}

#[test]
fn qt_combo_written_as_qt_writes_it() {
    let mut c = checks();
    let combo = Combo { key: 0x58, mods: qt::META | qt::CTRL | qt::ALT | qt::SHIFT | qt::KEYPAD };
    c.check(
        "hotkey: the modifiers written in Qt's order: Meta, Ctrl, Alt, Shift, Num",
        qt::text_of(combo) == "Meta+Ctrl+Alt+Shift+Num+X" && qt::text_of(Combo::UNKNOWN).is_empty(),
        &qt::text_of(combo),
    );
}
