//! Trace a graph image (plan 2.8's trace_*): the page's commands over the tracer's one session (tracer_session.rs).
//! Every step answers the window's whole state (tracer_state.rs) with what the step says: message boxes titled
//! "Trace", a bubble at the button clicked, a question.
//!
//! The slow reads run on the session's own threads: a command that starts one answers at once, and the page then asks
//! `trace_state` with `wait` (it answers at the next change) until nothing runs.
//!
//! A command's arguments are read as Make an EQ's are (eq.rs): a value of the wrong kind counts as missing.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use base::files::{self, TextOptions};
use base::ntpath;
use base::pyjson::Value;
use base::words::{Call, os_words};
use eqset::py;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use store::Kind;
use tracer::save::{
    Compensation, Output, Shows, added_words, cant_save_words, gaps_text, replace_question, saved_words,
};
use tracer::{Arrow, CalLine, Setting, ValueBox};
use ts_rs::TS;

use crate::contract::{CmdError, Command, Event};
use crate::eq::{PreviewAnswer, SourceArgs, Studio, WithSettings, args, fault_words};
use crate::files::AddArgs;
use crate::tracer_session::{Entry, Inner, Session, Tool, Written};
use crate::tracer_state::TraceState;

/// How long trace_state's `wait` holds the page's question before it answers all the same (a page that closed
/// meanwhile leaves its thread no longer than this).
pub const WAIT: Duration = Duration::from_secs(20);
/// The points a drawn piece can bring at once (a move of the pointer brings a few).
const MOST_POINTS: usize = 10_000;

// ---------------------------------------------------------------- the arguments

/// Of every command: the number of the curves' points the page has (their `traces_rev`), so they aren't sent again.
type Have = Option<Value>;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct TraceLoadArgs {
    /// "file": Open image; "drop": a file dropped on the tracer; "clipboard": Ctrl+V in the tracer (picture data
    /// only); "files": Ctrl+V on Make an EQ, which also takes a copied picture file.
    #[serde(default)]
    #[ts(type = "\"file\" | \"drop\" | \"clipboard\" | \"files\"")]
    pub from: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub path: Option<Value>,
    /// Asked for on Make an EQ's page: the tracer's window says what there is to say (but the question, `ask`).
    #[serde(default)]
    #[ts(optional, type = "boolean")]
    pub away: Option<Value>,
    /// Yes to the question about the traced curves that the picture replaces.
    #[serde(default)]
    #[ts(optional, type = "boolean")]
    pub yes: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub have: Have,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct TracePictureArgs {
    /// The state's `picture`.
    #[serde(default)]
    #[ts(type = "number")]
    pub picture: Option<Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct TraceStateArgs {
    /// The page of the tracer's window has just opened.
    #[serde(default)]
    #[ts(optional, type = "boolean")]
    pub opened: Option<Value>,
    /// The state's `rev`: the answer comes when the tracer changes from it.
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub wait: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub have: Have,
}

/// A command with nothing to say but what every command says.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct TraceArgs {
    /// Asked for with its key: 2 Trace shows, where it changes something (with a picture).
    #[serde(default)]
    #[ts(optional, type = "boolean")]
    pub key: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub have: Have,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct TraceSetArgs {
    /// What to set. "default": back to the app's value (`value`: the setting, or "all" for Revert to defaults).
    #[serde(default)]
    #[ts(
        type = "\"d1\" | \"d2\" | \"f1\" | \"f2\" | \"fmin\" | \"fmax\" | \"tol\" | \"ppo\" | \"dashed\" | \"snap\" | \"every\" | \"name\" | \"shows\" | \"comp\" | \"tab\" | \"default\""
    )]
    pub what: Option<Value>,
    /// The value boxes and the name: their text; tol, ppo and tab: a number; the tick boxes: a boolean; shows: a key
    /// of the state's choices; comp: a target's file.
    #[serde(default)]
    #[ts(type = "string | number | boolean")]
    pub value: Option<Value>,
    /// The value box is left (not typed in): a value past its limits goes to the limit.
    #[serde(default)]
    #[ts(optional, type = "boolean")]
    pub left: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub have: Have,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct TraceLineArgs {
    #[serde(default)]
    #[ts(type = "\"y1\" | \"y2\" | \"x1\" | \"x2\"")]
    pub line: Option<Value>,
    /// A drag: the row or the column it is at.
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub at: Option<Value>,
    /// The drag's end.
    #[serde(default)]
    #[ts(optional, type = "boolean")]
    pub end: Option<Value>,
    /// An arrow key in place of a drag.
    #[serde(default)]
    #[ts(optional, type = "\"up\" | \"down\" | \"left\" | \"right\"")]
    pub arrow: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "boolean")]
    pub shift: Option<Value>,
    /// The zoom: screen pixels a picture pixel.
    #[serde(default)]
    #[ts(type = "number")]
    pub zoom: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub have: Have,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct TraceToolArgs {
    #[serde(default)]
    #[ts(type = "\"trace\" | \"draw\" | \"erase\" | \"pan\"")]
    pub tool: Option<Value>,
    /// The tool used, in the picture's pixels: trace, the point clicked; draw, the last point and those after it;
    /// erase, two corners of the box. None: the tool is chosen.
    #[serde(default)]
    #[ts(optional, type = "[number, number][]")]
    pub points: Option<Value>,
    /// Draw: the pointer went down (one Undo step for the whole drag).
    #[serde(default)]
    #[ts(optional, type = "boolean")]
    pub start: Option<Value>,
    /// Chosen with its key: 2 Trace shows (with a picture).
    #[serde(default)]
    #[ts(optional, type = "boolean")]
    pub key: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub have: Have,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct TraceCurveArgs {
    #[serde(default)]
    #[ts(type = "\"add\" | \"remove\" | \"select\" | \"rename\"")]
    pub action: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub index: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub name: Option<Value>,
    /// Selected by going to its name box: 3 Save's "Added …" stays.
    #[serde(default)]
    #[ts(optional, type = "boolean")]
    pub typing: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub have: Have,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct TraceEditArgs {
    #[serde(default)]
    #[ts(type = "\"smooth\" | \"undo\" | \"redo\" | \"clear\"")]
    pub action: Option<Value>,
    /// Asked for with its key: 2 Trace shows (with a picture).
    #[serde(default)]
    #[ts(optional, type = "boolean")]
    pub key: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub have: Have,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct TraceAddArgs {
    /// Add the target line as target: the name typed for it. None: the add button, as "The graph shows" says.
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub line: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub have: Have,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct TraceSaveTxtArgs {
    /// Where to save: a file for one curve, a folder for more. Neither: the answer's `files` says what there is to
    /// save, for the page's dialog.
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub path: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub folder: Option<Value>,
    /// Yes to the question about the files that are there.
    #[serde(default)]
    #[ts(optional, type = "boolean")]
    pub replace: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub have: Have,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct TraceRemoveArgs {
    /// The answer to the question; none at the first ask.
    #[serde(default)]
    #[ts(optional, type = "boolean")]
    pub yes: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "number")]
    pub have: Have,
}

// ---------------------------------------------------------------- the answers

/// The window after a step, and what the step says. What isn't there says nothing.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct TraceAnswer {
    pub state: TraceState,
    /// Message boxes (title, words), one after the other.
    pub boxes: Vec<TraceBox>,
    /// A bubble at the button clicked: what to do first, or the gaps a save drew straight.
    pub bubble: Option<String>,
    /// A question to ask, then the command again with its answer.
    pub ask: Option<TraceBox>,
    /// trace_set: why a value box's text isn't used (its tooltip while it is bad).
    pub bad: Option<String>,
    /// trace_add: a file was added (the app tells the main window: InputsChanged).
    pub added: bool,
    /// trace_save_txt with no place yet: the files' names, and the folder the dialog starts in.
    pub files: Option<TraceFiles>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct TraceBox {
    pub title: String,
    pub words: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct TraceFiles {
    pub names: Vec<String>,
    pub start: String,
}

/// trace_picture's answer: the picture's pixels, 4 bytes each (red, green, blue, 255), rows from the top; empty when
/// another picture took its place meanwhile. It goes to the page as bytes, not as JSON.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[ts(type = "ArrayBuffer")]
pub struct TracePicture(pub Vec<u8>);

/// What a step says besides the state.
#[derive(Default)]
struct Says {
    bubble: Option<String>,
    ask: Option<TraceBox>,
    bad: Option<String>,
    added: bool,
    files: Option<TraceFiles>,
    /// The boxes stay for the tracer's own window.
    away: bool,
}

fn answer(session: &Session, have: &Have, says: Says) -> TraceAnswer {
    let mut s = session.lock();
    let boxes = if says.away { Vec::new() } else { s.take_boxes() };
    TraceAnswer {
        state: s.state(number(have.as_ref())),
        boxes: boxes.into_iter().map(|words| TraceBox { title: "Trace".to_owned(), words }).collect(),
        bubble: says.bubble,
        ask: says.ask,
        bad: says.bad,
        added: says.added,
        files: says.files,
    }
}

// ---------------------------------------------------------------- reading the arguments

fn number(v: Option<&Value>) -> Option<u64> {
    v.and_then(Value::as_f64).filter(|x| *x >= 0.0).map(|x| x as u64)
}

fn finite(v: Option<&Value>) -> Option<f64> {
    v.and_then(Value::as_f64).filter(|x| x.is_finite())
}

fn missing(field: &str) -> CmdError {
    CmdError::Missing { field: field.to_owned() }
}

fn text<'a>(v: &'a Option<Value>, field: &str) -> Result<&'a str, CmdError> {
    v.as_ref().and_then(Value::as_str).ok_or_else(|| missing(field))
}

/// A whole path, as a dialog gives one (a relative one would land in the program's current folder).
fn whole_path<'a>(v: &'a Option<Value>, field: &str) -> Result<&'a str, CmdError> {
    text(v, field).ok().filter(|p| Path::new(p).is_absolute()).ok_or_else(|| missing(field))
}

fn truth(v: &Option<Value>) -> Option<bool> {
    match v {
        Some(Value::Bool(b)) => Some(*b),
        _ => None,
    }
}

fn points(v: &Value) -> Option<Vec<(f64, f64)>> {
    let Value::List(all) = v else { return None };
    if all.len() > MOST_POINTS {
        return None;
    }
    all.iter()
        .map(|p| match p {
            Value::List(xy) if xy.len() == 2 => Some((finite(xy.first())?, finite(xy.get(1))?)),
            _ => None,
        })
        .collect()
}

fn value_box(what: &str) -> Option<ValueBox> {
    Some(match what {
        "d1" => ValueBox::D1,
        "d2" => ValueBox::D2,
        "f1" => ValueBox::F1,
        "f2" => ValueBox::F2,
        "fmin" => ValueBox::Fmin,
        "fmax" => ValueBox::Fmax,
        _ => return None,
    })
}

fn setting(what: &str) -> Option<Setting> {
    Some(match what {
        "tol" => Setting::Tol,
        "ppo" => Setting::Ppo,
        "fmin" => Setting::Fmin,
        "fmax" => Setting::Fmax,
        "dashed" => Setting::Dashed,
        _ => return None,
    })
}

/// 2 Trace shows for a step asked for with its key, so you see what it changed (TR-901, 902, 904).
fn show_trace(s: &mut Inner, key: Option<&Value>) {
    if args::on(key) && s.t.has_image() {
        s.show_tab(1);
    }
}

// ---------------------------------------------------------------- the picture

/// The targets of the app for "Target of the graph" (Make an EQ may have added or deleted one meanwhile).
fn follow_targets(studio: &Studio, session: &Session) {
    if let Ok(cfg) = studio.load_settings()
        && let Ok(list) = studio.store.inputs.state(&cfg)
    {
        session.follow_targets(list.targets);
    }
}

/// A picture of the user's into the tracer; the question first when curves that were neither added nor saved would go.
pub fn trace_load(studio: &Studio, a: TraceLoadArgs) -> Result<TraceAnswer, CmdError> {
    let session = Session::of(studio);
    let (away, yes) = (args::on(a.away.as_ref()), args::on(a.yes.as_ref()));
    follow_targets(studio, &session);
    let asks = match text(&a.from, "from")? {
        "file" => session.load_file(text(&a.path, "path")?, Entry::None, yes),
        "drop" => session.load_file(text(&a.path, "path")?, session.kept_entry(), yes),
        from @ ("clipboard" | "files") => paste(studio, &session, from == "files", yes),
        _ => return Err(missing("from")),
    };
    let words = if away {
        "Replace the image and traced curves in the tracer?"
    } else {
        "Replace this image and its traced curves?"
    };
    let ask = asks.then(|| TraceBox { title: "Replace image".to_owned(), words: words.to_owned() });
    Ok(answer(&session, &a.have, Says { away, ask, ..Says::default() }))
}

/// Ctrl+V: the clipboard's picture data (`files`: or a picture file copied in File Explorer), with the entry it
/// keeps; none, and the status line says so. True: the question first (Session::load_file).
fn paste(studio: &Studio, session: &Arc<Session>, files: bool, yes: bool) -> bool {
    use winsys::clipboard::{Found, clipboard_picture};
    let entry = session.kept_entry();
    match clipboard_picture(&*studio.clipboard, files, Some) {
        Some((Found::File { path, .. }, _)) => session.load_file(&path, entry, yes),
        Some((Found::Data(data), _)) => session.load_pasted(data.bytes().to_vec(), entry, yes),
        None => {
            session.nothing_pasted();
            false
        }
    }
}

pub fn trace_picture(studio: &Studio, a: TracePictureArgs) -> Result<TracePicture, CmdError> {
    let number = number(a.picture.as_ref()).ok_or_else(|| missing("picture"))?;
    Ok(TracePicture(Session::of(studio).picture(number).unwrap_or_default()))
}

pub fn trace_state(studio: &Studio, a: TraceStateArgs) -> Result<TraceAnswer, CmdError> {
    let session = Session::of(studio);
    if args::on(a.opened.as_ref()) {
        session.opened();
    }
    match number(a.wait.as_ref()) {
        Some(rev) => {
            session.wait(rev, WAIT);
        }
        None => follow_targets(studio, &session),
    }
    Ok(answer(&session, &a.have, Says::default()))
}

/// The tracer's window closed: the app tells it (its page can't, it goes with the window).
pub fn window_closed(studio: &Studio) {
    Session::of(studio).closed();
}

/// Remove image: a picture that loads is dropped, then the question when the picture has traced curves.
pub fn trace_remove_image(studio: &Studio, a: TraceRemoveArgs) -> Result<TraceAnswer, CmdError> {
    let session = Session::of(studio);
    let ask = session.remove_image(truth(&a.yes)).then(|| TraceBox {
        title: "Remove image".to_owned(),
        words: "Remove this image and its traced curves?".to_owned(),
    });
    Ok(answer(&session, &a.have, Says { ask, ..Says::default() }))
}

// ---------------------------------------------------------------- the steps

pub fn trace_set(studio: &Studio, a: TraceSetArgs) -> Result<TraceAnswer, CmdError> {
    let session = Session::of(studio);
    let what = text(&a.what, "what")?;
    let mut bad = None;
    if let Some(key) = value_box(what) {
        let typed = text(&a.value, "value")?;
        let left = args::on(a.left.as_ref());
        session.step(|s| if left { s.left(key, typed) } else { bad = s.typed(key, typed) });
        return Ok(answer(&session, &a.have, Says { bad, ..Says::default() }));
    }
    let value = || missing("value");
    match what {
        "name" => {
            let name = text(&a.value, "value")?;
            session.step(|s| s.set_name(name));
        }
        "tol" => {
            let tol = finite(a.value.as_ref()).filter(|x| (8.0..=128.0).contains(x)).ok_or_else(value)?;
            session.step(|s| s.set_tol(tol as i64));
        }
        "ppo" => {
            let ppo = finite(a.value.as_ref()).filter(|x| [12.0, 24.0, 48.0, 96.0].contains(x)).ok_or_else(value)?;
            session.step(|s| s.set_ppo(ppo as i64));
        }
        "dashed" | "snap" | "every" => {
            let on = truth(&a.value).ok_or_else(value)?;
            session.step(|s| match what {
                "dashed" => s.set_dashed(on),
                "snap" => s.t.v.snap = on,
                _ => s.t.v.every = on,
            });
        }
        "shows" => {
            let key = text(&a.value, "value")?;
            let shows = Shows::ALL.into_iter().find(|s| s.key() == key).ok_or_else(value)?;
            session.step(|s| s.set_shows(shows, s.comp.clone()));
        }
        "comp" => {
            let name = text(&a.value, "value")?;
            session.step(|s| {
                if s.targets.iter().any(|t| t == name) {
                    s.set_shows(s.shows, Some(name.to_owned()));
                }
            });
        }
        "tab" => {
            let tab = finite(a.value.as_ref()).filter(|x| [0.0, 1.0, 2.0].contains(x)).ok_or_else(value)?;
            session.step(|s| s.show_tab(tab as usize));
        }
        "default" => {
            let which = text(&a.value, "value")?;
            let which = if which == "all" { None } else { Some(setting(which).ok_or_else(value)?) };
            session.step(|s| s.t.make_auto(which));
        }
        _ => return Err(missing("what")),
    }
    Ok(answer(&session, &a.have, Says::default()))
}

pub fn trace_line(studio: &Studio, a: TraceLineArgs) -> Result<TraceAnswer, CmdError> {
    let session = Session::of(studio);
    let line = match text(&a.line, "line")? {
        "y1" => CalLine::Y1,
        "y2" => CalLine::Y2,
        "x1" => CalLine::X1,
        "x2" => CalLine::X2,
        _ => return Err(missing("line")),
    };
    let zoom = finite(a.zoom.as_ref()).filter(|z| *z > 0.0).ok_or_else(|| missing("zoom"))?;
    if let Some(arrow) = &a.arrow {
        let arrow = match arrow.as_str() {
            Some("up") => Arrow::Up,
            Some("down") => Arrow::Down,
            Some("left") => Arrow::Left,
            Some("right") => Arrow::Right,
            _ => return Err(missing("arrow")),
        };
        let shift = args::on(a.shift.as_ref());
        session.step(|s| {
            if s.t.arrow_key(line, arrow, shift, zoom) {
                // (the line's values are 1 Axes')
                s.show_tab(0);
            }
        });
    } else {
        let at = match &a.at {
            None => None,
            at => Some(finite(at.as_ref()).ok_or_else(|| missing("at"))?),
        };
        let end = args::on(a.end.as_ref());
        session.step(|s| {
            if !s.t.has_image() {
                return;
            }
            if let Some(at) = at {
                s.t.move_line(line, at, zoom);
            }
            if end {
                s.t.fit_settings();
            }
        });
    }
    Ok(answer(&session, &a.have, Says::default()))
}

pub fn trace_tool(studio: &Studio, a: TraceToolArgs) -> Result<TraceAnswer, CmdError> {
    let session = Session::of(studio);
    let tool = Tool::of(text(&a.tool, "tool")?).ok_or_else(|| missing("tool"))?;
    match &a.points {
        None => session.step(|s| {
            show_trace(s, a.key.as_ref());
            s.set_tool(tool);
        }),
        Some(list) => {
            let list = points(list).filter(|l| !l.is_empty()).ok_or_else(|| missing("points"))?;
            let start = args::on(a.start.as_ref());
            session.step(|s| {
                if !s.t.has_image() {
                    return;
                }
                match tool {
                    Tool::Trace => s.trace_at(list[0].0, list[0].1),
                    Tool::Draw => s.draw(&list, start),
                    Tool::Erase => s.erase(list[0], list[list.len() - 1]),
                    Tool::Pan => {}
                }
            });
        }
    }
    Ok(answer(&session, &a.have, Says::default()))
}

/// Trace automatically: the next curve in the picture.
pub fn trace_auto(studio: &Studio, a: TraceArgs) -> Result<TraceAnswer, CmdError> {
    let session = Session::of(studio);
    session.step(|s| {
        if s.t.has_image() {
            show_trace(s, a.key.as_ref());
            s.auto_trace();
        }
    });
    Ok(answer(&session, &a.have, Says::default()))
}

pub fn trace_curve(studio: &Studio, a: TraceCurveArgs) -> Result<TraceAnswer, CmdError> {
    let session = Session::of(studio);
    let action = text(&a.action, "action")?;
    if action == "add" {
        session.step(Inner::add_curve);
        return Ok(answer(&session, &a.have, Says::default()));
    }
    let i = number(a.index.as_ref()).ok_or_else(|| missing("index"))? as usize;
    match action {
        "remove" => session.step(|s| s.curve_step(|t| t.remove_curve(i))),
        "select" if args::on(a.typing.as_ref()) => session.step(|s| s.select_curve(i)),
        "select" => session.step(|s| {
            s.curve_step(|t| {
                t.select_curve(i);
            })
        }),
        "rename" => {
            let name = text(&a.name, "name")?;
            session.step(|s| s.rename_curve(i, name));
        }
        _ => return Err(missing("action")),
    }
    Ok(answer(&session, &a.have, Says::default()))
}

pub fn trace_edit(studio: &Studio, a: TraceEditArgs) -> Result<TraceAnswer, CmdError> {
    let session = Session::of(studio);
    let action = text(&a.action, "action")?;
    if !["smooth", "undo", "redo", "clear"].contains(&action) {
        return Err(missing("action"));
    }
    session.step(|s| {
        if !s.t.has_image() {
            return;
        }
        show_trace(s, a.key.as_ref());
        match action {
            "smooth" => s.curve_step(tracer::Tracer::smooth),
            "undo" => s.curve_step(tracer::Tracer::undo),
            "redo" => s.curve_step(tracer::Tracer::redo),
            _ => s.clear_curve(),
        }
    });
    Ok(answer(&session, &a.have, Says::default()))
}

/// Find axes again; the labels are read after.
pub fn trace_detect(studio: &Studio, a: TraceArgs) -> Result<TraceAnswer, CmdError> {
    let session = Session::of(studio);
    session.detect();
    Ok(answer(&session, &a.have, Says::default()))
}

/// Read labels.
pub fn trace_read_labels(studio: &Studio, a: TraceArgs) -> Result<TraceAnswer, CmdError> {
    let session = Session::of(studio);
    session.read_labels();
    Ok(answer(&session, &a.have, Says::default()))
}

/// The automatic read of a website's picture once more (a load starts the first by itself).
pub fn trace_auto_read(studio: &Studio, a: TraceArgs) -> Result<TraceAnswer, CmdError> {
    let session = Session::of(studio);
    session.read_again();
    Ok(answer(&session, &a.have, Says::default()))
}

// ---------------------------------------------------------------- 3 Save

/// The target to add back to a graph that shows the difference from one, unsmoothed as Make an EQ's preview gives it
/// (its smoothing would round off the graph's peaks); None for the other types. Err: what to do first.
fn compensation(studio: &Studio, session: &Session) -> Result<Option<Compensation>, String> {
    let (shows, comp, targets) = {
        let s = session.lock();
        (s.shows, s.comp.clone(), !s.targets.is_empty())
    };
    if let Some(first) = shows.missing_target(comp.is_some(), targets) {
        return Err(first.to_owned());
    }
    let Some(name) = comp.filter(|_| shows.from_target()) else { return Ok(None) };
    let asked = SourceArgs {
        src: Some(Value::from("app")),
        kind: Some(Value::from("target")),
        names: Some(Value::List(vec![Value::from(name.clone())])),
        unsmoothed: Some(Value::Bool(true)),
        ..SourceArgs::default()
    };
    match studio.eq_preview(asked).map_err(|e| e.to_string())? {
        PreviewAnswer::Curve { vals, .. } => Compensation::new(&name, vals).map(Some),
        PreviewAnswer::ListOnly(lo) => Err(lo.list_only.message),
    }
}

/// Add as measurement, Add as target, or Add the target line as target (TR-741 to 750): the files into the app, in
/// use; a measurement is then the only one ticked.
pub fn trace_add(studio: &Studio, a: TraceAddArgs) -> Result<TraceAnswer, CmdError> {
    let session = Session::of(studio);
    let line = match &a.line {
        None => None,
        name => Some(text(name, "line")?),
    };
    let nothing = |bubble| Ok(answer(&session, &a.have, Says { bubble, ..Says::default() }));
    if session.lock().busy() {
        return nothing(None);
    }
    let comp = match compensation(studio, &session) {
        Ok(comp) => comp,
        Err(first) => return nothing(Some(first)),
    };
    let (outs, written, kind, source) = {
        let s = session.lock();
        let note = s.source_note();
        let target = line.is_some() || s.shows.as_target();
        let outs = match line {
            Some(name) => match s.t.target_line_outputs(name, comp.as_ref(), &note) {
                Some(outs) => outs,
                None => {
                    drop(s);
                    return nothing(None);
                }
            },
            None => s.t.save_outputs(target, comp.as_ref(), &note),
        };
        let outs = match outs {
            Ok(outs) => outs,
            Err(first) => {
                drop(s);
                return nothing(Some(first));
            }
        };
        let written = match line {
            Some(_) => written(&s.t, s.t.target_line()),
            None => written(&s.t, s.t.curves_to_save(target)),
        };
        // (a measurement's source record has the entry's own name; a target's has the target's)
        let name = target.then(|| ntpath::splitext(&outs[0].file).0.to_owned());
        (outs, written, if target { Kind::Target } else { Kind::Measurement }, s.source_record(name.as_deref()))
    };
    let names = match add_files(studio, kind, &outs, source) {
        Ok(names) => names,
        Err(e) => {
            let title = match (line, kind) {
                (Some(_), _) => "Add the target line as target",
                (None, Kind::Target) => "Add as target",
                (None, Kind::Measurement) => "Add as measurement",
            };
            session.change(Inner::questioned);
            let mut out = answer(&session, &a.have, Says::default());
            out.boxes.push(TraceBox { title: title.to_owned(), words: e.to_string() });
            return Ok(out);
        }
    };
    follow_targets(studio, &session);
    session.change(|s| {
        let only = line.is_none() && kind == Kind::Target && s.t.only_selected_added();
        s.added(added_words(kind == Kind::Target, &names, only), written);
    });
    let bubble = Some(gaps_text(&outs)).filter(|g| !g.is_empty());
    Ok(answer(&session, &a.have, Says { bubble, added: true, ..Says::default() }))
}

/// The curves that an add or Save .txt writes, kept to know a curve that is safe in a file (Inner's `written`).
fn written<'a>(t: &tracer::Tracer, curves: impl IntoIterator<Item = &'a tracer::Curve>) -> Vec<Written> {
    curves.into_iter().map(|c| Written { ys: c.ys.clone(), axes: t.calib() }).collect()
}

/// The files into the app as one set (one number for all when a name is taken, so they stay one device). A traced
/// graph is a device of its own: exactly its files are ticked.
fn add_files(studio: &Studio, kind: Kind, outs: &[Output], source: Option<Value>) -> Result<Vec<String>, CmdError> {
    let file = |o: &Output| {
        let parts = [("name", &o.file), ("content", &o.text)];
        Value::Dict(parts.into_iter().map(|(k, v)| (k.to_owned(), Value::from(v.clone()))).collect())
    };
    let added = crate::files::files_add(
        studio,
        AddArgs {
            kind: Some(Value::from(if kind == Kind::Target { "target" } else { "measurement" })),
            files: Some(Value::List(outs.iter().map(file).collect())),
            source,
            ..AddArgs::default()
        },
    )?;
    if kind == Kind::Measurement {
        let others: Vec<Value> = added
            .inputs
            .list
            .measurements
            .iter()
            .filter(|m| !added.names.contains(&m.name))
            .map(|m| Value::from(m.name.clone()))
            .collect();
        let mut cfg = added.settings;
        py::set_path(&mut cfg, "files.excluded", Value::List(others));
        studio.eq_save_settings(WithSettings { settings: Some(cfg) })?;
    }
    Ok(added.names)
}

/// Save .txt…: the measurement curves (or a target line alone) as files where the page's dialog says.
pub fn trace_save_txt(studio: &Studio, a: TraceSaveTxtArgs) -> Result<TraceAnswer, CmdError> {
    let session = Session::of(studio);
    let says = |says: Says| Ok(answer(&session, &a.have, says));
    if session.lock().busy() {
        return says(Says::default());
    }
    let outs = compensation(studio, &session).and_then(|comp| {
        let s = session.lock();
        let outs = s.t.save_outputs(false, comp.as_ref(), &s.source_note())?;
        Ok((outs, written(&s.t, s.t.curves_to_save(false))))
    });
    let (outs, written) = match outs {
        Ok(got) => got,
        Err(first) => return says(Says { bubble: Some(first), ..Says::default() }),
    };
    let names = || outs.iter().map(|o| o.file.clone()).collect::<Vec<_>>();
    let paths: Vec<String> = match (&a.path, &a.folder) {
        (Some(_), _) if outs.len() == 1 => vec![whole_path(&a.path, "path")?.to_owned()],
        (_, Some(_)) => {
            let folder = whole_path(&a.folder, "folder")?;
            outs.iter().map(|o| ntpath::join(folder, &o.file)).collect()
        }
        _ => {
            let start = ntpath::join(&session.lock().home, "Downloads");
            return says(Says { files: Some(TraceFiles { names: names(), start }), ..Says::default() });
        }
    };
    // (one file: Windows' own dialog asked before it gave the name)
    if a.path.is_none() && !args::on(a.replace.as_ref()) {
        let there: Vec<String> =
            paths.iter().filter(|p| Path::new(p).exists()).map(|p| ntpath::basename(p).to_owned()).collect();
        if !there.is_empty() {
            session.change(Inner::questioned);
            let ask = Some(TraceBox { title: "Save .txt".to_owned(), words: replace_question(&there) });
            return says(Says { ask, ..Says::default() });
        }
    }
    for (path, o) in paths.iter().zip(&outs) {
        if let Err(e) = files::write_text(Path::new(path), &o.text, &TextOptions::default()) {
            let why = os_words(&e, Call::Open, Path::new(path));
            session.change(|s| s.boxed(cant_save_words(path, &why)));
            return says(Says::default());
        }
    }
    session.change(|s| s.saved(saved_words(&paths), written));
    says(Says { bubble: Some(gaps_text(&outs)).filter(|g| !g.is_empty()), ..Says::default() })
}

// ---------------------------------------------------------------- the Guide

/// The Guide's sample graph, opened as a picture after trace_keep (trace_put_back closes it); asked for once more, its
/// curves are traced. A picture of the user's is never replaced nor traced.
pub fn trace_sample(studio: &Studio, a: TraceArgs) -> Result<TraceAnswer, CmdError> {
    let session = Session::of(studio);
    session.trace_sample();
    session.load_sample();
    Ok(answer(&session, &a.have, Says::default()))
}

/// The Guide starts: the tracer's values, settings and tab kept.
pub fn trace_keep(studio: &Studio, a: TraceArgs) -> Result<TraceAnswer, CmdError> {
    let session = Session::of(studio);
    session.keep();
    Ok(answer(&session, &a.have, Says::default()))
}

/// The Guide's end: the sample graph closes, and what trace_keep kept comes back.
pub fn trace_put_back(studio: &Studio, a: TraceArgs) -> Result<TraceAnswer, CmdError> {
    let session = Session::of(studio);
    session.put_back();
    Ok(answer(&session, &a.have, Says::default()))
}

// ---------------------------------------------------------------- the contract

pub const COMMANDS: &[Command] = &[
    Command::new::<TraceLoadArgs, TraceAnswer>("trace_load"),
    Command::new::<TracePictureArgs, TracePicture>("trace_picture"),
    Command::new::<TraceStateArgs, TraceAnswer>("trace_state"),
    Command::new::<TraceSetArgs, TraceAnswer>("trace_set"),
    Command::new::<TraceLineArgs, TraceAnswer>("trace_line"),
    Command::new::<TraceToolArgs, TraceAnswer>("trace_tool"),
    Command::new::<TraceArgs, TraceAnswer>("trace_auto"),
    Command::new::<TraceCurveArgs, TraceAnswer>("trace_curve"),
    Command::new::<TraceEditArgs, TraceAnswer>("trace_edit"),
    Command::new::<TraceArgs, TraceAnswer>("trace_detect"),
    Command::new::<TraceArgs, TraceAnswer>("trace_read_labels"),
    Command::new::<TraceArgs, TraceAnswer>("trace_auto_read"),
    Command::new::<TraceAddArgs, TraceAnswer>("trace_add"),
    Command::new::<TraceSaveTxtArgs, TraceAnswer>("trace_save_txt"),
    Command::new::<TraceRemoveArgs, TraceAnswer>("trace_remove_image"),
    Command::new::<TraceArgs, TraceAnswer>("trace_sample"),
    Command::new::<TraceArgs, TraceAnswer>("trace_keep"),
    Command::new::<TraceArgs, TraceAnswer>("trace_put_back"),
];

pub const EVENTS: &[Event] = &[];

/// Any of the tracer's commands from the page's JSON, for the tests of its requests: a body that isn't an object is
/// read as an empty one, and a fault of the code is an internal error (eq::call's way).
pub fn call(studio: &Studio, command: &str, a: serde_json::Value) -> Result<serde_json::Value, CmdError> {
    catch_unwind(AssertUnwindSafe(|| dispatch(studio, command, a))).unwrap_or_else(|fault| {
        let said = fault_words(&*fault);
        base::log::say(&format!("{command}: {said}"));
        Err(CmdError::Internal { words: format!("{said}. {}", studio.check_log()) })
    })
}

fn dispatch(s: &Studio, command: &str, a: serde_json::Value) -> Result<serde_json::Value, CmdError> {
    fn run<A: DeserializeOwned + Default, R: Serialize>(
        s: &Studio,
        a: serde_json::Value,
        f: impl FnOnce(&Studio, A) -> Result<R, CmdError>,
    ) -> Result<serde_json::Value, CmdError> {
        let a = if a.is_object() { serde_json::from_value(a).unwrap_or_default() } else { A::default() };
        f(s, a).and_then(|v| serde_json::to_value(v).map_err(|e| CmdError::Internal { words: e.to_string() }))
    }
    match command {
        "trace_load" => run(s, a, trace_load),
        "trace_picture" => run(s, a, trace_picture),
        "trace_state" => run(s, a, trace_state),
        "trace_set" => run(s, a, trace_set),
        "trace_line" => run(s, a, trace_line),
        "trace_tool" => run(s, a, trace_tool),
        "trace_auto" => run(s, a, trace_auto),
        "trace_curve" => run(s, a, trace_curve),
        "trace_edit" => run(s, a, trace_edit),
        "trace_detect" => run(s, a, trace_detect),
        "trace_read_labels" => run(s, a, trace_read_labels),
        "trace_auto_read" => run(s, a, trace_auto_read),
        "trace_add" => run(s, a, trace_add),
        "trace_save_txt" => run(s, a, trace_save_txt),
        "trace_remove_image" => run(s, a, trace_remove_image),
        "trace_sample" => run(s, a, trace_sample),
        "trace_keep" => run(s, a, trace_keep),
        "trace_put_back" => run(s, a, trace_put_back),
        _ => Err(CmdError::Words { words: format!("Unknown {command}") }),
    }
}
