//! The window rules as plain code, checked by cargo test without a window: each window's kind, title and size
//! (window_parts.fit_to_screen, SH-WP-01), where it opens, and the windows that block the others: a stack whose top
//! window alone takes input, every other window of the app waiting, as 1.7.17's application-modal windows do (Find
//! blocks the tracer and Adjust the target too: "the tracer cannot get input under a modal window",
//! eq_page_files.py _wait_done). Help goes over the top window and blocks too (GH-H15, GH-H16, GH-F06).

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
    Spec { label: "main", kind: Kind::Main, size: (1200.0, 760.0), smallest: (None, None) },
    Spec { label: "find", kind: Kind::Modal, size: (900.0, 720.0), smallest: (Some(680.0), Some(420.0)) },
    Spec { label: "sources", kind: Kind::Modal, size: (760.0, 820.0), smallest: (Some(560.0), Some(700.0)) },
    Spec { label: "others", kind: Kind::Modal, size: (940.0, 860.0), smallest: (Some(700.0), Some(690.0)) },
    Spec { label: "results", kind: Kind::Modal, size: (940.0, 720.0), smallest: (Some(720.0), Some(560.0)) },
    Spec { label: "history", kind: Kind::Modal, size: (760.0, 640.0), smallest: (Some(520.0), Some(380.0)) },
    // (1.7.17 sizes the wait by its words: 520 px of them, 24 px round them; a stand-in height here)
    Spec { label: "wait", kind: Kind::Modal, size: (568.0, 360.0), smallest: (None, None) },
    Spec { label: "help", kind: Kind::Help, size: (1000.0, 760.0), smallest: (Some(680.0), Some(420.0)) },
    Spec { label: "tracer", kind: Kind::Own, size: (1320.0, 860.0), smallest: (None, None) },
    Spec { label: "adjust", kind: Kind::Owned, size: (410.0, 365.0), smallest: (Some(410.0), None) },
];

pub fn spec(label: &str) -> Option<&'static Spec> {
    SPECS.iter().find(|s| s.label == label)
}

/// A window's title: today's words, without "…" after a name, also where a title names a control (the owner's rule,
/// plan 6.2). `find_kind`: Find's kind ("target" or "measurement"); `results`: All results' count and run number.
pub fn title(label: &str, find_kind: Option<&str>, results: (u32, u32)) -> String {
    match label {
        "main" => "AutoEQ Studio".into(),
        "find" if find_kind == Some("target") => "Find a target".into(),
        "find" => "Find a measurement".into(),
        "sources" => "Sources: where Find looks".into(),
        "others" => "Other measurements of this model".into(),
        "results" => format!("All {} results of #{}", results.0, results.1),
        "history" => "History".into(),
        "wait" => "Image from the website".into(),
        "help" => "Help - AutoEQ Studio".into(),
        "tracer" => "Trace a graph image - AutoEQ Studio".into(),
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
        for s in &SPECS {
            for screen in SMALL_SCREENS {
                let f = fit(s.size, s.smallest, screen);
                assert!(fits(&f, screen), "{} on {screen:?}: {f:?}", s.label);
            }
            let big = fit(s.size, s.smallest, BIG_SCREEN);
            assert_eq!((big.open, big.smallest, big.short), (s.size, s.smallest, 0.0), "{} on a big screen", s.label);
        }
    }

    #[test]
    fn fit_to_screen_gives_1_7_17_s_numbers() {
        // (worked out from window_parts.fit_to_screen by hand, for each kind of call it gets)
        let find = fit((900.0, 720.0), (Some(680.0), Some(420.0)), (1280.0, 672.0));
        assert_eq!(find, Fit { open: (900.0, 632.0), smallest: (Some(680.0), Some(420.0)), short: 0.0 });
        let sources = fit((760.0, 820.0), (Some(560.0), Some(700.0)), (1097.0, 569.0));
        assert_eq!(sources, Fit { open: (760.0, 529.0), smallest: (Some(560.0), Some(489.0)), short: 211.0 });
        let main = fit((1200.0, 760.0), (None, None), (1097.0, 569.0));
        assert_eq!(main, Fit { open: (1077.0, 529.0), smallest: (None, None), short: 0.0 });
        let adjust = fit((410.0, 365.0), (Some(410.0), None), (400.0, 300.0));
        assert_eq!(adjust, Fit { open: (380.0, 260.0), smallest: (Some(360.0), None), short: 0.0 });
        // (a monitor that says nothing of its room: the sizes as asked)
        let none = fit((900.0, 720.0), (Some(680.0), Some(420.0)), (0.0, 0.0));
        assert_eq!(none, Fit { open: (900.0, 720.0), smallest: (Some(680.0), Some(420.0)), short: 0.0 });
    }

    #[test]
    fn a_window_opens_centred_over_its_owner_and_inside_the_work_area() {
        let area = Rect { x: 0, y: 0, w: 1920, h: 1140 };
        let main = Rect { x: 360, y: 190, w: 1200, h: 760 };
        assert_eq!(place(main, (900, 700), area), (510, 220));
        // (an owner near an edge: moved in; a frame bigger than the area keeps its title bar in it)
        assert_eq!(place(Rect { x: 1700, y: 900, w: 400, h: 300 }, (900, 700), area), (1020, 440));
        assert_eq!(place(main, (2000, 1300), area), (0, 0));
        let second = Rect { x: 1920, y: 0, w: 2560, h: 1400 };
        assert_eq!(place(Rect { x: 1900, y: 100, w: 600, h: 400 }, (900, 700), second), (1920, 0));
    }

    #[test]
    fn titles_are_today_s_words() {
        assert_eq!(title("find", Some("target"), (0, 0)), "Find a target");
        assert_eq!(title("find", Some("measurement"), (0, 0)), "Find a measurement");
        assert_eq!(title("results", None, (324, 2)), "All 324 results of #2");
        // (1.7.17's words: EW-S01 less its "…" (plan 6.2), EW-O01, EW-H01, TR-1101, GH-H02, TR-101, EQ-ADJ-01,
        // SH-WN-01)
        let titles: Vec<String> = SPECS.iter().map(|s| title(s.label, None, (2, 1))).collect();
        assert_eq!(
            titles,
            [
                "AutoEQ Studio",
                "Find a measurement",
                "Sources: where Find looks",
                "Other measurements of this model",
                "All 2 results of #1",
                "History",
                "Image from the website",
                "Help - AutoEQ Studio",
                "Trace a graph image - AutoEQ Studio",
                "Adjust the target",
            ]
        );
        for s in &SPECS {
            assert!(!title(s.label, None, (2, 1)).contains('…'), "{}", s.label);
        }
    }

    #[test]
    fn only_the_main_window_the_tracer_and_help_have_minimize_and_maximize() {
        let with: Vec<&str> = SPECS.iter().filter(|s| s.kind.title_buttons()).map(|s| s.label).collect();
        assert_eq!(with, ["main", "help", "tracer"], "the windows that block the others and Adjust have only the ✕");
    }

    #[test]
    fn the_test_build_never_calls_tauri_s_set_focus() {
        // (tao 0.38.0's set_focus presses Alt with SendInput when Windows won't bring the window forward: window.rs,
        // force_window_active; an Alt reaching another program can open its menu bar)
        let code = [("main.rs", include_str!("main.rs")), ("win.rs", include_str!("win.rs"))];
        for (file, text) in code {
            assert!(!text.contains(".set_focus("), "{file} calls set_focus");
        }
        assert!(!include_str!("../../page/app.js").contains("setFocus("), "the page calls setFocus");
    }

    fn stack(labels: &[&str]) -> Stack {
        Stack(labels.iter().map(|l| (*l).to_owned()).collect())
    }

    #[test]
    fn only_the_top_blocking_window_takes_input() {
        let mut s = Stack::default();
        assert!(SPECS.iter().all(|w| s.takes_input(w.label)), "nothing blocks: every window takes input");
        assert_eq!(s.open("find", "main"), "main");
        assert_eq!(s.open("sources", "find"), "find");
        assert_eq!(s.labels(), ["find", "sources"]);
        let taking: Vec<&str> = SPECS.iter().map(|w| w.label).filter(|l| s.takes_input(l)).collect();
        assert_eq!(taking, ["sources"], "the tracer, Adjust the target and a Help of its own wait too");
        // (a stale request from a window that waits still goes over the top one)
        assert_eq!(s.open("history", "tracer"), "sources");
    }

    #[test]
    fn help_goes_over_the_top_blocking_window_and_stays_there_for_its_own_f1() {
        let mut s = Stack::default();
        assert_eq!(s.help(), HelpMove::Own, "from a window that blocks nothing: a window of its own");
        assert_eq!(s.labels(), [] as [&str; 0]);
        s.open("find", "main");
        assert_eq!(s.help(), HelpMove::Over("find".into()));
        assert!(s.takes_input("help") && !s.takes_input("find") && !s.takes_input("main"));
        assert_eq!(s.help(), HelpMove::Stays, "F1 in Help while it blocks keeps it so");
        assert_eq!(s.close("help"), None);
        assert_eq!(s.labels(), ["find"], "Help closed: Find takes input again");
    }

    #[test]
    fn help_follows_when_the_window_under_it_closes_by_itself() {
        // the wait gets its picture and closes, then Find closes (eq_page_files.py _wait_done)
        let mut s = stack(&["find", "wait", "help"]);
        assert_eq!(s.close("wait"), Some(HelpMove::Over("find".into())));
        assert_eq!(s.labels(), ["find", "help"]);
        assert_eq!(s.close("find"), Some(HelpMove::Own));
        assert_eq!(s.labels(), [] as [&str; 0], "Help blocks nothing: every window takes input again");
        // a window further down goes: Help stays over the same one
        let mut s = stack(&["find", "sources", "help"]);
        assert_eq!(s.close("find"), None);
        assert_eq!(s.labels(), ["sources", "help"]);
        // a window that isn't open, or with no Help over it
        assert_eq!(s.close("history"), None);
        let mut s = stack(&["find", "sources"]);
        assert_eq!(s.close("sources"), None);
        assert_eq!(s.labels(), ["find"]);
    }

    #[test]
    fn a_blocking_window_asked_for_over_help_keeps_blocking_when_the_window_under_help_goes() {
        // Help over Find; a request from Find (which waits) puts Sources over Help, owned by Help
        let mut s = stack(&["find", "help"]);
        assert_eq!(s.open("sources", "find"), "help");
        assert_eq!(s.close("find"), Some(HelpMove::Own), "nothing under Help: a window of its own");
        assert_eq!(s.labels(), ["sources"], "Sources still blocks the others, Help too");
        assert!(s.takes_input("sources") && !s.takes_input("help") && !s.takes_input("main"));
        // Help asked for again (F1 in Sources) moves over the top, never in the stack twice
        let mut s = stack(&["find", "help", "sources"]);
        assert_eq!(s.help(), HelpMove::Over("sources".into()));
        assert_eq!(s.labels(), ["find", "sources", "help"]);
        assert_eq!(s.under("sources"), Some(Some("find")), "Sources is then owned by Find, not by Help");
        assert_eq!(s.under("help"), Some(Some("sources")));
        assert_eq!(s.under("find"), Some(None), "the lowest: owned by the window it was asked from");
        assert_eq!(s.under("tracer"), None);
    }
}
