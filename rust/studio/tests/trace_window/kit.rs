//! The tracer of a test's own studio with stand-ins for its slow steps: a gate holds a load or a read until the test
//! opens it (no fixed waits), and the automatic read answers a recorded read (the tracer's own fixture, read
//! once with its true words) as OK, not OK or with a fault, so these tests are about the window's logic. `Real` reads
//! a fixture's picture for real.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::Duration;

use base::pyjson::{Dict, Value};
use base::text_reader::{ReadError, TextReader, Word};
use serde_json::{Value as J, json};
use studio::contract::CmdError;
use studio::tracer_session::{SAMPLE, Session, Steps};
use tracer::auto::read::{AutoRead, auto_read};
use tracer::auto::{Rules, Strip, StripWord, Strips, Want};
use tracer::picture::{self, MAX_PIXELS};
use tracer::{Rgb, Tracer};

use crate::common;

pub const LIMIT: Duration = Duration::from_secs(60);
pub const NAME: &str = "Truthear Gate (Hangout 5128)";
pub const SITE: &str = "Hangout.Audio IEMs (Crinacle, 5128)";
pub const LINK: &str = "https://graph.hangout.audio/iem/5128/?share=Gate";
pub const READING: &str = "Analyzing graph…";
/// The add's and Save .txt…'s words with a difference from a target and no target chosen, or none in the app.
pub const SELECT: &str = "Choose a target under “Target of the graph” to add it to the curve";
pub const NO_TARGETS: &str = "No targets available. Add one on Make an EQ via Find… or Add… next to Target.";
pub const TARGET: &str = testkit::SAMPLE_TARGET;

/// Threads that come here wait while it is closed.
#[derive(Default)]
pub struct Gate {
    state: Mutex<(bool, usize)>,
    moved: Condvar,
}

impl Gate {
    pub fn close(&self) {
        self.state.lock().unwrap().0 = true;
    }

    pub fn open(&self) {
        self.state.lock().unwrap().0 = false;
        self.moved.notify_all();
    }

    /// Until `n` threads wait here.
    pub fn arrived(&self, n: usize) {
        let s = self.state.lock().unwrap();
        let (_s, late) = self.moved.wait_timeout_while(s, LIMIT, |s| s.1 < n).unwrap();
        assert!(!late.timed_out(), "no step came to the gate");
    }

    /// Until no thread waits here.
    pub fn gone(&self) {
        let s = self.state.lock().unwrap();
        let (_s, late) = self.moved.wait_timeout_while(s, LIMIT, |s| s.1 > 0).unwrap();
        assert!(!late.timed_out(), "a step stays at the gate");
    }

    fn pass(&self) {
        let mut s = self.state.lock().unwrap();
        s.1 += 1;
        self.moved.notify_all();
        s = self.moved.wait_while(s, |s| s.0).unwrap();
        s.1 -= 1;
        self.moved.notify_all();
    }
}

/// What the stand-in for the automatic read answers.
#[derive(Clone, Debug)]
pub enum Reads {
    /// All checks OK: the measurement curve, and the target line with `target`.
    Good { target: bool },
    /// The target line alone, OK.
    TargetOnly,
    /// Two target lines and no measurement curve: not OK.
    TwoTargets,
    /// This check not OK, with this reason.
    Poor(&'static str, &'static str),
    /// The code's own fault.
    Fault(&'static str),
    /// The real read of the recorded picture whose true words these are.
    Real(Vec<Word>),
}

pub struct Call {
    pub size: (usize, usize),
    pub jpeg: bool,
    pub name: String,
}

pub struct Stand {
    /// A picture's bytes to pixels, a load's axes, the automatic read, the label read.
    pub opens: Gate,
    pub loads: Gate,
    pub reads: Gate,
    pub labels: Gate,
    pub answers: Mutex<Reads>,
    pub calls: Mutex<Vec<Call>>,
    /// The read's curves have no points.
    pub no_curve: AtomicBool,
    /// The step ("open", "load", "labels") that stops with these words.
    pub fault: Mutex<Option<(&'static str, &'static str)>>,
    /// Each step's thread.
    pub threads: Mutex<Vec<(&'static str, String)>>,
}

impl Stand {
    fn new() -> Stand {
        Stand {
            opens: Gate::default(),
            loads: Gate::default(),
            reads: Gate::default(),
            labels: Gate::default(),
            answers: Mutex::new(Reads::Good { target: false }),
            calls: Mutex::default(),
            no_curve: AtomicBool::new(false),
            fault: Mutex::default(),
            threads: Mutex::default(),
        }
    }

    fn step(&self, what: &'static str) {
        let name = std::thread::current().name().unwrap_or_default().to_owned();
        self.threads.lock().unwrap().push((what, name));
        let fault = *self.fault.lock().unwrap();
        if let Some((_, words)) = fault.filter(|f| f.0 == what) {
            panic!("{words}");
        }
    }

    pub fn thread_of(&self, what: &str) -> Vec<String> {
        self.threads.lock().unwrap().iter().filter(|t| t.0 == what).map(|t| t.1.clone()).collect()
    }
}

/// No text reader on this PC: the user types the values.
struct NoReader(Arc<Stand>);

impl TextReader for NoReader {
    fn words(&self, _rgb: &[u8], _w: u32, _h: u32) -> Result<Vec<Word>, ReadError> {
        self.0.step("labels");
        self.0.labels.pass();
        Err(ReadError::Unavailable("a stand-in".to_owned()))
    }
}

/// The true words of a picture, for each copy asked for (helpers.website_graph.truth_reader).
struct Truth(Vec<Word>);

impl Strips for Truth {
    fn read(&self, _rgb: &Rgb, s: Strip) -> Result<Vec<StripWord>, ReadError> {
        let inside = |w: &&Word| {
            let (x, y) = ((w.x0 + w.x1) / 2.0, (w.y0 + w.y1) / 2.0);
            s.x0 <= x && x <= s.x1 && s.y0 <= y && y <= s.y1
        };
        Ok((0..s.copies.max(1))
            .flat_map(|copy| self.0.iter().filter(inside).map(move |w| StripWord { word: w.clone(), copy }))
            .collect())
    }
}

fn recorded() -> PathBuf {
    testkit::project().join("rust").join("tracer").join("tests").join("fixtures")
}

fn list(v: &'static Value, k: &str) -> &'static Vec<Value> {
    match v.get(k) {
        Some(Value::List(l)) => l,
        _ => panic!("read.json has no {k}"),
    }
}

fn text(v: &'static Value, k: &str) -> &'static str {
    v.get(k).and_then(Value::as_str).unwrap_or_default()
}

fn case(name: &str) -> &'static Value {
    let all = testkit::fixture(&recorded().join("read").join("read.json"));
    list(all, "cases").iter().find(|c| text(c, "name") == name).unwrap_or_else(|| panic!("no {name}"))
}

/// The true curve of `graph` as (Hz, dB): "avg", the measurement, or "tgt", the target line.
pub fn truth(which: &str) -> Vec<(f64, f64)> {
    let t = case("target-solid-1000").get("truth").unwrap();
    let n0 = t.get("n0").and_then(Value::as_f64).unwrap();
    let value = |(i, v): (usize, &str)| (1000.0 * 2f64.powf((n0 + i as f64) / 48.0), v.parse().unwrap());
    text(t, which).split(',').enumerate().map(value).collect()
}

/// The mean and the largest difference in dB of a file's rows from a true curve, from 30 Hz to 15 kHz.
pub fn error(rows: &[(f64, f64)], truth: &[(f64, f64)]) -> (f64, f64) {
    let near = |hz: f64| {
        let i = truth.partition_point(|t| t.0 < hz).clamp(1, truth.len() - 1);
        let (a, b) = (truth[i - 1], truth[i]);
        a.1 + (b.1 - a.1) * (hz / a.0).ln() / (b.0 / a.0).ln()
    };
    let d: Vec<f64> =
        rows.iter().filter(|r| (30.0..=15_000.0).contains(&r.0)).map(|r| (r.1 - near(r.0)).abs()).collect();
    (d.iter().sum::<f64>() / d.len().max(1) as f64, d.iter().copied().fold(0.0, f64::max))
}

/// A recorded look-alike of a website's graph (the tracer's read.json): its picture's bytes and its true words.
pub fn look_alike(name: &str) -> (Vec<u8>, Vec<Word>) {
    let case = case(name);
    let number = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64).unwrap();
    let words = list(case, "words")
        .iter()
        .map(|w| Word {
            text: w.get("text").and_then(Value::as_str).unwrap().to_owned(),
            x0: number(w, "x0"),
            y0: number(w, "y0"),
            x1: number(w, "x1"),
            y1: number(w, "y1"),
        })
        .collect();
    (std::fs::read(recorded().join(text(case, "dir")).join(text(case, "file"))).unwrap(), words)
}

pub fn pixels(bytes: &[u8]) -> Rgb {
    picture::read(bytes, MAX_PIXELS).unwrap().rgb
}

/// The recorded website graph: its bytes, and its real read with its true words (once per test binary).
pub fn graph() -> &'static (Vec<u8>, AutoRead) {
    static READ: OnceLock<(Vec<u8>, AutoRead)> = OnceLock::new();
    READ.get_or_init(|| {
        let (bytes, words) = look_alike("target-solid-1000");
        let r = real(&pixels(&bytes), false, "Truthear Gate", Want::of_kind(None), words);
        assert!(r.ok && r.target.is_some() && r.curve.is_some(), "{:?}", r.checks);
        (bytes, r)
    })
}

fn real(rgb: &Rgb, jpeg: bool, name: &str, want: Want, words: Vec<Word>) -> AutoRead {
    auto_read(rgb, Some(&Truth(words)), jpeg, name, want, &Rules::default(), None)
}

fn stand_in(reads: Reads, rgb: &Rgb, jpeg: bool, name: &str, want: Want) -> AutoRead {
    let mut r = match reads {
        Reads::Real(words) => return real(rgb, jpeg, name, want, words),
        Reads::Fault(words) => panic!("{words}"),
        _ => graph().1.clone(),
    };
    let (curve, target) = (r.curve.unwrap(), r.target.unwrap());
    (r.tracer.src_name, r.tracer.v.name) = (name.to_owned(), name.to_owned());
    let keep = |r: &mut AutoRead, i: usize| {
        r.tracer.curves = vec![r.tracer.curves[i].clone()];
        r.tracer.cur = 0;
    };
    match reads {
        Reads::Good { target: true } => {}
        Reads::TargetOnly | Reads::TwoTargets => {
            keep(&mut r, target);
            (r.curve, r.target, r.target_only) = (Some(0), None, true);
        }
        _ => {
            keep(&mut r, curve);
            (r.curve, r.target) = (Some(0), None);
        }
    }
    let poor = match reads {
        Reads::Poor(check, why) => Some((check, why)),
        Reads::TwoTargets => Some(("trace_single", tracer::auto::target::MORE_TARGETS)),
        _ => None,
    };
    if let Some((check, why)) = poor {
        r.ok = false;
        r.checks.retain(|c| c.name == "axes_plot" && c.name != check);
        r.checks.push(tracer::auto::labels::Check { name: check, ok: false, reason: why.to_owned() });
    }
    r
}

/// A test's tracer.
pub struct Kit {
    pub t: common::Test,
    pub stand: Arc<Stand>,
    pub s: Arc<Session>,
}

pub fn kit(name: &str) -> Kit {
    let t = common::studio(name);
    let stand = Arc::new(Stand::new());
    let app = Steps::app(Arc::new(NoReader(stand.clone())), None);
    let (a, b, c) = (stand.clone(), stand.clone(), stand.clone());
    let steps = Steps {
        open: Box::new(move |bytes| {
            a.opens.pass();
            a.step("open");
            (app.open)(bytes)
        }),
        load: Box::new(move |base: &Tracer, rgb, name, jpeg| {
            b.loads.pass();
            b.step("load");
            (app.load)(base, rgb, name, jpeg)
        }),
        read: Box::new(move |rgb, jpeg, name, want| {
            let answers = c.answers.lock().unwrap().clone();
            let call = Call { size: (rgb.width, rgb.height), jpeg, name: name.to_owned() };
            c.calls.lock().unwrap().push(call);
            c.reads.pass();
            c.step("read");
            let mut r = stand_in(answers, rgb, jpeg, name, want);
            if c.no_curve.load(Ordering::Relaxed) {
                r.tracer.curves.iter_mut().for_each(|c| c.ys.fill(f64::NAN));
            }
            r
        }),
        reader: app.reader,
    };
    let s = Arc::new(Session::new(steps, t.studio.places.log.clone(), "C:\\Users\\you".to_owned()));
    t.studio.put(s.clone());
    Kit { t, stand, s }
}

/// A website's entry as Find… asks for its picture.
pub fn entry() -> Dict {
    let parts = [
        ("name", "Truthear Gate"),
        ("tag", "Hangout 5128"),
        ("site", SITE),
        ("site_url", "https://graph.hangout.audio/iem/5128/"),
        ("link", LINK),
        ("kind", "measurement"),
    ];
    parts.into_iter().map(|(k, v)| (k.to_owned(), Value::from(v.to_owned()))).collect()
}

pub fn with(mut e: Dict, key: &str, value: &str) -> Dict {
    e.insert(key.to_owned(), Value::from(value.to_owned()));
    e
}

/// A picture as a BMP file (what the clipboard gives, and a lossless file).
pub fn bmp(rgb: &Rgb) -> Vec<u8> {
    let (w, h) = (rgb.width, rgb.height);
    let row = (w * 3).div_ceil(4) * 4;
    let mut out = Vec::with_capacity(54 + row * h);
    out.extend_from_slice(b"BM");
    for n in [54 + row * h, 0, 54, 40, w, h] {
        out.extend_from_slice(&(n as u32).to_le_bytes());
    }
    out.extend_from_slice(&[1, 0, 24, 0]);
    out.resize(54, 0);
    for y in (0..h).rev() {
        let from = out.len();
        for p in rgb.data[y * w * 3..(y + 1) * w * 3].as_chunks::<3>().0 {
            out.extend_from_slice(&[p[2], p[1], p[0]]);
        }
        out.resize(from + row, 0);
    }
    out
}

/// The picture's top left part, or it on a white one that is larger.
pub fn sized(rgb: &Rgb, w: usize, h: usize) -> Rgb {
    let mut data = vec![255; w * h * 3];
    for y in 0..h.min(rgb.height) {
        let n = w.min(rgb.width) * 3;
        data[y * w * 3..][..n].copy_from_slice(&rgb.data[y * rgb.width * 3..][..n]);
    }
    Rgb::new(w, h, data)
}

/// The sample graph's pixels.
pub fn sample() -> &'static Rgb {
    static READ: OnceLock<Rgb> = OnceLock::new();
    READ.get_or_init(|| pixels(SAMPLE))
}

/// The sample graph on a white picture of this height (past 833 rows it has over a million pixels, so it loads on a
/// thread).
pub fn large(h: usize) -> Rgb {
    sized(sample(), 1200, h)
}

impl Kit {
    /// A command as the page calls it.
    pub fn ask(&self, command: &str, args: J) -> Result<J, CmdError> {
        studio::tracer::call(&self.t.studio, command, args)
    }

    pub fn go(&self, command: &str, args: J) -> J {
        self.ask(command, args).unwrap_or_else(|e| panic!("{command}: {e:?}"))
    }

    pub fn set(&self, what: &str, value: J) -> J {
        self.go("trace_set", json!({ "what": what, "value": value }))
    }

    pub fn state(&self) -> J {
        self.go("trace_state", json!({}))["state"].take()
    }

    pub fn settle(&self) -> J {
        assert!(self.s.settled(LIMIT), "the tracer still loads or reads");
        self.state()
    }

    /// The page of the window that opens asks for the state, then for the picture.
    pub fn open_window(&self) -> J {
        let state = self.go("trace_state", json!({ "opened": true }))["state"].take();
        self.go("trace_picture", json!({ "picture": state["picture"] }));
        state
    }

    /// The window closes, as the app tells it.
    pub fn close_window(&self) {
        studio::tracer::window_closed(&self.t.studio);
    }

    /// A picture file of the test's.
    pub fn file(&self, name: &str, bytes: &[u8]) -> String {
        let path = self.t.folder.join(name);
        base::files::write_atomic(&path, bytes).unwrap();
        path.to_string_lossy().into_owned()
    }

    /// Open image… with this picture.
    pub fn open(&self, name: &str, rgb: &Rgb) -> J {
        let path = self.file(name, &bmp(rgb));
        self.go("trace_load", json!({ "from": "file", "path": path }))
    }

    /// A picture on the clipboard, then Ctrl+V in the tracer.
    pub fn paste(&self, rgb: &Rgb) -> J {
        self.t.clipboard.copy_picture(winsys::clipboard::Data::Bmp(bmp(rgb)), 0);
        self.go("trace_load", json!({ "from": "clipboard" }))
    }

    /// The sample graph opened by the user, its 4 axis values typed.
    pub fn sample(&self) {
        self.open("Sample IEM.bmp", sample());
        self.settle();
        for (k, v) in [("d1", "90"), ("d2", "40"), ("f1", "20"), ("f2", "20000")] {
            self.set(k, json!(v));
        }
    }

    pub fn answers(&self, reads: Reads) {
        *self.stand.answers.lock().unwrap() = reads;
    }

    /// A website's graph for this entry, loaded; its read runs.
    pub fn website(&self, e: Dict) {
        self.s.load_website(pixels(&graph().0), false, e);
    }

    /// The same, its read ended with this answer.
    pub fn traced(&self, reads: Reads) -> J {
        self.answers(reads);
        self.website(entry());
        self.settle()
    }

    /// Remove image, and Yes.
    pub fn remove(&self) -> J {
        self.go("trace_remove_image", json!({ "yes": true }))["state"].take()
    }

    /// The next reads' curves have no points (or have them again).
    pub fn no_curve(&self, on: bool) {
        self.stand.no_curve.store(on, Ordering::Relaxed);
    }

    pub fn folder(&self, name: &str) -> PathBuf {
        let folder = self.t.folder.join(name);
        base::files::make_folder(&folder).unwrap();
        folder
    }

    /// The tracer's outputs' folder in the studio (Measurements or Targets), as text by name.
    pub fn text(&self, folder: &str, name: &str) -> String {
        base::files::read(&self.t.folder.join(folder).join(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
    }
}

/// How many curves of a state have points.
pub fn traced_curves(state: &J) -> usize {
    state["curves"].as_array().unwrap().iter().filter(|c| c["traced"] == true).count()
}

/// The (Hz, dB) rows of a curve file.
pub fn rows(text: &str) -> Vec<(f64, f64)> {
    text.lines()
        .filter_map(|l| {
            let mut p = l.split_whitespace();
            Some((p.next()?.parse().ok()?, p.next()?.parse().ok()?))
        })
        .collect()
}
