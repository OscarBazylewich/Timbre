//! What the tracer's page shows (trace_state's answer, and every step's): the session as numbers and words, so the
//! page draws and lays out and decides nothing. The picture itself comes apart (trace_picture), and the curves'
//! points only when they changed since the page's last ones (`have`).

use base::ntpath;
use eqset::py::{fmt_g, round_places};
use serde::Serialize;
use tracer::core_axes::{NO_NAME, fmt_hz};
use tracer::save::Shows;
use tracer::{Calib, Piecewise, Setting, Tracer, ValueBox};
use ts_rs::TS;

use crate::tracer_session::Inner;

/// The tracer's window as it is now.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct TraceState {
    /// Rises with each change: an answer with a smaller number than the one shown is late.
    #[ts(type = "number")]
    pub rev: u64,
    /// The picture in sight (trace_picture's argument): another number is another picture; 0: none.
    #[ts(type = "number")]
    pub picture: u64,
    /// The picture's name; "Image" for a pasted or dropped one, "No image" with none.
    pub name: String,
    pub width: usize,
    pub height: usize,
    /// "load": a picture opens; "read": the automatic read runs. The picture, the side and Guide then take no input.
    #[ts(type = "\"\" | \"load\" | \"read\"")]
    pub busy: &'static str,
    /// The axis labels are being read (Read labels is off).
    pub reading_labels: bool,
    /// The message line under the side: a step's message, a wait's words, or nothing. "\n" starts a new line.
    pub status: String,
    /// 1 Axes, 2 Trace or 3 Save: 0, 1 or 2.
    #[ts(type = "0 | 1 | 2")]
    pub tab: usize,
    #[ts(type = "\"trace\" | \"draw\" | \"erase\" | \"pan\"")]
    pub tool: &'static str,
    /// The red lines (y1 top, y2 bottom) and the blue ones (x1 left, x2 right).
    pub lines: TraceLines,
    /// Pixels to Hz and dB; null while a line's value is missing.
    pub axes: Option<TraceAxes>,
    /// The axis labels the app read (the green boxes): left, top, right, bottom in the picture's pixels.
    #[ts(type = "[number, number, number, number][]")]
    pub labels: Vec<[f64; 4]>,
    pub curves: Vec<TraceCurve>,
    /// The selected curve.
    pub cur: usize,
    /// The number of the points below; send it as `have` with the next command.
    #[ts(type = "number")]
    pub traces_rev: u64,
    /// Each curve's row at each column of the picture (null: not traced there); null when `have` is this number.
    #[ts(type = "(number | null)[][] | null")]
    pub traces: Option<Vec<Vec<f64>>>,
    pub values: TraceValues,
    pub tags: TraceTags,
    /// Revert to defaults is on: some value is the user's.
    pub revert: bool,
    /// 1 Axes' note.
    pub axis_note: String,
    /// 2 Trace's note beside Add a curve.
    pub curves_note: String,
    pub undo: bool,
    pub redo: bool,
    /// The selected curve has points: Smooth and Clear are on, and "Traced color" shows its colour.
    pub traced: bool,
    pub save: TraceSave,
    /// Where the dialog of Open image starts: your user folder.
    pub home: String,
    /// The app's log, which the page names where the Guide can't open.
    pub log: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct TraceLines {
    pub y1: TraceLine,
    pub y2: TraceLine,
    pub x1: TraceLine,
    pub x2: TraceLine,
}

/// A calibration line: its row or column in the picture's pixels, and its label ("90 dB", "Enter Hz").
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct TraceLine {
    pub at: f64,
    pub words: String,
}

/// The picture's axes: Hz by column (x, on a log scale) and dB by row (y), each straight between its anchors; and the
/// marks of the grid lines used between the main lines, at the plot's top and left edges.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct TraceAxes {
    /// [column, Hz], by column.
    #[ts(type = "[number, number][]")]
    pub x: Vec<[f64; 2]>,
    /// [row, dB], by row.
    #[ts(type = "[number, number][]")]
    pub y: Vec<[f64; 2]>,
    /// The plot's top row and left column.
    #[ts(type = "number")]
    pub top: i64,
    #[ts(type = "number")]
    pub left: i64,
    /// The inner anchors' words: as many as x and y have, less the first and the last.
    pub x_words: Vec<String>,
    pub y_words: Vec<String>,
}

/// A curve's row on 2 Trace.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct TraceCurve {
    pub name: String,
    /// "812 px", "empty".
    pub count: String,
    /// The colour it was traced in.
    #[ts(type = "[number, number, number] | null")]
    pub colour: Option<[u8; 3]>,
    pub traced: bool,
    /// The target line that the automatic read found.
    pub target: bool,
}

/// The values of the boxes, as text where the user types them.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct TraceValues {
    pub d1: String,
    pub d2: String,
    pub f1: String,
    pub f2: String,
    pub fmin: String,
    pub fmax: String,
    #[ts(type = "number")]
    pub tol: i64,
    #[ts(type = "number")]
    pub ppo: i64,
    pub dashed: bool,
    pub snap: bool,
    pub every: bool,
    pub name: String,
    /// The boxes' limits in words ("-194 to 194 dB"): of the dB boxes, the Hz boxes, and Save from … to.
    pub allowed_db: String,
    pub allowed_hz: String,
    pub allowed_save: String,
}

/// The tags "default" and "custom ↺" beside the settings the app gives a value.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct TraceTags {
    pub tol: TraceTag,
    pub ppo: TraceTag,
    pub fmin: TraceTag,
    pub fmax: TraceTag,
    pub dashed: TraceTag,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct TraceTag {
    /// The user's value: "custom ↺", clicked to set it back (trace_set's "default"); else "default".
    pub yours: bool,
    /// The tag shows (Save from's only when either end of the range is the user's: one "default" for both).
    pub shown: bool,
    pub tip: String,
}

/// 3 Save's list, buttons and notes.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct TraceSave {
    /// "The graph shows": the choices and the one chosen.
    pub choices: Vec<TraceChoice>,
    pub shows: String,
    /// "Target of the graph" shows; its targets, and the one chosen (its file; null: none).
    pub from_target: bool,
    pub targets: Vec<TraceChoice>,
    pub comp: Option<String>,
    /// The gray words in "Target of the graph" with none chosen.
    pub no_target: String,
    /// The add button's name, and the gray line that says what it does.
    pub add: String,
    pub what: String,
    pub note: String,
    /// "Add the target line as target" shows; the name it suggests.
    pub target_line: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct TraceChoice {
    pub key: String,
    pub words: String,
}

/// A row to 1/100 px: the picture is drawn to a screen, and the answer stays small.
fn cents(y: f64) -> f64 {
    (y * 100.0).round() / 100.0
}

fn line(at: f64, value: &str, unit: &str) -> TraceLine {
    let v = base::words::strip(value);
    TraceLine { at, words: if v.is_empty() { format!("Enter {unit}") } else { format!("{v} {unit}") } }
}

fn anchors(p: &Piecewise) -> Vec<[f64; 2]> {
    p.anchors.iter().map(|a| [a.p, a.v]).collect()
}

fn inner_words(p: &Piecewise, f: impl Fn(f64) -> String) -> Vec<String> {
    let n = p.anchors.len();
    p.anchors.iter().take(n.saturating_sub(1)).skip(1).map(|a| f(a.v)).collect()
}

fn axes(t: &Tracer, k: &Calib) -> Option<TraceAxes> {
    let frame = t.frame?;
    Some(TraceAxes {
        x: anchors(&k.fx),
        y: anchors(&k.dy),
        top: frame.y0,
        left: frame.x0,
        x_words: inner_words(&k.fx, |v| fmt_hz(v).replace(" Hz", "").replace(" kHz", "k")),
        y_words: inner_words(&k.dy, |v| fmt_g(round_places(v, 2))),
    })
}

fn tag(t: &Tracer, k: Setting, shown: bool) -> TraceTag {
    let yours = t.is_your_value(k);
    let tip = match (yours, t.ta.notes.of(k)) {
        (true, _) => "Click to revert to default",
        (false, Some(why)) => why,
        (false, None) => "Edit to make it custom",
    };
    TraceTag { yours, shown, tip: tip.to_owned() }
}

impl Inner {
    /// The window's state for a page that has the curves' points numbered `have`.
    pub fn state(&mut self, have: Option<u64>) -> TraceState {
        let note = self.save_note();
        let t = &self.t;
        let has = t.has_image();
        let (v, shows) = (&t.v, self.shows);
        let range = t.is_your_value(Setting::Fmin) || t.is_your_value(Setting::Fmax);
        TraceState {
            rev: self.rev,
            picture: self.picture,
            name: match (has, t.src_name.as_str()) {
                (false, _) => "No image".to_owned(),
                (true, NO_NAME) => "Image".to_owned(),
                (true, name) => name.to_owned(),
            },
            width: t.width,
            height: t.height,
            busy: match (self.loading, self.reading_graph) {
                (true, _) => "load",
                (_, true) => "read",
                _ => "",
            },
            reading_labels: self.reading_labels,
            status: self.status.clone(),
            tab: self.tab,
            tool: self.tool.key(),
            lines: TraceLines {
                y1: line(t.cal.y1, &v.d1, "dB"),
                y2: line(t.cal.y2, &v.d2, "dB"),
                x1: line(t.cal.x1, &v.f1, "Hz"),
                x2: line(t.cal.x2, &v.f2, "Hz"),
            },
            axes: t.calib().filter(|_| has).and_then(|k| axes(t, &k)),
            labels: t.label_words.iter().map(|w| [w.x0, w.y0, w.x1, w.y1]).collect(),
            curves: t
                .curves
                .iter()
                .map(|c| TraceCurve {
                    name: c.label.clone(),
                    count: c.count_words(),
                    colour: c.colour,
                    traced: c.has_data(),
                    target: c.target,
                })
                .collect(),
            cur: t.cur,
            traces_rev: self.traces,
            // (a row that isn't a number is written as null)
            traces: (have != Some(self.traces))
                .then(|| t.curves.iter().map(|c| c.ys.iter().map(|&y| cents(y)).collect()).collect()),
            values: TraceValues {
                d1: v.d1.clone(),
                d2: v.d2.clone(),
                f1: v.f1.clone(),
                f2: v.f2.clone(),
                fmin: v.fmin.clone(),
                fmax: v.fmax.clone(),
                tol: v.tol,
                ppo: v.ppo,
                dashed: v.dashed,
                snap: v.snap,
                every: v.every,
                name: v.name.clone(),
                allowed_db: ValueBox::D1.allowed(),
                allowed_hz: ValueBox::F1.allowed(),
                allowed_save: ValueBox::Fmin.allowed(),
            },
            tags: TraceTags {
                tol: tag(t, Setting::Tol, true),
                ppo: tag(t, Setting::Ppo, true),
                fmin: tag(t, Setting::Fmin, range),
                fmax: tag(t, Setting::Fmax, true),
                dashed: tag(t, Setting::Dashed, true),
            },
            revert: !t.ta.manual.is_empty(),
            axis_note: if has { t.axis_note.clone() } else { String::new() },
            curves_note: t.curves_note().to_owned(),
            undo: !t.undo_stack.is_empty(),
            redo: !t.redo_stack.is_empty(),
            traced: t.curves.get(t.cur).is_some_and(|c| c.has_data()),
            home: self.home.clone(),
            log: self.log.clone(),
            save: TraceSave {
                choices: Shows::ALL
                    .iter()
                    .map(|s| TraceChoice { key: s.key().to_owned(), words: s.words().to_owned() })
                    .collect(),
                shows: shows.key().to_owned(),
                from_target: shows.from_target(),
                targets: self
                    .targets
                    .iter()
                    .map(|n| TraceChoice { key: n.clone(), words: ntpath::splitext(n).0.to_owned() })
                    .collect(),
                comp: self.comp.clone(),
                no_target: if self.targets.is_empty() { "No targets available" } else { "Select target…" }.to_owned(),
                add: shows.add_words().to_owned(),
                what: t.what_words(shows, self.comp.is_some(), !self.targets.is_empty()),
                note,
                target_line: t.has_target_line_to_add().then(|| t.target_line_name()),
            },
        }
    }
}
