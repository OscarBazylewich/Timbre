//! Spike S9's checks: the numbers drawn here against 1.7.17's own (tests\fixtures\qt-digits.json, recorded by
//! measure.py from python-final's trace_digits.number with Qt's offscreen platform), and DECISION.md's rules. A check
//! that keeps a Python check's name has it character for character (tests\tracer\test_trace_real_page.py).

use s9_digits::{Digits, Drawer, FONTS, Look, Pen};
use serde_json::Value;
use std::fmt::Debug;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The plain-words checks: each prints "ok name" or "FAIL name (detail)"; the test fails at its end, listing every
/// failed name.
struct Checks(Vec<String>);

impl Checks {
    fn check(&mut self, name: &str, ok: bool, detail: impl Debug) {
        if ok {
            println!("ok   {name}");
        } else {
            println!("FAIL {name}  ({detail:?})");
            self.0.push(name.to_owned());
        }
    }
}

impl Drop for Checks {
    fn drop(&mut self) {
        if !self.0.is_empty() && !std::thread::panicking() {
            panic!("{} check(s) failed: {:?}", self.0.len(), self.0);
        }
    }
}

/// Windows' font folder: %WINDIR%\Fonts (as src\main.rs finds it; in the app base's places or winsys give it).
fn windows_fonts() -> PathBuf {
    let windir = std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into());
    Path::new(&windir).join("Fonts")
}

fn drawer() -> &'static Drawer {
    static DRAWER: OnceLock<Drawer> = OnceLock::new();
    DRAWER.get_or_init(|| Drawer::from_folder(&windows_fonts()).expect("Windows' fonts"))
}

/// 1.7.17's numbers: (text, font, px, Qt's array).
fn qt() -> &'static Vec<(String, String, u32, Digits)> {
    static QT: OnceLock<Vec<(String, String, u32, Digits)>> = OnceLock::new();
    QT.get_or_init(|| {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join("qt-digits.json");
        let json: Value = serde_json::from_str(&std::fs::read_to_string(path).expect("the fixture")).expect("JSON");
        let field = |n: &Value, k: &str| n[k].as_u64().expect(k) as usize;
        let hex = |s: &str| -> Vec<u8> {
            (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex")).collect()
        };
        json["numbers"]
            .as_array()
            .expect("numbers")
            .iter()
            .map(|n| {
                let d = Digits {
                    height: field(n, "height"),
                    width: field(n, "width"),
                    ink: hex(n["ink"].as_str().expect("ink")),
                };
                assert_eq!(d.ink.len(), d.height * d.width);
                let text = n["text"].as_str().expect("text").to_owned();
                (text, n["font"].as_str().expect("font").to_owned(), field(n, "px") as u32, d)
            })
            .collect()
    })
}

/// measure.py's likeness: the largest correlation of the two arrays with the second moved up to 2 px each way.
fn likeness(a: &Digits, b: &Digits) -> f64 {
    let (h, w) = (a.height.max(b.height) + 4, a.width.max(b.width) + 4);
    let place = |d: &Digits, dy: usize, dx: usize| {
        let mut out = vec![0.0f64; h * w];
        for y in 0..d.height {
            for x in 0..d.width {
                out[(y + dy) * w + x + dx] = d.ink[y * d.width + x] as f64 / 255.0;
            }
        }
        out
    };
    let pa = place(a, 2, 2);
    let mut best = -1.0f64;
    for dy in 0..5 {
        for dx in 0..5 {
            let pb = place(b, dy, dx);
            let n = (h * w) as f64;
            let (ma, mb) = (pa.iter().sum::<f64>() / n, pb.iter().sum::<f64>() / n);
            let (mut sab, mut saa, mut sbb) = (0.0, 0.0, 0.0);
            for (x, y) in pa.iter().zip(&pb) {
                sab += (x - ma) * (y - mb);
                saa += (x - ma) * (x - ma);
                sbb += (y - mb) * (y - mb);
            }
            best = best.max(sab / (saa * sbb).sqrt());
        }
    }
    best
}

fn value(d: &Digits, y: usize, x: usize) -> f32 {
    d.ink[y * d.width + x] as f32 / 255.0
}

#[test]
fn drawn_like_qt() {
    let mut c = Checks(Vec::new());
    let d = drawer();
    c.check("the four fonts are read from Windows' font folder", d.names() == FONTS.map(|f| f.0), d.names());

    // (test_trace_real_page.py's check on trace_digits.number("85", "Arial", 30) and ("105", "Arial", 30))
    let (a, b) =
        (d.number("85", "Arial", 30, Look::CHOSEN).unwrap(), d.number("105", "Arial", 30, Look::CHOSEN).unwrap());
    let max = a.ink.iter().copied().max().unwrap_or(0) as f32 / 255.0;
    let first_col = (0..a.height).map(|y| value(&a, y, 0)).fold(0.0, f32::max);
    let first_row = (0..a.width).map(|x| value(&a, 0, x)).fold(0.0, f32::max);
    c.check(
        "a drawn number is cut to its ink, and three digits are wider than two",
        a.width < b.width && max > 0.8 && first_col > 0.2 && first_row > 0.2,
        ((a.height, a.width), (b.height, b.width)),
    );

    // (drawn_labels takes its sizes from the plot's width: 15 to 54 px for every width up to 4,227 px, worked out
    // with its formula; a wider plot asks for larger ones)
    let mut uncut = Vec::new();
    for v in (-40..=140).step_by(5) {
        for (font, _) in FONTS {
            for px in 15..=54 {
                let cut = d.number(&v.to_string(), font, px, Look::CHOSEN).is_some_and(|n| {
                    let dark = |y: usize, x: usize| n.ink[y * n.width + x] > 51;
                    (0..n.width).any(|x| dark(0, x) && (0..n.width).any(|x2| dark(n.height - 1, x2)))
                        && (0..n.height).any(|y| dark(y, 0) && (0..n.height).any(|y2| dark(y2, n.width - 1)))
                });
                if !cut {
                    uncut.push((v, font, px));
                }
            }
        }
    }
    c.check(
        "every number drawn_labels asks for on a graph up to about 4,200 px wide is drawn in each font, cut to its ink",
        uncut.is_empty(),
        &uncut,
    );

    // (measured on all 5,920 numbers of 15 to 54 px, DECISION.md: likeness 0.959 on average, 0.73 at the least)
    let mut low = Vec::new();
    let mut sum = 0.0;
    let mut off = Vec::new();
    for (text, font, px, q) in qt() {
        let r = d.number(text, font, *px, Look::CHOSEN).unwrap();
        let l = likeness(q, &r);
        sum += l;
        if l < 0.73 {
            low.push((text, font, px, l));
        }
        let (dh, dw) = (r.height as i64 - q.height as i64, r.width as i64 - q.width as i64);
        if !(-1..=2).contains(&dh) || !(-2..=1).contains(&dw) {
            off.push((text, font, px, dh, dw));
        }
    }
    let mean = sum / qt().len() as f64;
    c.check("each recorded number of 1.7.17 is like fontdue's (likeness 0.73 or more)", low.is_empty(), &low);
    c.check("1.7.17's recorded numbers and fontdue's: likeness 0.95 or more on average", mean >= 0.95, mean);
    c.check(
        "fontdue's numbers are 1 row lower to 2 rows higher and 2 columns narrower to 1 wider",
        off.is_empty(),
        &off,
    );

    let looks = [
        ("nearest", Look { pen: Pen::Nearest, kerning: false, gamma: 1.0 }),
        ("exact", Look { pen: Pen::Exact, kerning: false, gamma: 1.0 }),
        ("whole", Look { pen: Pen::Whole, kerning: false, gamma: 1.0 }),
        ("nearest, kerned", Look { pen: Pen::Nearest, kerning: true, gamma: 1.0 }),
        ("exact, kerned", Look { pen: Pen::Exact, kerning: true, gamma: 1.0 }),
        ("darker edges", Look { gamma: 1.4, ..Look::CHOSEN }),
        ("lighter edges", Look { gamma: 0.7, ..Look::CHOSEN }),
    ];
    let mean_of = |look: Look| {
        qt().iter().map(|(t, f, px, q)| likeness(q, &d.number(t, f, *px, look).unwrap())).sum::<f64>()
            / qt().len() as f64
    };
    let better: Vec<_> = looks.iter().map(|(n, l)| (n, mean_of(*l))).filter(|(_, m)| *m >= mean).collect();
    c.check(
        "the chosen look (whole-pixel advances, kerned) is the most like Qt's of the looks tried",
        better.is_empty(),
        better,
    );

    let kerned = |look: Look| {
        qt().iter()
            .filter(|(t, f, _, _)| t == "110" && f == "Arial")
            .map(|(t, f, px, q)| d.number(t, f, *px, look).unwrap().width as i64 - q.width as i64)
            .collect::<Vec<_>>()
    };
    // (Arial's pair "11" is 152 of 2,048 units closer: 1.3 px at 18 px)
    let (with, without) = (kerned(Look::CHOSEN), kerned(Look { kerning: false, ..Look::CHOSEN }));
    c.check(
        "Arial's \"11\" is kerned as Qt kerns it (fontdue reads the kern table)",
        with.len() == 3 && with.iter().all(|w| *w == 0) && without.iter().all(|w| *w >= 1),
        (with, without),
    );
}

#[test]
fn nothing_drawn() {
    let mut c = Checks(Vec::new());
    let d = drawer();
    c.check(
        "an unknown font, size 0, an empty text or a character the font lacks: nothing drawn",
        d.number("85", "Consolas", 20, Look::CHOSEN).is_none()
            && d.number("85", "Arial", 0, Look::CHOSEN).is_none()
            && d.number("", "Arial", 20, Look::CHOSEN).is_none()
            && d.number("8\u{4e00}", "Arial", 20, Look::CHOSEN).is_none(),
        "",
    );
    let none = Drawer::from_folder(&std::env::temp_dir().join("s9-digits, a folder that does not exist"));
    c.check(
        "a folder without the fonts: an error that names each one",
        none.as_ref().err().is_some_and(|e| FONTS.iter().all(|(name, file)| e.contains(&format!("{name} ({file}")))),
        none.err(),
    );
}

// (the rules crate's own scans, which rust\rules\tests\workspace.rs runs over every crate's src)
#[allow(dead_code)]
#[path = "../../../rust/rules/tests/scan/mod.rs"]
mod scan;

#[test]
fn ready_to_move() {
    let mut c = Checks(Vec::new());
    let lib = scan::read(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("lib.rs"));
    let found = [scan::folder_variables(&lib), scan::known_folders_and_apo_key(&lib)].concat();
    c.check(
        "what moves into rust\\tracer (src\\lib.rs) reads no folder variable and asks Windows for no known folder: it \
         is given the fonts folder (the rules crate's folder_variables_read_only_by_places and \
         known_folders_and_apo_s_key_only_in_winsys)",
        lib.contains("pub fn from_folder")
            && !scan::folder_variables("std::env::var_os(\"WINDIR\")").is_empty()
            && found.is_empty(),
        &found,
    );
}
