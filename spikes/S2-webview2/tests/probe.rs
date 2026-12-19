//! Spike S2's checks: each answer of DECISION.md as measured on the test build (WebView2 159, Tauri 2.13.1), so a
//! later WebView2 that behaves otherwise fails here and says what changed. The test build runs on a desktop of its
//! own (launch.rs): nothing shows on the owner's screen and nothing takes the focus. Four runs, each once for all the
//! checks that read it: "main" (every measurement), "browser_keys_off" (Tauri's browser_accelerator_keys(false)),
//! and two with a Chromium option that sets a media feature from the start.

mod launch;

use std::sync::OnceLock;

use serde_json::{Value, json};

fn run(case: &'static str) -> &'static launch::Run {
    static MAIN: OnceLock<launch::Run> = OnceLock::new();
    static KEYS_OFF: OnceLock<launch::Run> = OnceLock::new();
    static MOTION: OnceLock<launch::Run> = OnceLock::new();
    static CONTRAST: OnceLock<launch::Run> = OnceLock::new();
    let (cell, option) = match case {
        "main" => (&MAIN, None),
        "browser_keys_off" => (&KEYS_OFF, None),
        "reduced_motion_switch" => (&MOTION, Some("--force-prefers-reduced-motion")),
        "high_contrast_switch" => (&CONTRAST, Some("--force-high-contrast")),
        _ => unreachable!("no case {case}"),
    };
    cell.get_or_init(|| {
        let r = launch::run(case, option);
        assert!(
            r.report.is_object() && r.report.get("failed").is_none(),
            "the test build's {case} run gave no report (exit code {}): {}",
            r.exit_code,
            r.report
        );
        r
    })
}

fn main_report() -> &'static Value {
    &run("main").report
}

/// The page's events of `kind` (keydown, keyup…) for `code`.
fn page<'a>(seen: &'a Value, kind: &str, code: &str) -> Vec<&'a Value> {
    seen["page"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["type"] == json!(kind) && (code.is_empty() || e["code"] == json!(code)))
        .collect()
}

/// The program's log entries that WebView2's AcceleratorKeyPressed gave for one virtual key.
fn accelerator(seen: &Value, vk: u64) -> Vec<&Value> {
    seen["program"].as_array().into_iter().flatten().filter(|e| e["vk"] == json!(vk)).collect()
}

fn program_messages(list: &Value) -> Vec<String> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["message"].as_str().map(|m| format!("{} at {}", m, e["window"].as_str().unwrap_or("?"))))
        .collect()
}

#[test]
fn the_test_build_runs_on_a_desktop_of_its_own_and_ends_cleanly() {
    for case in ["main", "browser_keys_off", "reduced_motion_switch", "high_contrast_switch"] {
        let r = run(case);
        assert_eq!(r.exit_code, 0, "{case}: the test build ends by itself, exit code 0");
        // (a hang shows here: a run takes 0.4 to 4 s on this PC, measured 2026-12-19)
        assert!(r.seconds < 60.0, "{case}: the run took {:.1} s", r.seconds);
        assert_eq!(
            r.report["private_desktop"],
            json!(true),
            "{case}: on a desktop of its own: {}",
            r.report["desktop"]
        );
    }
    let r = main_report();
    assert_eq!(r["menus_left_showing"], json!(0), "no menu left showing at the end");
    assert_eq!(r["slow_calls"], json!([]), "no call to the page took over half a second: {}", r["slow_calls"]);
    assert_eq!(r["watching_keys"], json!(true), "the program watches WebView2's AcceleratorKeyPressed");
    for case in ["main", "browser_keys_off"] {
        let ready = &run(case).report["keys_ready"];
        assert_eq!(
            ready["came"],
            json!(true),
            "{case}: a posted key reached the page before the measurements: {ready}"
        );
    }
}

#[test]
fn f1_reaches_the_page_as_a_key_and_the_program_sees_it_first() {
    let k = &main_report()["keys_real"];
    let to_keys = &k["to_the_keyboard_window"];
    assert_eq!(
        to_keys["class"],
        json!("Chrome_WidgetWin_1"),
        "Windows sends a key to the browser's Chrome_WidgetWin_1"
    );
    assert_eq!(page(&to_keys["seen"], "keydown", "F1").len(), 1, "F1 reaches the page as one keydown: {}", to_keys);
    assert_eq!(page(&to_keys["seen"], "keyup", "F1").len(), 1, "and one keyup");
    assert_eq!(to_keys["help"], json!(1), "the page's F1 rule opens Help once");
    let seen_first = accelerator(&to_keys["seen"], 0x70);
    assert!(
        seen_first.len() == 2 && seen_first.iter().all(|e| e["handled_before"] == json!(false)),
        "the program gets F1's down and up first (AcceleratorKeyPressed), and nothing of Tauri's takes it: {}",
        to_keys["seen"]["program"]
    );
    // a key posted to the page's own window (not where Windows sends keys) skips AcceleratorKeyPressed
    let to_page = &k["to_the_page_window"];
    assert!(to_page["arrived"] == json!(true) && accelerator(&to_page["seen"], 0x70).is_empty(), "{}", to_page);
}

#[test]
fn a_held_f1_opens_help_once_its_repeats_are_marked() {
    for group in ["keys_real", "keys_synthetic"] {
        let held = &main_report()[group]["held_f1"];
        let repeats: Vec<bool> =
            page(&held["seen"], "keydown", "F1").iter().map(|e| e["repeat"].as_bool().unwrap_or(false)).collect();
        assert_eq!(repeats, [false, true, true, true], "{group}: a held F1's keydowns, the repeats marked: {held}");
        assert_eq!(held["help"], json!(1), "{group}: Help opens once for a held F1");
    }
    let real = accelerator(&main_report()["keys_real"]["held_f1"]["seen"], 0x70);
    let was_down: Vec<bool> = real.iter().map(|e| e["was_down"].as_bool().unwrap_or(false)).collect();
    assert_eq!(was_down, [false, true, true, true, true], "the program sees the repeats too (WasKeyDown)");
}

#[test]
fn ctrl_f1_reaches_the_page_with_ctrl_and_opens_nothing() {
    for group in ["keys_real", "keys_synthetic"] {
        let c = &main_report()[group]["ctrl_f1"];
        let downs = page(&c["seen"], "keydown", "F1");
        assert!(downs.len() == 1 && downs[0]["ctrl"] == json!(true), "{group}: Ctrl+F1 comes with Ctrl: {c}");
        assert_eq!(c["help"], json!(0), "{group}: Ctrl+F1 opens nothing");
    }
    // a posted message carries no key state: the Ctrl key's own messages alone don't make the page see Ctrl
    let only = &main_report()["keys_real"]["ctrl_f1_messages_only"];
    let downs = page(&only["seen"], "keydown", "F1");
    assert!(downs.len() == 1 && downs[0]["ctrl"] == json!(false), "Ctrl's messages without its key state: {only}");
}

#[test]
fn f1_in_a_text_box_opens_help_and_a_hotkey_box_takes_f1() {
    for group in ["keys_real", "keys_synthetic"] {
        let t = &main_report()[group]["f1_in_text_box"];
        assert!(t["help"] == json!(1) && t["text"]["value"] == json!("abc"), "{group}: F1 in a text box: {t}");
        let h = &main_report()[group]["f1_in_hotkey_box"];
        assert!(h["help"] == json!(0) && h["hotkeys"] == json!(["F1"]), "{group}: a hotkey box records F1: {h}");
    }
}

#[test]
fn alt_space_in_the_page_never_reaches_windows_window_menu() {
    let w = &main_report()["window_menu"];
    for (name, a) in [("posted", &w["alt_space_real"]), ("let through to Windows", &w["let_through"]["alt_space_real"])]
    {
        assert_eq!(a["key_state_set"], json!(true), "{name}: Alt held in the browser's key state");
        assert!(page(a, "keydown", "Space").is_empty(), "{name}: the page never gets Space's keydown: {}", a["page"]);
        assert_eq!(page(a, "keyup", "Space").len(), 1, "{name}: only its keyup");
        assert!(
            program_messages(&a["program"]).is_empty(),
            "{name}: no message reaches the program's windows (no WM_SYSCHAR, no WM_SYSCOMMAND): {}",
            a["program"]
        );
        let space = accelerator(a, 0x20);
        assert!(
            space.first().is_some_and(|e| e["accelerator_key"] == json!("system key down") && e["alt"] == json!(true)),
            "{name}: the program sees Alt+Space as a system key down (AcceleratorKeyPressed): {}",
            a["program"]
        );
    }
    let s = &w["alt_space_synthetic"];
    let arrived =
        s["page"].as_array().is_some_and(|p| p.iter().any(|e| e["type"] == json!("keydown") && e["key"] == json!(" ")));
    assert!(
        arrived && s["program"].is_array() && program_messages(&s["program"]).is_empty(),
        "synthetic Alt+Space reaches the page (its keydown too) and no window: {s}"
    );
}

#[test]
fn a_right_click_on_a_drag_region_reaches_the_window_as_a_title_bar_click() {
    let w = &main_report()["window_menu"];
    let r = &w["right_click_drag_region"];
    for id in ["grow", "brand"] {
        assert_eq!(
            r[id][0],
            json!({"answer": 2, "class": "Chrome_WidgetWin_0"}),
            "over the drag region ({id}), WebView2's own window of the program answers HTCAPTION (title bar)"
        );
    }
    assert_eq!(r["tb-help"][0]["answer"], json!(1), "a no-drag button in the bar is the page (HTCLIENT)");
    let messages = program_messages(&r["right_click"]["program"]);
    assert_eq!(
        messages,
        [
            "WM_NCRBUTTONDOWN at Chrome_WidgetWin_0",
            "WM_NCRBUTTONUP at Chrome_WidgetWin_0",
            "WM_NCRBUTTONUP at the program's window"
        ],
        "the drag region's window passes the right button's release to the program's window, nothing else"
    );
    let up = &r["right_click"]["program"][2];
    assert_eq!(up["wparam"], json!(2), "with HTCAPTION");
    assert!(r["right_click"]["page"] == json!([]), "the page gets nothing of it");
    let lt = &w["let_through"]["right_click_drag_region"]["program"];
    assert!(
        program_messages(lt).contains(&"WM_NCRBUTTONUP at the program's window".to_string())
            && !lt.to_string().contains("WM_CONTEXTMENU")
            && !lt.to_string().contains("menu_window"),
        "Windows' own handling of it makes no WM_CONTEXTMENU and opens no menu: {lt}"
    );
}

#[test]
fn the_program_can_open_the_window_menu_itself() {
    let r = main_report();
    assert_eq!(r["style"]["system_menu"], json!(true), "the window has a system menu (WS_SYSMENU)");
    let lt = &r["window_menu"]["let_through"];
    assert_eq!(
        lt["track_popup_menu_by_the_program"]["program"][0],
        json!({"class": "#32768", "menu_window": "refused before it was made"}),
        "TrackPopupMenu on the system menu, called by the program, makes a menu window (refused here): {lt}"
    );
    for (sent, message) in
        [("sc_keymenu_to_the_window", "WM_SYSCOMMAND"), ("wm_contextmenu_to_the_window", "WM_CONTEXTMENU")]
    {
        assert!(
            program_messages(&lt[sent]).contains(&format!("{message} at the program's window"))
                && !lt[sent].to_string().contains("menu_window"),
            "{sent}: Windows' default handling opens no menu on a desktop of its own: {}",
            lt[sent]
        );
    }
}

#[test]
fn the_media_features_agree_with_windows_settings_at_start() {
    let r = main_report();
    let w = &r["windows_settings"];
    let m = &r["media"]["at_start"];
    assert_eq!(m["reduce"], json!(w["animation_effects"] == json!(false)), "prefers-reduced-motion: {m} {w}");
    assert!(w["contrast_theme"].is_boolean() && m["forced"] == w["contrast_theme"], "forced-colors: {m} {w}");
    let dark = w["apps_use_light_theme"] == json!(false) && w["contrast_theme"] == json!(false);
    assert_eq!(m["dark"], json!(dark), "prefers-color-scheme: {m} {w}");
    assert_eq!(m["changes"], json!({"dark": 0, "forced": 0, "more": 0, "reduce": 0}), "no change while it loads");
}

#[test]
fn tauri_sets_the_color_scheme_itself_and_changes_it_live() {
    let r = main_report();
    let w = &r["windows_settings"];
    let dark = w["apps_use_light_theme"] == json!(false) && w["contrast_theme"] == json!(false);
    assert_eq!(
        r["media"]["webview_preferred_color_scheme"],
        json!(if dark { "dark" } else { "light" }),
        "Tauri gives the web view Windows' app mode itself, never \"auto\""
    );
    let steps: Vec<Value> = r["media"]["tauri_set_theme"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| json!([t["set"], t["as_expected"], t["media"]["dark"], t["media"]["changes"]["dark"]]))
        .collect();
    let follow_changes = if dark { 2 } else { 3 };
    assert_eq!(
        steps,
        [
            json!(["light", true, false, 1]),
            json!(["dark", true, true, 2]),
            json!(["follow", true, dark, follow_changes])
        ],
        "each change of the colour scheme reaches the page live, with one change event"
    );
}

#[test]
fn emulated_media_features_change_the_page_live() {
    let e = &main_report()["media"]["emulated"];
    let reduce = &e[0]["media"];
    assert!(reduce["reduce"] == json!(true) && reduce["transition"] == json!("0s"), "reduced motion: {reduce}");
    let forced = &e[1]["media"];
    assert!(
        forced["forced"] == json!(true) && forced["author_red_text"] != json!("rgb(255, 0, 0)"),
        "forced colours replace the page's own colours: {forced}"
    );
    assert_eq!(e[2]["media"]["dark"], json!(false), "light");
    assert_eq!(e[3]["media"]["dark"], json!(true), "dark");
    for step in e.as_array().unwrap() {
        assert!(step["back"]["reduce"] == json!(false) && step["back"]["forced"] == json!(false), "back: {step}");
    }
}

#[test]
fn browser_options_turn_reduced_motion_and_forced_colors_on_from_the_start() {
    let m = &run("reduced_motion_switch").report["media"];
    assert!(m["reduce"] == json!(true) && m["transition"] == json!("0s"), "--force-prefers-reduced-motion: {m}");
    let c = &run("high_contrast_switch").report["media"];
    assert!(
        c["forced"] == json!(true) && c["more"] == json!(true) && c["author_red_text"] != json!("rgb(255, 0, 0)"),
        "--force-high-contrast: forced colours (Windows' own) and prefers-contrast: more: {c}"
    );
}

fn steps(group: &str) -> Vec<(String, Value)> {
    main_report()["focus"][group]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["step"].as_str().unwrap_or_default().to_string(), s["state"].clone()))
        .collect()
}

#[test]
fn focus_visible_alone_differs_from_the_focus_frame() {
    let f = &main_report()["focus"];
    let visible: Vec<(String, bool)> =
        steps("synthetic").into_iter().map(|(n, s)| (n, s["visible"].as_bool().unwrap_or(false))).collect();
    let find = |name: &str| visible.iter().find(|(n, _)| n == name).map(|(_, v)| *v);
    // where :focus-visible matches but 1.7.17 shows no frame
    assert_eq!(f["at_load"]["visible"], json!(true), "a control focused as the window opens: {}", f["at_load"]);
    assert_eq!(find("click First, then Shift alone"), Some(true), "Shift alone");
    assert_eq!(find("Tab (ring on), then a mouse press on that control"), Some(true), "a press on the ringed control");
    assert_eq!(find("click a text box"), Some(true), "a text box clicked");
    // the option that keeps it off
    assert_eq!(find("a key, then the page moves the focus with focusVisible: false"), Some(false), "focusVisible");
}

#[test]
fn the_keyboard_rule_makes_the_ring_follow_the_focus_frame_rules() {
    let f = &main_report()["focus"];
    assert_eq!(f["after_load"]["ring"], json!(false), "no ring in a window that opened, until a key");
    // the ring each step shows with the rule, as 1.7.17's frame (GH-R02, R03, R05, R08)
    let want = [
        ("click Second", false),
        ("then Tab", true),
        ("then Shift+Tab", true),
        ("click First", false),
        ("click First, then Shift alone", false),
        ("click First, then Ctrl+M", false),
        ("click First, then Space", true),
        ("click First, then the letter a", true),
        ("click First, then the right arrow", true),
        ("Tab (ring on), then a click on words that are not a control", false),
        ("Tab (ring on), then a mouse press on that control", false),
        ("and its release", false),
        ("click First, then the wheel over the drop-down", false),
        ("click the first round button, then the down arrow", true),
        ("click a text box", false),
        ("Esc, then the page moves the focus", true),
        ("a click, then the page moves the focus", false),
        ("Tab (ring on)", true),
        ("another window of the program active", false),
        ("the window active again", true),
    ];
    let got: Vec<(String, Value)> = steps("synthetic");
    for (name, ring) in want {
        let s = got.iter().find(|(n, _)| n == name).map(|(_, s)| s.clone()).unwrap_or(Value::Null);
        assert_eq!(s["ring"], json!(ring), "{name}: ring {ring}: {s}");
    }
    let real: Vec<(String, Value)> = steps("real");
    for (name, ring) in [
        ("click Second", false),
        ("then Tab", true),
        ("click First", false),
        ("then Shift alone", false),
        ("click First, then Space", true),
    ] {
        let s = real.iter().find(|(n, _)| n == name).map(|(_, s)| s.clone()).unwrap_or(Value::Null);
        assert_eq!(s["ring"], json!(ring), "real messages, {name}: ring {ring}: {s}");
    }
}

#[test]
fn the_ring_is_drawn_outside_the_control_in_the_theme_colours() {
    let f = &main_report()["focus"];
    for id in ["b1", "pill", "cb", "sel", "slider"] {
        let l = &f["looks"][id];
        assert!(
            l["ring"] == json!(true)
                && l["outline"].as_str().unwrap_or_default().starts_with("solid")
                && l["offset"] != json!("0px")
                && l["shadow"].as_str().unwrap_or_default().ends_with("0px 0px 0px 1px"),
            "{id}: a solid outline with a gap and a 1 px inner line: {l}"
        );
    }
    let tab = &f["looks"]["tab1"]["after"];
    assert_eq!(tab["inset"], json!("-3px -4px -3px -4px"), "a tab with no padding, 6 px from the next: 4 px out");
    assert_eq!(tab["radius"], json!("7px"), "its corners");
    assert_eq!(f["looks"]["name"]["ring"], json!(false), "a text box keeps its own look");
    let t = &f["theme_changes"];
    assert_ne!(t["light"]["outline"], t["dark"]["outline"], "the ring's colour follows the theme live (GH-R10)");
    assert_eq!(t["contrast theme"]["shadow"], json!("none"), "forced colours drop the inner line: {}", t);
}

#[test]
fn a_move_of_the_focus_costs_under_a_millisecond() {
    let c = &main_report()["focus"]["cost"];
    assert!(c["median_ms"].as_f64().is_some_and(|m| m < 1.0), "300 moves of the focus with the ring: {c}");
}

#[test]
fn the_name_box_counts_utf16_and_keeps_emoji_whole() {
    let e = &main_report()["emoji"];
    assert!(e["value"]["utf16"] == json!(4) && e["value"]["code_points"] == json!(3), "A, an emoji, B: {}", e["value"]);
    assert_eq!(e["through_tauri"]["ok"], json!({"chars": 3, "text": "A\u{1F600}B", "utf16": 4}), "Rust counts 3");
    assert_eq!(e["caret_between_halves"]["start"], json!(2), "the box keeps a caret set between the two halves");
    assert_eq!(e["typed_between_halves"]["hex"], json!("41 1f600 78 42"), "a letter typed there goes after the emoji");
    assert_eq!(e["wm_char_pair"]["hex"], json!("1f600"), "two WM_CHAR halves make one emoji");
    assert_eq!(e["maxlength_3"]["hex"], json!("1f600"), "maxlength counts UTF-16: one emoji of two fits in 3");
    assert_eq!(e["same_text_again"]["start"], json!(3), "the same text set again keeps the caret");
    assert_eq!(e["keys"].as_array().map(Vec::len), Some(6), "six kinds of character");
    for k in e["keys"].as_array().unwrap() {
        assert_eq!(k["left_arrow"]["start"], json!(1), "{}: the left arrow jumps over it whole", k["what"]);
        let back = if k["what"] == json!("e with a combining accent") { "41 65" } else { "41" };
        assert_eq!(k["backspace"]["hex"], json!(back), "{}: Backspace", k["what"]);
    }
}

#[test]
fn a_lone_surrogate_breaks_tauri_s_channel_and_the_devtools_protocol() {
    let e = &main_report()["emoji"];
    let refused = e["lone_surrogate_through_tauri"]["refused"].as_str().unwrap_or_default();
    assert!(
        refused.contains("hex escape"),
        "Tauri's channel refuses a lone surrogate: {}",
        e["lone_surrogate_through_tauri"]
    );
    let d = &e["lone_surrogate_in_a_devtools_answer"];
    assert!(
        d["no_answer"].is_string() && d["next_call_answers"] == json!(true),
        "no answer comes, the next call works: {d}"
    );
}

#[test]
fn ctrl_z_brings_typed_text_back_only_after_a_replace_as_an_edit() {
    let u = &main_report()["emoji"]["undo"];
    assert_eq!(
        u["replaceAsEdit"]["after_ctrl_z"]["value"],
        json!("typed name "),
        "select all, insertText, Ctrl+Z: {u}"
    );
    assert_eq!(
        u["replaceValue"]["after_ctrl_z"]["value"],
        json!("typed name"),
        "value set by code: the typed text is gone"
    );
}

#[test]
fn f5_reloads_the_page_unless_the_browser_keys_are_off() {
    let on = &main_report()["browser_keys"];
    let off = &run("browser_keys_off").report["browser_keys"];
    assert!(
        on["f5_reloaded"] == json!(true) && on["page_got_f5"] == json!(false) && on["f1_arrived"] == json!(true),
        "WebView2's default: the browser takes F5 and loads the page again: {on}"
    );
    assert!(
        off["f5_reloaded"] == json!(false) && off["page_got_f5"] == json!(true) && off["f1_arrived"] == json!(true),
        "browser keys off: F5 comes to the page: {off}"
    );
    assert!(
        on["ctrl_equal_zoomed"] == json!(false) && off["ctrl_equal_zoomed"] == json!(false),
        "Ctrl+= zooms nothing"
    );
    assert_eq!(accelerator(&json!({"program": off["program_after_f5"]}), 0x74).len(), 2, "the program still sees F5");
}
