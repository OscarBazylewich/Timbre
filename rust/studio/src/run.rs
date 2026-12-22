//! The EQ method (plan 2.5, 2.4, 2.6): the curves' analysis, Settings to try with the time estimate, Calculate's run
//! with its progress and Cancel, an EQ file's or a profile's EQ read for Manual, and the settings boxes' rules.
//!
//! One run at a time, on a thread of its own (service.run and _run_job): its progress goes to the page as run-progress
//! events (at most every 100 ms, and when the words change), its end as run-ended; run_state gives everything, the
//! result too, to a page made again. Cancel sets a flag every fit reads at each least-squares step, so a run stops
//! within 100 ms (Rust threads can't be ended from outside: BE-RUN-05).

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use autoset::{Analysis, AutoResult};
use base::pyjson::{self, Value};
use eqset::forms::{self, BoxKind, Limits, Typed};
use eqset::py;
use eqset::settings::{LIMIT_PAIRS, Pair};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::contract::{CmdError, Command, Event, NoArgs};
use crate::eq::{Emitter, Loaded, Studio, WithSettings, args, base_name, load_curves, lock, stem_of, words};

// ---------------------------------------------------------------- the run's state

/// How a run stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum RunStatus {
    #[default]
    Idle,
    Running,
    Done,
    Error,
    Cancelled,
}

/// A run's result as Your result shows it (service._run_job's payload): every result's summary, what it was made for
/// (the graph may show another device by then), the pick, the lowest-error one, the pick's case and the settings it
/// ran with (the automatic values put in).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct RunPayload {
    pub mode: String,
    #[ts(type = "Array<Record<string, unknown>>")]
    pub results: Vec<Value>,
    pub device: String,
    pub target_name: String,
    pub meas_files: Vec<String>,
    pub target_file: String,
    pub pick: usize,
    pub best: usize,
    /// The fitting's own time, s (one decimal): "Done in N s".
    pub seconds: f64,
    /// "target" (it sounds the same as the target), "best" (as close as the limits allow), or none.
    pub pick_case: Option<String>,
    #[ts(type = "number | null")]
    pub ear_db: Value,
    #[ts(type = "Record<string, unknown>")]
    pub settings: Value,
}

/// Everything about the run (run_state): a page made again shows it as it is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, TS)]
pub struct RunState {
    pub id: Option<u64>,
    pub status: RunStatus,
    pub mode: String,
    pub done: usize,
    pub total: usize,
    pub message: String,
    /// Seconds since Calculate (one decimal).
    pub elapsed: Option<f64>,
    pub result: Option<RunPayload>,
}

/// run-progress's payload.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct RunProgress {
    pub id: u64,
    pub done: usize,
    pub total: usize,
    pub message: String,
    pub elapsed: f64,
}

/// run-ended's payload.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct RunEnded {
    pub id: u64,
    pub status: RunStatus,
    pub message: String,
}

#[derive(Default)]
struct Job {
    state: RunState,
    started: Option<Instant>,
    /// The analysis the run used was the page's (its key was the run's own): for the tests of BE-RUN-02.
    page_analysis: Option<bool>,
}

/// The run of the app: one at a time.
#[derive(Default)]
pub(crate) struct RunShared {
    job: Mutex<Job>,
    stop: AtomicBool,
    next: AtomicU64,
}

fn elapsed(started: Option<Instant>) -> f64 {
    started.map_or(0.0, |t| py::round_places(t.elapsed().as_secs_f64(), 1))
}

impl RunShared {
    fn state(&self) -> RunState {
        let j = lock(&self.job);
        let mut st = j.state.clone();
        st.elapsed = j.started.map(|t| elapsed(Some(t)));
        st
    }

    /// Progress of run `id` (dropped once it isn't the run of the app).
    fn progress(&self, id: u64, done: usize, total: usize, message: &str) -> Option<RunProgress> {
        let mut j = lock(&self.job);
        if j.state.id != Some(id) {
            return None;
        }
        (j.state.done, j.state.total, j.state.message) = (done, total, message.to_owned());
        Some(RunProgress { id, done, total, message: message.to_owned(), elapsed: elapsed(j.started) })
    }

    fn end(&self, id: u64, status: RunStatus, message: Option<String>, result: Option<RunPayload>) -> Option<RunEnded> {
        let mut j = lock(&self.job);
        if j.state.id != Some(id) {
            return None;
        }
        j.state.status = status;
        if let Some(m) = message {
            j.state.message = m;
        }
        j.state.result = result;
        Some(RunEnded { id, status, message: j.state.message.clone() })
    }
}

// ---------------------------------------------------------------- the commands' arguments and answers

/// Make an EQ's settings and the page's analysis of the curves (eq_auto, run_start).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct AutoArgs {
    #[serde(default)]
    #[ts(optional, type = "Record<string, unknown>")]
    pub settings: Option<Value>,
    #[serde(default)]
    #[ts(optional = nullable, as = "Option<Analysis>")]
    pub analysis: Option<Value>,
}

/// run_start's request: the EQ method ("best_fit"), the settings and the page's analysis.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct RunArgs {
    #[serde(default)]
    #[ts(optional, type = "\"best_fit\"")]
    pub mode: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "Record<string, unknown>")]
    pub settings: Option<Value>,
    #[serde(default)]
    #[ts(optional = nullable, as = "Option<Analysis>")]
    pub analysis: Option<Value>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
pub struct RunStarted {
    pub id: u64,
}

/// An EQ file's or pasted text's EQ to read (Manual's Import an EQ file… and Paste filters, Listen's): the text, or
/// a file of this PC by its path (20 MB at most); the settings give the sample rate.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct ReadArgs {
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub text: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub path: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "Record<string, unknown>")]
    pub settings: Option<Value>,
    /// The file is read for Listen's EQs to compare, which words a file it can't read "Couldn't read file: …"
    /// (Manual's words are "Couldn't read the file: …").
    #[serde(default)]
    #[ts(optional, type = "boolean")]
    pub listen: Option<Value>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct ProfileArgs {
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub id: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "Record<string, unknown>")]
    pub settings: Option<Value>,
}

/// A device's profile as an EQ by hand (Profiles' Edit in Make an EQ, Manual's device profile): its name and its EQ.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct ProfileEq {
    pub name: String,
    #[serde(flatten)]
    pub eq: eqtext::EqText,
}

/// The form a settings box is in: its limits and from/to pairs, and the steps of ↑ ↓ (KEY_STEPS in Settings,
/// ADJUST_STEPS in Adjust the target).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
pub enum Form {
    Settings,
    Adjust,
    Editor,
    Tone,
    Tracer,
}

/// A settings box's text (form_typed, form_left, form_step): its form, its setting's path, its kind, the text in it,
/// the step (1 or -1, form_step), and the values the form holds (its from/to pair's other value).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct FormArgs {
    #[serde(default)]
    #[ts(optional, as = "Option<Form>")]
    pub form: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub path: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "\"num\" | \"intlist\" | \"numlist\"")]
    pub kind: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub text: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "1 | -1")]
    pub n: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "Record<string, unknown>")]
    pub settings: Option<Value>,
}

/// What a box does as you leave it (web\src\lib\forms\types.ts's LeftAnswer): a value to use (null: none), what the
/// box shows now (null: as it is), words to say ("Adjusted to …").
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct LeftAnswer {
    #[ts(type = "unknown")]
    pub value: Value,
    pub show: Option<String>,
    pub say: Option<String>,
}

/// What a number box does at ↑ ↓ (types.ts's StepAnswer).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "do", rename_all = "snake_case")]
pub enum StepAnswer {
    Nothing,
    ShowInUse {
        text: String,
    },
    Use {
        text: String,
        #[ts(type = "unknown")]
        value: Value,
    },
}

pub const COMMANDS: &[Command] = &[
    Command::new::<WithSettings, Analysis>("eq_analysis"),
    Command::new::<AutoArgs, AutoResult>("eq_auto"),
    Command::new::<RunArgs, RunStarted>("run_start"),
    Command::new::<NoArgs, RunState>("run_state"),
    Command::new::<NoArgs, ()>("run_cancel"),
    Command::new::<ReadArgs, eqtext::EqText>("eq_read_filters"),
    Command::new::<ProfileArgs, Option<ProfileEq>>("eq_read_profile"),
    Command::new::<FormArgs, Typed>("form_typed"),
    Command::new::<FormArgs, LeftAnswer>("form_left"),
    Command::new::<FormArgs, StepAnswer>("form_step"),
];

pub const EVENTS: &[Event] = &[Event::new::<RunProgress>("run-progress"), Event::new::<RunEnded>("run-ended")];

// ---------------------------------------------------------------- the analysis and Settings to try

/// The page's analysis as it sent it (one that isn't an analysis: none).
fn analysis_of(v: Option<&Value>) -> Option<Analysis> {
    v.filter(|v| matches!(v, Value::Dict(_))).and_then(|v| pyjson::from_value(v.clone()).ok())
}

/// The curves' analysis for the automatic settings, with its key (which curves and settings it was made from): asked
/// for after the curves, as the graph mustn't wait for it (BE-CURV-10).
pub fn eq_analysis(s: &Studio, a: WithSettings) -> Result<Analysis, CmdError> {
    let cfg = s.cfg_from(a.settings.as_ref())?;
    let l = s.load_selected(&cfg)?;
    analysed(&cfg, &l).map_err(words)
}

fn analysed(cfg: &Value, l: &Loaded) -> Result<Analysis, String> {
    let texts: Vec<&str> = l.meas_texts.iter().map(String::as_str).collect();
    let mut an = autoset::analyse(cfg, &l.curves, &texts)?;
    an.key = Some(autoset::analysis_key(cfg, &texts, &l.target_text));
    Ok(an)
}

/// The analysis a run uses (BE-RUN-02): the page's when its key is the run's own curves' and settings', else the
/// curves analysed again (files just changed: the page's is of the IEM before). True when it was the page's.
pub fn analysis_for(cfg: &Value, l: &Loaded, page: Option<Analysis>) -> Result<(Analysis, bool), String> {
    let texts: Vec<&str> = l.meas_texts.iter().map(String::as_str).collect();
    let key = autoset::analysis_key(cfg, &texts, &l.target_text);
    match page {
        Some(an) if an.key.as_deref() == Some(key.as_str()) => Ok((an, true)),
        _ => Ok((analysed(cfg, l)?, false)),
    }
}

/// The automatic values for exactly these settings, their reasons and the time estimate (/api/auto); it reads
/// timing.json, so it runs off the window's thread.
pub fn eq_auto(s: &Studio, a: AutoArgs) -> Result<AutoResult, CmdError> {
    let cfg = s.cfg_from(a.settings.as_ref())?;
    Ok(autoset::auto_result(&cfg, analysis_of(a.analysis.as_ref()).as_ref(), &s.timing))
}

// ---------------------------------------------------------------- Calculate

/// Calculate (/api/run): the settings saved, then one run at a time on a thread of its own; "Another EQ calculation
/// is already in progress" while one runs.
pub fn run_start(s: &Studio, a: RunArgs) -> Result<RunStarted, CmdError> {
    let mode = a.mode.as_ref().and_then(Value::as_str).unwrap_or_default();
    if !eqset::settings::MODES.iter().any(|(m, _)| *m == mode) {
        return Err(words("Missing EQ method"));
    }
    let cfg = s.cfg_from(a.settings.as_ref())?;
    s.save_settings(&cfg)?;
    let id = {
        let mut j = lock(&s.run.job);
        if j.state.status == RunStatus::Running {
            return Err(CmdError::Busy { words: "Another EQ calculation is already in progress".to_owned() });
        }
        s.run.stop.store(false, Ordering::SeqCst);
        let id = s.run.next.fetch_add(1, Ordering::SeqCst) + 1;
        *j = Job {
            state: RunState {
                id: Some(id),
                status: RunStatus::Running,
                mode: mode.to_owned(),
                done: 0,
                total: 1,
                message: "In progress…".to_owned(),
                elapsed: None,
                result: None,
            },
            started: Some(Instant::now()),
            page_analysis: None,
        };
        id
    };
    let job = JobRun {
        id,
        mode: mode.to_owned(),
        shared: s.run.clone(),
        store: s.store.clone(),
        rigs: s.rigs.clone(),
        timing: s.timing.clone(),
        emit: s.emit.clone(),
        log: s.check_log(),
    };
    let page = analysis_of(a.analysis.as_ref());
    std::thread::Builder::new().name("Calculate".to_owned()).spawn(move || job.run(cfg, page)).map_err(|e| {
        let why = base::words::win_worded(e).to_string();
        s.run.end(id, RunStatus::Error, Some(why.clone()), None);
        words(why)
    })?;
    Ok(RunStarted { id })
}

/// How the run stands, with its result once done (/api/job).
pub fn run_state(s: &Studio) -> RunState {
    s.run.state()
}

/// Cancel: the run stops within a least-squares step; its line says "Canceled".
pub fn run_cancel(s: &Studio) {
    s.run.stop.store(true, Ordering::SeqCst);
}

/// Whether the run used the page's analysis (None: no run used one yet).
pub fn run_used_page_analysis(s: &Studio) -> Option<bool> {
    lock(&s.run.job).page_analysis
}

/// What a run's thread needs of the Studio.
struct JobRun {
    id: u64,
    mode: String,
    shared: Arc<RunShared>,
    store: Arc<store::Store>,
    rigs: Arc<rigs::Rigs>,
    timing: Arc<autoset::Timing>,
    emit: Arc<dyn Emitter>,
    log: String,
}

/// The progress events' throttle: the last one sent, and its words.
struct Sent {
    at: Option<Instant>,
    message: String,
}

const EVERY: std::time::Duration = std::time::Duration::from_millis(100);

impl JobRun {
    fn emit<T: Serialize>(&self, event: &str, payload: &T) {
        if let Ok(v) = serde_json::to_value(payload) {
            self.emit.emit(event, v);
        }
    }

    fn say(&self, sent: &Mutex<Sent>, done: usize, total: usize, message: &str) {
        let Some(p) = self.shared.progress(self.id, done, total, message) else { return };
        // (after Cancel the fits still report for a few ms: 1.7.17 said nothing more)
        if self.shared.stop.load(Ordering::SeqCst) {
            return;
        }
        let mut last = lock(sent);
        if last.message != message || last.at.is_none_or(|t| t.elapsed() >= EVERY) {
            (last.at, last.message) = (Some(Instant::now()), message.to_owned());
            drop(last);
            self.emit("run-progress", &p);
        }
    }

    fn run(self, cfg: Value, page: Option<Analysis>) {
        let sent = Mutex::new(Sent { at: None, message: String::new() });
        let out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.work(cfg, page, &sent)))
            .unwrap_or_else(|fault| Err(fit::RunError::Failed(crate::eq::fault_words(&*fault))));
        let ended = match out {
            Ok(payload) => self.shared.end(self.id, RunStatus::Done, None, Some(payload)),
            Err(fit::RunError::Canceled) => {
                self.shared.end(self.id, RunStatus::Cancelled, Some("Canceled".to_owned()), None)
            }
            Err(fit::RunError::Refused(w)) => {
                base::log::say(&format!("Calculate: {w}"));
                self.shared.end(self.id, RunStatus::Error, Some(w), None)
            }
            Err(fit::RunError::Failed(w)) => {
                base::log::say(&format!("Calculate: {w}"));
                let w = if w.is_empty() { format!("Couldn't generate an EQ. {}", self.log) } else { w };
                self.shared.end(self.id, RunStatus::Error, Some(w), None)
            }
        };
        if let Some(e) = ended {
            self.emit("run-ended", &e);
        }
    }

    fn work(&self, mut cfg: Value, page: Option<Analysis>, sent: &Mutex<Sent>) -> Result<RunPayload, fit::RunError> {
        let refused = |e: CmdError| fit::RunError::Refused(e.to_string());
        let (target, measurements) =
            self.store.inputs.selected(&cfg).map_err(|e| fit::RunError::Refused(e.to_string()))?;
        self.say(sent, 0, 1, "Loading files…");
        let l = load_curves(&self.rigs, &cfg, target, measurements).map_err(refused)?;
        if cfg.get("auto").and_then(|a| a.get("enabled")).is_some_and(py::truthy) {
            let (an, own) = analysis_for(&cfg, &l, page).map_err(fit::RunError::Refused)?;
            lock(&self.shared.job).page_analysis = Some(own);
            let plan = autoset::plan(&cfg, &an);
            autoset::apply(&mut cfg, &plan.values);
        }
        if self.shared.stop.load(Ordering::SeqCst) {
            return Err(fit::RunError::Canceled);
        }
        let t0 = Instant::now();
        let progress = |p: &fit::Progress| self.say(sent, p.done, p.total, &p.message);
        let run = fit::run(
            &cfg,
            fit::RunCurves::of(&l.curves),
            fit::Method::Best,
            fit::threads(&cfg),
            &self.shared.stop,
            &progress,
        )?;
        let seconds = t0.elapsed().as_secs_f64();
        if let Err(e) = self.timing.learn(&cfg, seconds) {
            base::log::say(&format!("The time estimate couldn't learn from this run: {e}"));
        }
        let meas_files: Vec<String> = l.measurements.iter().map(|p| base_name(p)).collect();
        Ok(RunPayload {
            mode: self.mode.clone(),
            results: run.results.iter().map(fit::RunResult::summary).collect(),
            device: store::inputs::device_name(&meas_files),
            target_name: stem_of(&l.target),
            meas_files,
            target_file: base_name(&l.target),
            pick: run.pick,
            best: run.best,
            seconds: py::round_places(seconds, 1),
            pick_case: run.pick_case.map(|c| c.word().to_owned()),
            ear_db: py::get_path(&cfg, "scoring.ear_db").cloned().unwrap_or_default(),
            settings: cfg,
        })
    }
}

// ---------------------------------------------------------------- Manual: an EQ file, pasted text, a profile

/// The sample rate EQ text is read at: the settings', else 48 kHz (eqtext.FS) when none were sent.
fn rate_for(s: &Studio, sent: Option<&Value>) -> Result<f64, CmdError> {
    match sent {
        Some(v @ Value::Dict(_)) => Ok(crate::eq::site_of(&s.cfg_from(Some(v))?).sample_rate),
        _ => Ok(eqtext::FS),
    }
}

/// An EQ read: a pre-amp too large for any number (a hand-made "Preamp: 1e400 dB") is named in what was left out
/// rather than sent as nothing.
fn readable(mut eq: eqtext::EqText) -> eqtext::EqText {
    if eq.preamp.is_some_and(|p| !p.is_finite()) {
        eq.preamp = None;
        eq.left_out.push("a Preamp line too large to use".to_owned());
    }
    eq
}

/// An EQ file's or pasted text's EQ, read as Equalizer APO plays it at the settings' sample rate (/api/filters/read):
/// what it can't hold is named in left_out, never an error.
pub fn eq_read_filters(s: &Studio, a: ReadArgs) -> Result<eqtext::EqText, CmdError> {
    let text = match a.path.as_ref().and_then(Value::as_str).filter(|p| !p.is_empty()) {
        Some(p) => base::files::read_limited(Path::new(p), base::files::TEXT_LIMIT).map_err(|e| {
            let said = if args::on(a.listen.as_ref()) { "Couldn't read file" } else { "Couldn't read the file" };
            words(format!("{said}: {}", base::words::os_words(&e, base::words::Call::Open, Path::new(p))))
        })?,
        None => args::text(a.text.as_ref(), "text")?,
    };
    Ok(readable(eqtext::read(&text, rate_for(s, a.settings.as_ref())?)))
}

/// A device's profile as an EQ by hand (none: the profile has no record, and nothing happens).
pub fn eq_read_profile(s: &Studio, a: ProfileArgs) -> Result<Option<ProfileEq>, CmdError> {
    let id = args::text(a.id.as_ref(), "id")?;
    let Some((name, path)) = s.profile_files().and_then(|p| p.profile_file(&id)) else { return Ok(None) };
    let text = base::files::read(&path).map_err(|e| {
        words(format!("Couldn't read the profile file: {}", base::words::os_words(&e, base::words::Call::Open, &path)))
    })?;
    let eq = readable(eqtext::read(&text, rate_for(s, a.settings.as_ref())?));
    Ok(Some(ProfileEq { name, eq }))
}

// ---------------------------------------------------------------- the settings boxes (eqset::forms)

struct FormAsk {
    pairs: &'static [Pair],
    steps: &'static [(&'static str, py::Num)],
    path: String,
    text: String,
    values: Value,
}

fn form_ask(a: &FormArgs) -> Result<FormAsk, CmdError> {
    let form: Form =
        a.form.as_ref().and_then(|f| pyjson::from_value(f.clone()).ok()).ok_or_else(|| words("Missing form"))?;
    let (pairs, steps): (&'static [Pair], &'static [(&str, py::Num)]) = match form {
        Form::Settings => (LIMIT_PAIRS, forms::KEY_STEPS),
        Form::Adjust => (LIMIT_PAIRS, forms::ADJUST_STEPS),
        Form::Tone => (forms::TONE_PAIRS, &[]),
        Form::Editor | Form::Tracer => (&[], &[]),
    };
    Ok(FormAsk {
        pairs,
        steps,
        path: args::text(a.path.as_ref(), "path")?,
        text: args::text(a.text.as_ref(), "text")?,
        values: a.settings.clone().filter(|v| matches!(v, Value::Dict(_))).unwrap_or_default(),
    })
}

fn kind_of(a: &FormArgs) -> Result<BoxKind, CmdError> {
    a.kind.as_ref().and_then(|k| pyjson::from_value(k.clone()).ok()).ok_or_else(|| words("Missing kind"))
}

/// A box's text checked as you type: red with the reason, or the value used.
pub fn form_typed(s: &Studio, a: FormArgs) -> Result<Typed, CmdError> {
    let ask = form_ask(&a)?;
    let kind = kind_of(&a)?;
    let table = s.rules.box_limits();
    let limits = Limits { table: &table, pairs: ask.pairs };
    Ok(forms::typed(&limits, &ask.path, kind, &ask.text, &ask.values))
}

/// Leaving a box: a value past a limit moved to the limit ("Adjusted to X (allowed: …)"); an emptied box shows the
/// value in use.
pub fn form_left(s: &Studio, a: FormArgs) -> Result<LeftAnswer, CmdError> {
    let ask = form_ask(&a)?;
    let kind = kind_of(&a)?;
    let table = s.rules.box_limits();
    let limits = Limits { table: &table, pairs: ask.pairs };
    let left = forms::left(&limits, &ask.path, kind, &ask.text, &ask.values);
    Ok(LeftAnswer {
        value: left.value.unwrap_or_default(),
        show: left.show.map(|v| forms::shown(kind, &v)),
        say: left.say,
    })
}

/// A number box stepped by ↑ ↓ or the wheel, within its limits and its pair (a box with no step: nothing).
pub fn form_step(s: &Studio, a: FormArgs) -> Result<StepAnswer, CmdError> {
    let ask = form_ask(&a)?;
    let n: i64 = if a.n.as_ref().and_then(py::as_f64).is_some_and(|n| n < 0.0) { -1 } else { 1 };
    let Some(step) = ask.steps.iter().find(|(p, _)| *p == ask.path).map(|(_, st)| *st) else {
        return Ok(StepAnswer::Nothing);
    };
    let table = s.rules.box_limits();
    let limits = Limits { table: &table, pairs: ask.pairs };
    Ok(match forms::step(&limits, &ask.path, &ask.text, n, step, &ask.values) {
        forms::Stepped::Nothing => StepAnswer::Nothing,
        forms::Stepped::ShowInUse { value } => StepAnswer::ShowInUse { text: forms::shown(BoxKind::Num, &value) },
        forms::Stepped::Use { text, value } => StepAnswer::Use { text, value },
    })
}
