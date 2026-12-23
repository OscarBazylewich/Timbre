//! The window rules as plain code, checked without a window (spikes\S6-modal\src\app\rules.rs, the rules of its
//! DECISION.md): each window's kind, title and size (window_parts.fit_to_screen, SH-WP-01), where it opens, and the
//! windows that block the others: a stack whose top window alone takes input, every other window of the app waiting,
//! as 1.7.17's application-modal windows do (Find blocks the tracer and Adjust the target too: "the tracer cannot get
//! input under a modal window", eq_page_files.py _wait_done). Help goes over the top window and blocks too (GH-H15,
//! GH-H16, GH-F06).

use serde_json::Value;

/// How a window stands to the others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The main window: a window of its own (taskbar button), no Windows title bar (the page draws it).
    Main,
    /// A window of its own (taskbar button) that blocks nothing: the tracer.
    Own,
    /// Help: a window of its own (taskbar button); asked for while a window blocks the others, it goes over that
    /// window, owned by it, and blocks too until it closes.
    Help,
    /// Owned by the window it opens from (no taskbar button); every other window of the app waits until it closes.
    Modal,
    /// Owned by the window it opens from (no taskbar button); blocks nothing: Adjust the target.
    Owned,
}

impl Kind {
    /// Whether its title bar has Windows' minimize and maximize buttons. 1.7.17's windows that block the others and
    /// Adjust the target are QDialogs, which have only the ✕: a minimized Find would have no taskbar button while
    /// every other window waits for it. The main window keeps Windows' styles for Snap and the taskbar (its page draws
    /// the buttons).
    pub fn title_buttons(self) -> bool {
        matches!(self, Kind::Main | Kind::Own | Kind::Help)
    }
}

pub struct Spec {
    pub label: &'static str,
    pub kind: Kind,
    /// The size it opens at, in logical pixels (Qt's device-independent pixels).
    pub size: (f64, f64),
    /// Its smallest width and height; None: left to the page's own parts.
    pub smallest: (Option<f64>, Option<f64>),
}

/// The ten windows (plan 1.4), with 1.7.17's sizes (each window's fit_to_screen call; inventory lines EW-F03,
/// EW-S01, EW-O02, EW-R02, EW-H01, GH-H03, SH-WN-01, TR-101, EQ-ADJ-01).
pub const SPECS: [Spec; 10] = [
    // (its smallest: half a 1366 px screen, with only symbols in its top bar, and 360 px of a screen or more under the
    // top bar; the banner and the compare bar add their own height while they show: room_for_bars)
    Spec { label: "main", kind: Kind::Main, size: (1200.0, 760.0), smallest: (Some(680.0), Some(420.0)) },
    Spec { label: "find", kind: Kind::Modal, size: (900.0, 720.0), smallest: (Some(680.0), Some(420.0)) },
    Spec { label: "sources", kind: Kind::Modal, size: (760.0, 820.0), smallest: (Some(560.0), Some(700.0)) },
    Spec { label: "others", kind: Kind::Modal, size: (940.0, 860.0), smallest: (Some(700.0), Some(690.0)) },
    Spec { label: "results", kind: Kind::Modal, size: (940.0, 720.0), smallest: (Some(720.0), Some(560.0)) },
    Spec { label: "history", kind: Kind::Modal, size: (760.0, 640.0), smallest: (Some(520.0), Some(380.0)) },
    Spec { label: "adjust", kind: Kind::Owned, size: (410.0, 365.0), smallest: (Some(410.0), None) },
    // (1.7.17 sizes the wait by its words: 520 px of them, 24 px round them; W12 sizes it by its page)
    Spec { label: "wait", kind: Kind::Modal, size: (568.0, 360.0), smallest: (None, None) },
    Spec { label: "help", kind: Kind::Help, size: (1000.0, 760.0), smallest: (Some(680.0), Some(420.0)) },
    Spec { label: "tracer", kind: Kind::Own, size: (1320.0, 860.0), smallest: (Some(860.0), Some(560.0)) },
];

pub fn spec(label: &str) -> Option<&'static Spec> {
    SPECS.iter().find(|s| s.label == label)
}

/// A window's title: today's words, without "…" after a name, also where a title names a control (the owner's rule,
/// plan 6.2). From what the window was opened with: Find's kind ("target" or "measurement"), All results' count
/// and run number ("count", "run").
pub fn title(label: &str, args: &Value) -> String {
    let number = |k: &str| args.get(k).and_then(Value::as_u64).unwrap_or(0);
    match label {
        // (told apart from the running 1.7.17 in the taskbar)
        "main" if crate::try_it::ON => crate::try_it::NAME.into(),
        "main" => crate::names::NAME.into(),
        "find" if args.get("kind").and_then(Value::as_str) == Some("target") => "Find a target".into(),
        "find" => "Find a measurement".into(),
        "sources" => "Sources: where Find looks".into(),
        "others" => "Other measurements of this model".into(),
        "results" => format!("All {} results of #{}", number("count"), number("run")),
        "history" => "History".into(),
        "wait" => "Image from the website".into(),
        "help" => format!("Help - {}", crate::names::NAME),
        "tracer" => format!("Trace a graph image - {}", crate::names::NAME),
        "adjust" => "Adjust the target".into(),
        other => other.into(),
    }
}

/// What fit_to_screen gives a window on a monitor whose free room (its work area: the screen less the taskbar) is
/// `free`, all in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    /// The size it opens at.
    pub open: (f64, f64),
    /// Its smallest width and height (None: left to its parts).
    pub smallest: (Option<f64>, Option<f64>),
    /// How much lower than asked its smallest height had to be (0 on a screen with room): what its lists give up.
    pub short: f64,
}

/// window_parts.fit_to_screen (app\ui\window_parts.py), line for line: the height at most free - 40 (its title bar,
/// about 31 px at 150 %, comes on top), the smallest height at most free - 80, the width at most free - 20, the
/// smallest width at most free - 40. Qt then never opens a window below its smallest size: the width is raised to it
/// as Qt's resize does.
pub fn fit(size: (f64, f64), smallest: (Option<f64>, Option<f64>), free: (f64, f64)) -> Fit {
    let ((mut w, mut h), (mut min_w, min_h)) = (size, smallest);
    let mut low = min_h;
    if free.1 > 0.0 {
        h = h.min(free.1 - 40.0);
        if let Some(m) = min_h {
            low = Some(m.min(free.1 - 80.0));
        }
    }
    if free.0 > 0.0 {
        w = w.min(free.0 - 20.0);
        if let Some(m) = min_w {
            min_w = Some(m.min(free.0 - 40.0));
        }
    }
    let open = (min_w.map_or(w, |m| w.max(m)), low.map_or(h, |l| h.max(l)));
    let short = match (min_h, low) {
        (Some(m), Some(l)) => m - l,
        _ => 0.0,
    };
    Fit { open, smallest: (min_w, low), short }
}

/// How much more the main window's smallest height is while bars this high show over its screens, on a monitor with
/// this free room (logical pixels): all of it, or what the room leaves (`fit`).
pub fn room_for_bars(high: f64, free: (f64, f64)) -> f64 {
    let Some(main) = spec("main") else { return 0.0 };
    let low = main.smallest.1.unwrap_or(0.0);
    let least = |h: f64| fit(main.size, (None, Some(h)), free).smallest.1.unwrap_or(h);
    if high.is_finite() { (least(low + high.max(0.0)) - least(low)).max(0.0) } else { 0.0 }
}

/// A rectangle in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn contains(&self, r: &Rect) -> bool {
        r.x >= self.x && r.y >= self.y && r.x + r.w <= self.x + self.w && r.y + r.h <= self.y + self.h
    }
}

/// Where a window's frame opens (its top-left, physical pixels): centred over the frame of the window it opens from,
/// as Qt centres a dialog over its parent, then moved inside the work area; a frame bigger than the area keeps its
/// top-left corner (its title bar) in it.
pub fn place(over: Rect, frame: (i32, i32), area: Rect) -> (i32, i32) {
    let x = over.x + (over.w - frame.0) / 2;
    let y = over.y + (over.h - frame.1) / 2;
    (x.min(area.x + area.w - frame.0).max(area.x), y.min(area.y + area.h - frame.1).max(area.y))
}

/// How far under the main window's top the Target row and its Adjust end (logical pixels, with no bar over the screens;
/// tests\layout\eq\eq.test.ts holds the page to it), and 6 px of room.
pub const UNDER_TARGET: f64 = 175.0;

/// Where a window opens (its top-left, physical pixels): Adjust the target at the main window's right edge, over the
/// panel, so the graph that it changes stays in sight, and no higher than under the Target row, which `bars` (their
/// height, logical pixels) make lower; every other window centred (`place`).
pub fn opens_at(label: &str, over: Rect, frame: (i32, i32), area: Rect, bars: f64, scale: f64) -> (i32, i32) {
    if label != "adjust" {
        return place(over, frame, area);
    }
    let under = ((UNDER_TARGET + bars) * scale).round() as i32;
    let y = over.y + ((over.h - frame.1) / 2).max(under);
    place(Rect { x: over.x + over.w - frame.0, y, w: frame.0, h: frame.1 }, frame, area)
}

/// What Help does when it is asked for, or when a window under it closes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HelpMove {
    /// It stays where it is (F1 in Help while it blocks the others).
    Stays,
    /// Over this window, owned by it, blocking the others.
    Over(String),
    /// A window of its own that blocks nothing.
    Own,
}

/// The windows that block the others, the lowest first, each owned by the window under it (the lowest by the window
/// it was asked from). Only the top one takes input; while the stack isn't empty, every other window of the app waits.
/// Help is in it while it goes over one of them. A blocking window asked for while Help is the top goes over Help (as
/// 1.7.17's latest modal window goes over the others); Help asked for again then moves over it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stack(Vec<String>);

impl Stack {
    pub fn labels(&self) -> &[String] {
        &self.0
    }

    pub fn top(&self) -> Option<&str> {
        self.0.last().map(String::as_str)
    }

    /// Whether a window takes input now: every window while nothing blocks, else the top one only.
    pub fn takes_input(&self, label: &str) -> bool {
        self.top().is_none_or(|t| t == label)
    }

    /// A window that blocks the others opens: it goes over the top one (or the window it opens from when nothing
    /// blocks), which is its owner.
    pub fn open(&mut self, label: &str, from: &str) -> String {
        let owner = self.top().unwrap_or(from).to_owned();
        self.0.retain(|l| l != label);
        self.0.push(label.to_owned());
        owner
    }

    /// Help is asked for: over the top window when one blocks the others, else a window of its own. Help further down
    /// (a blocking window went over it) moves over the top one, so it is never in the stack twice.
    pub fn help(&mut self) -> HelpMove {
        match self.top() {
            None => HelpMove::Own,
            Some("help") => HelpMove::Stays,
            Some(top) => {
                let over = top.to_owned();
                self.0.retain(|l| l != "help");
                self.0.push("help".into());
                HelpMove::Over(over)
            }
        }
    }

    /// A window closes (or goes by itself, as the wait when its picture comes): what Help does then, if it was right
    /// over that window. With no blocking window left under it, Help blocks nothing and leaves the stack; a blocking
    /// window over Help stays, and blocks the others as before.
    pub fn close(&mut self, label: &str) -> Option<HelpMove> {
        let i = self.0.iter().position(|l| l == label)?;
        self.0.remove(i);
        if label == "help" {
            return None;
        }
        let h = self.0.iter().position(|l| l == "help")?;
        if h != i {
            return None;
        }
        if h == 0 {
            self.0.remove(0);
            return Some(HelpMove::Own);
        }
        Some(HelpMove::Over(self.0[h - 1].clone()))
    }

    /// The window under a blocking window, which owns it: None when the window isn't in the stack, Some(None) for the
    /// lowest one (owned by the window it was asked from).
    pub fn under(&self, label: &str) -> Option<Option<&str>> {
        let i = self.0.iter().position(|l| l == label)?;
        Some(i.checked_sub(1).map(|b| self.0[b].as_str()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    // The room above the taskbar Qt says a 1920 x 1080 laptop's screen has at 150 % and 175 %, and a big screen's
    // (tests\helpers\qt.py); a window's title bar, about 32 px at 150 %, comes on top of its own size.
    const SMALL_SCREENS: [(f64, f64); 2] = [(1280.0, 672.0), (1097.0, 569.0)];
    const BIG_SCREEN: (f64, f64) = (1920.0, 1032.0);
    const TITLE_BAR: f64 = 32.0;

    fn fits(f: &Fit, screen: (f64, f64)) -> bool {
        let (min_w, min_h) = (f.smallest.0.unwrap_or(0.0), f.smallest.1.unwrap_or(0.0));
        f.open.0 <= screen.0 && f.open.1 + TITLE_BAR <= screen.1 && min_w <= screen.0 && min_h + TITLE_BAR <= screen.1
    }

    #[test]
    fn every_window_opens_within_a_laptop_s_screen_and_as_before_on_a_big_one() {
        let mut c = testkit::checks();
        for s in &SPECS {
            let small: Vec<Fit> = SMALL_SCREENS.iter().map(|&screen| fit(s.size, s.smallest, screen)).collect();
            let big = fit(s.size, s.smallest, BIG_SCREEN);
            c.check(
                &format!(
                    "fit_to_screen: {} opens within a laptop's screen (150 % and 175 %) and at 1.7.17's size on a big \
                     one",
                    s.label
                ),
                small.iter().zip(SMALL_SCREENS).all(|(f, screen)| fits(f, screen))
                    && (big.open, big.smallest, big.short) == (s.size, s.smallest, 0.0),
                &(small, big),
            );
        }
        // (the check above compares the table with itself: 1.7.17's numbers, from help_window.py and trace_window.py)
        let of = |label: &str| fit(spec(label).unwrap().size, spec(label).unwrap().smallest, BIG_SCREEN);
        let (help, tracer) = (of("help"), of("tracer"));
        c.check(
            "windows: on a screen with room, Help opens at 1000 x 760 (680 x 420 at least) and the tracer at 1320 x 860",
            (help.open, help.smallest) == ((1000.0, 760.0), (Some(680.0), Some(420.0)))
                && tracer.open == (1320.0, 860.0),
            &(help, tracer),
        );
    }

    #[test]
    fn the_smallest_sizes_of_the_tracer_and_of_the_main_window_with_its_bars() {
        let mut c = testkit::checks();
        let tracer = SMALL_SCREENS.map(|s| fit((1320.0, 860.0), spec("tracer").unwrap().smallest, s).smallest);
        c.check(
            "windows: the tracer's smallest size is 860 x 560, less high on a laptop's screen at 175 %",
            spec("tracer").unwrap().smallest == (Some(860.0), Some(560.0))
                && tracer == [(Some(860.0), Some(560.0)), (Some(860.0), Some(489.0))],
            &tracer,
        );
        let bars = |high: f64, screen| room_for_bars(high, screen);
        let got = [
            bars(0.0, BIG_SCREEN),
            bars(160.0, BIG_SCREEN),
            bars(160.0, SMALL_SCREENS[1]),
            bars(f64::NAN, BIG_SCREEN),
            bars(-5.0, BIG_SCREEN),
            // (a monitor that says nothing of its room)
            bars(160.0, (0.0, 0.0)),
        ];
        c.check(
            "windows: the bars over the main window's screens add their height to its smallest height, as far as the \
             screen has room",
            got == [0.0, 160.0, 69.0, 0.0, 0.0, 160.0],
            &got,
        );
    }

    #[test]
    fn fit_to_screen_gives_1_7_17_s_numbers() {
        let mut c = testkit::checks();
        // (worked out from window_parts.fit_to_screen by hand, for each kind of call it gets)
        let got = [
            fit((900.0, 720.0), (Some(680.0), Some(420.0)), (1280.0, 672.0)),
            fit((760.0, 820.0), (Some(560.0), Some(700.0)), (1097.0, 569.0)),
            fit((1200.0, 760.0), (None, None), (1097.0, 569.0)),
            fit((410.0, 365.0), (Some(410.0), None), (400.0, 300.0)),
            // (a monitor that says nothing of its room: the sizes as asked)
            fit((900.0, 720.0), (Some(680.0), Some(420.0)), (0.0, 0.0)),
        ];
        let want = [
            Fit { open: (900.0, 632.0), smallest: (Some(680.0), Some(420.0)), short: 0.0 },
            Fit { open: (760.0, 529.0), smallest: (Some(560.0), Some(489.0)), short: 211.0 },
            Fit { open: (1077.0, 529.0), smallest: (None, None), short: 0.0 },
            Fit { open: (380.0, 260.0), smallest: (Some(360.0), None), short: 0.0 },
            Fit { open: (900.0, 720.0), smallest: (Some(680.0), Some(420.0)), short: 0.0 },
        ];
        c.check(
            "fit_to_screen: height at most free - 40, smallest height at most free - 80, width at most free - 20, \
             smallest width at most free - 40 (1.7.17's numbers)",
            got == want,
            &got,
        );
    }

    #[test]
    fn a_window_opens_centred_over_its_owner_and_inside_the_work_area() {
        let mut c = testkit::checks();
        let area = Rect { x: 0, y: 0, w: 1920, h: 1140 };
        let main = Rect { x: 360, y: 190, w: 1200, h: 760 };
        let second = Rect { x: 1920, y: 0, w: 2560, h: 1400 };
        let got = [
            place(main, (900, 700), area),
            // (an owner near an edge: moved in; a frame bigger than the area keeps its title bar in it)
            place(Rect { x: 1700, y: 900, w: 400, h: 300 }, (900, 700), area),
            place(main, (2000, 1300), area),
            // (an owner on a second monitor: inside that monitor's work area)
            place(Rect { x: 1900, y: 100, w: 600, h: 400 }, (900, 700), second),
        ];
        c.check(
            "windows: a window opens centred over the window it opens from, moved inside its monitor's work area",
            got == [(510, 220), (1020, 440), (0, 0), (1920, 0)],
            &got,
        );
    }

    #[test]
    fn adjust_the_target_opens_at_the_right_beside_the_graph() {
        let mut c = testkit::checks();
        let area = Rect { x: 0, y: 0, w: 1920, h: 1140 };
        let main = Rect { x: 360, y: 190, w: 1200, h: 760 };
        let frame = (410, 396);
        let got = [
            opens_at("adjust", main, frame, area, 0.0, 1.0),
            // (the main window half out of the screen, and one narrower than Adjust at the screen's left edge)
            opens_at("adjust", Rect { x: 1300, ..main }, frame, area, 0.0, 1.0),
            opens_at("adjust", Rect { x: 0, w: 300, ..main }, frame, area, 0.0, 1.0),
        ];
        let others: Vec<&str> = SPECS
            .iter()
            .map(|s| s.label)
            .filter(|l| *l != "adjust" && opens_at(l, main, frame, area, 71.0, 1.0) != place(main, frame, area))
            .collect();
        c.check(
            "windows: Adjust the target opens at the main window's right edge, beside the graph, inside the work area; \
             every other window opens centred",
            got == [(1150, 372), (1510, 372), (0, 372)] && others.is_empty(),
            &(got, others),
        );
        // (the Target row ends 169 px under the main window's top, and lower by the bars over the screens)
        let laptop = Rect { x: 0, y: 0, w: 1920, h: 1008 };
        let low = Rect { x: 60, y: 30, w: 1800, h: 948 };
        let got = [
            opens_at("adjust", main, frame, area, 71.0, 1.0),
            // (a laptop at 150 %, without the bars and with one; and with no room for it lower)
            opens_at("adjust", low, (615, 594), laptop, 0.0, 1.5),
            opens_at("adjust", low, (615, 594), laptop, 71.0, 1.5),
            opens_at("adjust", low, (615, 594), laptop, 400.0, 1.5),
        ];
        c.check(
            "windows: Adjust the target opens under the Target row, also with bars over the page that make the row \
             lower, as far as the screen has room",
            got == [(1150, 436), (1245, 293), (1245, 399), (1245, 414)],
            &got,
        );
    }

    #[test]
    fn titles_are_today_s_words() {
        let mut c = testkit::checks();
        let none = json!({});
        let titles: Vec<String> = SPECS.iter().map(|s| title(s.label, &none)).collect();
        // (1.7.17's words: EW-S01 less its "…" (plan 6.2), EW-O01, EW-H01, TR-1101, GH-H02, TR-101, EQ-ADJ-01,
        // SH-WN-01)
        c.check(
            "windows: each window's title is today's words, with no \"…\"",
            titles
                == [
                    "AutoEQ Studio",
                    "Find a measurement",
                    "Sources: where Find looks",
                    "Other measurements of this model",
                    "All 0 results of #0",
                    "History",
                    "Adjust the target",
                    "Image from the website",
                    "Help - AutoEQ Studio",
                    "Trace a graph image - AutoEQ Studio",
                ]
                && titles.iter().all(|t| !t.contains('…')),
            &titles,
        );
        let opened = [title("find", &json!({"kind": "target"})), title("results", &json!({"count": 324, "run": 2}))];
        c.check(
            "windows: Find's title names its kind, All results' its count and run",
            opened == ["Find a target", "All 324 results of #2"],
            &opened,
        );
    }

    #[test]
    fn only_the_main_window_the_tracer_and_help_have_minimize_and_maximize() {
        let mut c = testkit::checks();
        let with: Vec<&str> = SPECS.iter().filter(|s| s.kind.title_buttons()).map(|s| s.label).collect();
        c.check(
            "windows: the windows that block the others and Adjust the target have only the ✕",
            with == ["main", "help", "tracer"],
            &with,
        );
    }

    #[test]
    fn the_windows_are_the_contract_s_and_the_capabilities() {
        let mut c = testkit::checks();
        let labels: Vec<&str> = SPECS.iter().map(|s| s.label).collect();
        let contract: Vec<&str> = studio::windows::WindowLabel::ALL.iter().map(|w| w.as_str()).collect();
        let caps = base::files::read_json(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities").join("default.json"),
        );
        let listed: Vec<String> = caps
            .as_ref()
            .and_then(|v| v.get("windows"))
            .and_then(|w| w.as_list())
            .map(|l| l.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect())
            .unwrap_or_default();
        c.check(
            "windows: the ten windows are the contract's labels, and Tauri's capabilities name each (without it a page's \
             events and file pickers are refused)",
            labels == contract && listed == labels,
            &(labels.clone(), contract.clone(), listed),
        );
    }

    fn stack(labels: &[&str]) -> Stack {
        Stack(labels.iter().map(|l| (*l).to_owned()).collect())
    }

    #[test]
    fn only_the_top_blocking_window_takes_input() {
        let mut c = testkit::checks();
        let mut s = Stack::default();
        let all_take = SPECS.iter().all(|w| s.takes_input(w.label));
        let owners = [s.open("find", "main"), s.open("sources", "find")];
        let taking: Vec<&str> = SPECS.iter().map(|w| w.label).filter(|l| s.takes_input(l)).collect();
        // (a stale request from a window that waits still goes over the top one)
        let stale = s.open("history", "tracer");
        c.check(
            "windows: while a window blocks the others, only the top one takes input (the tracer, Adjust the target \
             and a Help of its own wait too); a request from a waiting window goes over the top one",
            all_take && owners == ["main", "find"] && taking == ["sources"] && stale == "sources",
            &(owners, taking, stale),
        );
    }

    #[test]
    fn help_goes_over_the_top_blocking_window_and_stays_there_for_its_own_f1() {
        let mut c = testkit::checks();
        let mut s = Stack::default();
        let own = s.help();
        let empty = s.labels().is_empty();
        s.open("find", "main");
        let over = s.help();
        let blocks = s.takes_input("help") && !s.takes_input("find") && !s.takes_input("main");
        let stays = s.help();
        let closed = s.close("help");
        c.check(
            "windows: Help from a window that blocks nothing is a window of its own; over Find it blocks too; F1 in \
             Help keeps it there; closed, Find takes input again",
            own == HelpMove::Own
                && empty
                && over == HelpMove::Over("find".into())
                && blocks
                && stays == HelpMove::Stays
                && closed.is_none()
                && s.labels() == ["find"],
            &s,
        );
    }

    #[test]
    fn help_follows_when_the_window_under_it_closes_by_itself() {
        let mut c = testkit::checks();
        // the wait gets its picture and closes, then Find closes (eq_page_files.py _wait_done)
        let mut s = stack(&["find", "wait", "help"]);
        let first = (s.close("wait"), s.labels().to_vec());
        let second = (s.close("find"), s.labels().to_vec());
        c.check(
            "windows: Help follows when the window under it closes by itself, and blocks nothing once none is left",
            first == (Some(HelpMove::Over("find".into())), vec!["find".to_owned(), "help".to_owned()])
                && second == (Some(HelpMove::Own), vec![]),
            &(first, second),
        );
        // a window further down goes: Help stays over the same one; a window that isn't open, or with no Help over it
        let mut s = stack(&["find", "sources", "help"]);
        let further = (s.close("find"), s.labels().to_vec(), s.close("history"));
        let mut t = stack(&["find", "sources"]);
        let plain = (t.close("sources"), t.labels().to_vec());
        c.check(
            "windows: a window further down going, or one with no Help over it, leaves Help where it is",
            further == (None, vec!["sources".to_owned(), "help".to_owned()], None)
                && plain == (None, vec!["find".to_owned()]),
            &(further, plain),
        );
    }

    #[test]
    fn a_blocking_window_asked_for_over_help_keeps_blocking_when_the_window_under_help_goes() {
        let mut c = testkit::checks();
        // Help over Find; a request from Find (which waits) puts Sources over Help, owned by Help
        let mut s = stack(&["find", "help"]);
        let owner = s.open("sources", "find");
        let gone = s.close("find");
        let blocks = s.takes_input("sources") && !s.takes_input("help") && !s.takes_input("main");
        c.check(
            "windows: a blocking window asked for over Help keeps blocking when the window under Help goes",
            owner == "help" && gone == Some(HelpMove::Own) && s.labels() == ["sources"] && blocks,
            &(owner, gone, s.clone()),
        );
        // Help asked for again (F1 in Sources) moves over the top, never in the stack twice
        let mut s = stack(&["find", "help", "sources"]);
        let moved = s.help();
        c.check(
            "windows: Help asked for again moves over the top window, and the windows' owners follow the stack",
            moved == HelpMove::Over("sources".into())
                && s.labels() == ["find", "sources", "help"]
                && s.under("sources") == Some(Some("find"))
                && s.under("help") == Some(Some("sources"))
                && s.under("find") == Some(None)
                && s.under("tracer").is_none(),
            &s,
        );
    }
}
