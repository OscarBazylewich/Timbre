//! A run: which parts (every part, or the chooser's), each program started in a job of its own with its time limit,
//! at most `jobs` at once, each part's lines said as it ends, then the end of the run. The test programs are known
//! once the build ends; in a full run a crate's slow tests run after its other tests, by their names. A run of the bench
//! tests (--bench) lists each test program's tests first, then runs its bench tests alone, by their names.
//!
//! What needs the PC to itself runs last, one step after the other with nothing beside it: each crate's test program
//! named `speed` (it measures how long something takes), the page's speed tests, and the e2e tests. Beside the tracer's and the fits' tests the
//! e2e tests' web view was seen to end up to 18 s late: some of its threads have a low priority, and Windows gives them
//! no time while every processor is busy (measured 2026-12-21). The test build that they start is built before, beside
//! the other parts.

use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use base::files;
use base::places::{Env, Facts, Places};

use crate::changes;
use crate::chooser::{self, BUILD, CLIPPY, E2E, FMT, LAYOUT, PAGE_PARTS, PAGE_SPEED};
use crate::cli::{self, Options};
use crate::download_all;
use crate::installer;
use crate::licenses;
use crate::page::{self, NotReady};
use crate::procs;
use crate::report::{self, CheckLog, End, LeftOut, PartResult, shown};
use crate::rust::{self, Ended};
use crate::workspace::{Page, Workspace};

/// The program's whole run from its arguments (without its name): the exit code.
pub fn main_with(args: &[String]) -> i32 {
    if args.first().is_some_and(|a| a == cli::INSTALLER) {
        return installer::main_with(&args[1..]);
    }
    if args.first().is_some_and(|a| a == cli::DOWNLOAD_ALL) {
        return download_all::main_with(&args[1..]);
    }
    if args.first().is_some_and(|a| a == cli::LICENSES) {
        return licenses::main_with(&args[1..]);
    }
    let options = match cli::parse(args) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("check: {e} (check --help lists the options)");
            return 2;
        }
    };
    if options.help {
        println!("{}", cli::USAGE);
        return 0;
    }
    run(&options)
}

/// The project this runner was built from (rust\check's folder, two up).
pub fn own_project() -> PathBuf {
    base::guard::long_path(&Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(".."))
}

/// The folder for temporary files, as the app's places find it (TMPDIR, TEMP, TMP).
pub fn temp_folder() -> PathBuf {
    let env = Env::from_process();
    let facts = Facts {
        env: &env,
        program: "",
        installed: false,
        test_build: false,
        chosen: None,
        documents: None,
        beside: &|_| false,
        old_name: false,
    };
    Places::work_out(&facts).temp
}

/// How many parts run at once: --jobs, else AUTOEQSTUDIO_TEST_JOBS, else half the processors (1 to 8: GitHub's
/// machine has 4, so 2 there; each test program also runs its tests side by side). One for the bench tests: a
/// measurement has the PC to itself.
pub fn jobs_for(o: &Options, cpus: usize) -> usize {
    if o.bench {
        return 1;
    }
    o.jobs
        .or_else(|| std::env::var("AUTOEQSTUDIO_TEST_JOBS").ok().and_then(|v| v.trim().parse::<usize>().ok()))
        .filter(|n| *n >= 1)
        .unwrap_or((cpus / 2).clamp(1, 8))
}

/// The settings each test program and page script gets, unless they are set already (`given`: a busy PC, or
/// several runs at once, sets its own): its test threads, the size of the thread pools its tests make, how many workers
/// Vitest starts, and how much longer timed checks may take with parts side by side.
///
/// Vitest's workers: a quarter of the processors, 2 to 8. Its own choice is every processor but one, whatever runs
/// beside it: with the tracer's and the fits' tests beside them the first page test of a file then took 16 s, not 1.2 s,
/// and ran out of time. On 32 processors, alone, 8 workers take 23 s for the page's tests (31 take 20 s) and 123 s for
/// the layout tests (31 take 152 s; measured 2026-12-22).
pub fn shared_settings(
    jobs: usize,
    cpus: usize,
    given: &dyn Fn(&str) -> Option<String>,
) -> Vec<(&'static str, String)> {
    let set = |k: &str| given(k).is_some_and(|v| !v.trim().is_empty());
    let mut out = Vec::new();
    if !set("RUST_TEST_THREADS") {
        out.push(("RUST_TEST_THREADS", (cpus / jobs).max(2).to_string()));
    }
    if !set("AUTOEQSTUDIO_MAX_WORKERS") {
        out.push(("AUTOEQSTUDIO_MAX_WORKERS", (cpus / (2 * jobs)).clamp(1, 4).to_string()));
    }
    if !set("VITEST_MAX_WORKERS") {
        out.push(("VITEST_MAX_WORKERS", (cpus / 4).clamp(2, 8).to_string()));
    }
    if jobs > 1 && !set("AUTOEQSTUDIO_TIME_FACTOR") {
        out.push(("AUTOEQSTUDIO_TIME_FACTOR", "2".to_owned()));
    }
    out
}

/// The settings each bench test program gets, unless they are set already: one test at a time, every processor a
/// worker of its thread pools.
pub fn bench_settings(cpus: usize, given: &dyn Fn(&str) -> Option<String>) -> Vec<(&'static str, String)> {
    let set = |k: &str| given(k).is_some_and(|v| !v.trim().is_empty());
    let mut out = Vec::new();
    if !set("RUST_TEST_THREADS") {
        out.push(("RUST_TEST_THREADS", "1".to_owned()));
    }
    if !set("AUTOEQSTUDIO_MAX_WORKERS") {
        out.push(("AUTOEQSTUDIO_MAX_WORKERS", cpus.max(1).to_string()));
    }
    out
}

/// The test programs of this name (tests\speed.rs) have the PC to themselves.
const SPEED: &str = "speed";
/// The crates whose tests take the longest (about 62 s and 40 s, the next one 15 s: measured 2026-12-21): started
/// first, so that a run doesn't end with one of them alone.
const LONGEST: [&str; 2] = ["tracer", "fit"];

/// What a step runs.
#[derive(Clone, Debug)]
enum Kind {
    Fmt,
    /// The tests of these crates built (None: every crate's).
    Build(Option<Vec<String>>),
    Clippy,
    /// A crate's test program (the step's part is the crate); `only`: only these of its ignored tests (its slow ones,
    /// or its bench ones), by name.
    Tests {
        exe: PathBuf,
        only: Option<Vec<String>>,
    },
    /// A crate's test program asked for its list of tests (--bench: which of them are bench tests).
    List {
        exe: PathBuf,
    },
    /// A crate's test program with its own main (harness = false), named `target` in its Cargo.toml.
    OwnMain {
        exe: PathBuf,
        target: String,
    },
    /// A crate's doc examples (the step's part is the crate).
    Doc,
    /// The test build that the e2e tests start, built by their own script.
    E2eBuild,
    /// One of the page's parts, through its script.
    Page,
}

#[derive(Clone, Debug)]
struct Step {
    part: String,
    /// The name of its logs: <name>.txt (its output), <name>.err.txt, <name>.jsonl (its tests' check log),
    /// <name>.json (Vitest's report).
    name: String,
    kind: Kind,
    /// It runs with nothing beside it, once every other step has ended.
    alone: bool,
}

impl Step {
    fn new(part: &str, name: &str, kind: Kind) -> Step {
        Step { part: part.to_owned(), name: name.to_owned(), kind, alone: false }
    }

    fn alone(self, alone: bool) -> Step {
        Step { alone, ..self }
    }
}

struct Running {
    step: Step,
    started: procs::Started,
    began: Instant,
    timed_out: bool,
}

/// One run's state.
struct Run<'a> {
    o: &'a Options,
    root: PathBuf,
    out: PathBuf,
    ws: Workspace,
    page: Page,
    jobs: usize,
    limit: Duration,
    settings: Vec<(&'static str, String)>,
    queue: VecDeque<Step>,
    /// The steps that run alone, after those of `queue`.
    alone: VecDeque<Step>,
    /// The parts whose steps haven't all ended, and how many are left.
    pending: BTreeMap<String, usize>,
    results: BTreeMap<String, PartResult>,
    began: BTreeMap<String, Instant>,
    /// When a part's last step so far ended.
    rests: BTreeMap<String, Instant>,
    /// The crates whose tests this run runs, once the build ends.
    crates: Vec<String>,
    /// Plan::page_since.
    page_since: Option<String>,
    clippy_after_build: bool,
    /// Every line said (for GitHub's summary page).
    said: Vec<String>,
}

impl Run<'_> {
    fn say(&mut self, line: &str) {
        println!("{line}");
        self.said.push(line.to_owned());
    }

    fn push(&mut self, step: Step) {
        if step.alone { self.alone.push_back(step) } else { self.queue.push_back(step) }
    }

    /// The step to start now, beside these (None: none for now).
    fn next(&mut self, running: &[Running]) -> Option<Step> {
        if running.len() >= self.jobs || running.iter().any(|r| r.step.alone) {
            return None;
        }
        self.queue.pop_front().or_else(|| if running.is_empty() { self.alone.pop_front() } else { None })
    }

    fn file(&self, name: &str, ext: &str) -> PathBuf {
        self.out.join(format!("{name}.{ext}"))
    }

    /// A crate's folder, where its test programs run (as cargo test runs them).
    fn crate_dir(&self, krate: &str) -> PathBuf {
        self.ws.get(krate).map_or_else(|| self.root.join("rust"), |c| c.dir.clone())
    }

    /// A step's program (its output still to be given its files).
    fn command(&self, step: &Step) -> Command {
        let mut c = match &step.kind {
            Kind::Fmt => rust::fmt_command(&self.root),
            Kind::Build(crates) => rust::build_command(&self.root, crates.as_deref()),
            Kind::Clippy => rust::clippy_command(&self.root),
            Kind::Tests { exe, only } => {
                rust::test_command(exe, &self.crate_dir(&step.part), &step.part, only.as_deref())
            }
            Kind::List { exe } => rust::list_command(exe, &self.crate_dir(&step.part), &step.part),
            Kind::OwnMain { exe, .. } => rust::own_main_command(exe, &self.crate_dir(&step.part), &step.part),
            Kind::Doc => rust::doc_command(&self.root, &step.part),
            Kind::E2eBuild => page::e2e_build_command(&self.page),
            Kind::Page => {
                let extra = page::extra_args(&step.part, &self.file(&step.name, "json"), self.page_since.as_deref());
                page::npm_command(&self.page, &step.part, &extra)
            }
        };
        if matches!(step.kind, Kind::Tests { .. } | Kind::OwnMain { .. } | Kind::Doc | Kind::Page) {
            c.env("AUTOEQSTUDIO_CHECK_LOG", self.file(&step.name, "jsonl")).env("AUTOEQSTUDIO_TEST_OUT", &self.out);
            // (the steps that run alone too: another run on this PC can still be beside them)
            for (k, v) in &self.settings {
                c.env(k, v);
            }
        }
        c
    }

    /// A step started; one that can't be started ends at once with a FAIL line.
    fn start(&mut self, step: Step) -> Option<Running> {
        let outputs = ["txt", "err.txt", "jsonl", "json"].map(|ext| self.file(&step.name, ext));
        // (logs are added to, line by line: an older run's in --out would mix in)
        for f in outputs.iter().filter(|f| f.exists()) {
            let _ = files::remove_file(f);
        }
        let now = Instant::now();
        let began = self.began.entry(step.part.clone()).or_insert(now);
        // (its wait for the PC to be free isn't time that the part took)
        if step.alone
            && let Some(rests) = self.rests.get(&step.part)
        {
            *began += now - *rests;
        }
        let started = files::open_append(&outputs[0]).and_then(|stdout| {
            // (a program with its own main says a failure, its panic among them, on either: both go to <name>.txt,
            // which its FAIL line names)
            let stderr = match step.kind {
                Kind::OwnMain { .. } => stdout.try_clone()?,
                _ => files::open_append(&outputs[1])?,
            };
            let mut c = self.command(&step);
            c.stdout(Stdio::from(stdout)).stderr(Stdio::from(stderr));
            procs::start(&mut c)
        });
        match started {
            Ok(started) => Some(Running { step, started, began: Instant::now(), timed_out: false }),
            Err(e) => {
                let program = match step.kind {
                    Kind::Tests { .. } | Kind::List { .. } | Kind::OwnMain { .. } => "its test program",
                    Kind::Page => "npm (Node 26, from nodejs.org)",
                    Kind::E2eBuild => "node (Node 26, from nodejs.org)",
                    _ => "cargo (Rust, from rustup.rs)",
                };
                let why = format!("{program} couldn't be started ({e})");
                if let Kind::Build(_) = &step.kind {
                    self.build_ended(&Ended::default(), "", "", Some(&why));
                } else {
                    self.ended_step(&step.part, PartResult::failed(&step.part, &why));
                }
                None
            }
        }
    }

    /// A step of a part ended with this piece of the part's result; the part's lines are said when its last step
    /// ends.
    fn ended_step(&mut self, part: &str, piece: PartResult) {
        self.results.entry(part.to_owned()).or_insert_with(|| PartResult::new(part)).absorb(piece);
        self.rests.insert(part.to_owned(), Instant::now());
        let left = self.pending.get_mut(part).map(|n| {
            *n = n.saturating_sub(1);
            *n
        });
        if left == Some(0) {
            self.part_ended(part);
        }
    }

    fn part_ended(&mut self, part: &str) {
        let seconds = self.began.get(part).map_or(0.0, |b| b.elapsed().as_secs_f64());
        let is_crate = self.ws.get(part).is_some();
        let r = self.results.entry(part.to_owned()).or_insert_with(|| PartResult::new(part));
        r.seconds = seconds;
        if is_crate && r.tests == 0 && r.fails.is_empty() && r.skipped.is_none() && r.nothing.is_none() {
            let why = if self.o.bench {
                "it has no bench tests"
            } else if r.left_out > 0 {
                "every test here is slow, and --quick leaves those out"
            } else if r.bench_left_out > 0 {
                "every test here is a bench test, which only --bench runs"
            } else {
                "it has no tests"
            };
            r.nothing = Some(why.to_owned());
        }
        let lines = r.lines(self.o.all);
        for line in lines {
            self.say(&line);
        }
    }

    fn finish(&mut self, mut r: Running, code: Option<i32>) {
        let seconds = r.began.elapsed().as_secs_f64();
        // (a process that is just ending still counts for a moment: what still runs once the count has stayed the
        // same for half a second, or after 2 seconds, was left running)
        let mut left_running = 0;
        if let Some(job) = &r.started.job {
            let deadline = Instant::now() + Duration::from_secs(2);
            let mut same_since = Instant::now();
            left_running = job.active();
            while left_running > 0 && Instant::now() < deadline && same_since.elapsed() < Duration::from_millis(500) {
                std::thread::sleep(Duration::from_millis(20));
                let now = job.active();
                if now != left_running {
                    left_running = now;
                    same_since = Instant::now();
                }
            }
        }
        // (closing the job ends whatever its program left running)
        drop(r.started.job.take());
        let ended = Ended {
            code,
            timed_out: r.timed_out.then_some(self.limit.as_secs_f64()),
            left_running,
            output: shown(&self.file(&r.step.name, "txt"), &self.root),
        };
        let read = |ext: &str| {
            String::from_utf8_lossy(&std::fs::read(self.file(&r.step.name, ext)).unwrap_or_default()).into_owned()
        };
        let (stdout, stderr) = (read("txt"), read("err.txt"));
        let part = r.step.part.clone();
        let mut piece = match &r.step.kind {
            Kind::Build(_) => {
                self.build_ended(&ended, &stdout, &stderr, None);
                return;
            }
            Kind::Fmt => rust::fmt_result(code, &stdout, &stderr, &self.root),
            Kind::Clippy => rust::clippy_result(code, &rust::read_cargo(&stdout, &self.ws, &self.root), &stderr),
            Kind::Tests { exe, only } => {
                let run = rust::read_test_run(&stdout);
                let log = report::check_log_file(&self.file(&r.step.name, "jsonl"));
                let slow_tests = run.slow();
                if only.is_none() && !self.o.quick && !slow_tests.is_empty() && ended.timed_out.is_none() {
                    *self.pending.entry(part.clone()).or_default() += 1;
                    let kind = Kind::Tests { exe: exe.clone(), only: Some(slow_tests) };
                    let step = Step::new(&part, &format!("{}.slow", r.step.name), kind).alone(r.step.alone);
                    // (before the programs that wait: the slow tests take longer than most of them)
                    if step.alone { self.alone.push_front(step) } else { self.queue.push_front(step) }
                }
                rust::tests_result(&part, &run, &log, &ended, self.o.quick)
            }
            Kind::List { exe } => {
                let bench = rust::listed_bench(&stdout);
                let mut piece = PartResult::new(&part);
                if code != Some(0) {
                    piece.fail(&format!(
                        "its test program couldn't list its tests (exit code {}; see {})",
                        report::exit_code_text(code),
                        ended.output
                    ));
                } else if !bench.is_empty() {
                    *self.pending.entry(part.clone()).or_default() += 1;
                    let kind = Kind::Tests { exe: exe.clone(), only: Some(bench) };
                    self.push(Step::new(&part, &format!("{}.bench", r.step.name), kind));
                }
                piece
            }
            Kind::OwnMain { target, .. } => {
                let log = report::check_log_file(&self.file(&r.step.name, "jsonl"));
                rust::own_main_result(&part, target, &log, &ended, &stdout, seconds)
            }
            Kind::Doc => {
                let mut piece =
                    rust::tests_result(&part, &rust::read_doc_run(&stdout), &CheckLog::default(), &ended, false);
                // (cargo's plain output gives no example's time)
                piece.times.clear();
                piece
            }
            Kind::E2eBuild => {
                let mut piece = PartResult::new(&part);
                if code == Some(0) {
                    *self.pending.entry(part.clone()).or_default() += 1;
                    self.push(Step::new(&part, &part, Kind::Page).alone(true));
                } else {
                    piece.fail(&format!(
                        "the test build that the e2e tests start didn't build (exit code {}); see {}",
                        report::exit_code_text(code),
                        ended.output
                    ));
                }
                piece
            }
            Kind::Page => self.page_ended(&r.step, code, &stdout, &ended),
        };
        if !matches!(r.step.kind, Kind::Tests { .. } | Kind::OwnMain { .. } | Kind::Doc) {
            process_lines(&mut piece, &ended);
        }
        if let Some(e) = r.started.job_error.take() {
            piece.notes.push(format!(
                "note {part}: its program couldn't be put in a job object of its own ({e}): anything it started \
                 could have been left running"
            ));
        }
        self.ended_step(&part, piece);
    }

    fn page_ended(&self, step: &Step, code: Option<i32>, stdout: &str, ended: &Ended) -> PartResult {
        let log = report::check_log_file(&self.file(&step.name, "jsonl"));
        match step.part.as_str() {
            chooser::SVELTE_CHECK => page::svelte_check_result(code, stdout, &self.page.dir, &self.root, &ended.output),
            E2E => page::e2e_result(code, &log, &ended.output),
            part => {
                let json = std::fs::read(self.file(&step.name, "json"))
                    .ok()
                    .and_then(|raw| serde_json::from_slice::<serde_json::Value>(&raw).ok());
                let changed = self.page_since.is_some();
                page::vitest_result(part, code, json.as_ref(), &log, changed, &self.page.dir, &ended.output)
            }
        }
    }

    /// The build ended (or couldn't start: `why`): its own lines, then the test programs of the run's crates queued,
    /// and clippy, which waited for it (both take cargo's lock on the build folder).
    fn build_ended(&mut self, ended: &Ended, stdout: &str, stderr: &str, why: Option<&str>) {
        let said = rust::read_cargo(stdout, &self.ws, &self.root);
        let built = if self.crates.is_empty() { self.ws.crates.len() } else { self.crates.len() };
        let mut result = match why {
            Some(why) => PartResult::failed(BUILD, why),
            None => rust::build_result(ended.code, &said, stderr, built),
        };
        process_lines(&mut result, ended);
        let failed = !result.fails.is_empty();
        self.ended_step(BUILD, result);
        let mut crates = self.crates.clone();
        crates.sort_by_key(|k| LONGEST.iter().position(|l| l == k).unwrap_or(LONGEST.len()));
        for krate in crates {
            let manifest = files::read(&self.crate_dir(&krate).join("Cargo.toml")).unwrap_or_default();
            let own_main = rust::own_main_targets(&manifest, &krate);
            let programs: Vec<(String, String, PathBuf)> = said.programs.get(&krate).cloned().unwrap_or_default();
            // (a test program with its own main has no test runner to mark a test as a bench test)
            let programs: Vec<_> = programs
                .into_iter()
                .map(|(target, kind, exe)| {
                    let mine = own_main.iter().any(|(k, t)| k == rust::table_kind(&kind) && *t == target);
                    (target, kind, exe, mine)
                })
                .filter(|(.., mine)| !(self.o.bench && *mine))
                .collect();
            *self.pending.entry(krate.clone()).or_default() += programs.len();
            for (target, kind, exe, mine) in programs {
                let name = format!("{krate}.{target}.{kind}");
                let alone = kind == "test" && target == SPEED;
                let kind = if mine {
                    Kind::OwnMain { exe, target }
                } else if self.o.bench {
                    Kind::List { exe }
                } else {
                    Kind::Tests { exe, only: None }
                };
                self.push(Step::new(&krate, &name, kind).alone(alone));
            }
            // (a library's doc examples, run as cargo test runs them; none is a bench test)
            if !self.o.bench && self.ws.get(&krate).is_some_and(|c| c.lib && rust::has_doc_examples(&c.dir.join("src")))
            {
                *self.pending.entry(krate.clone()).or_default() += 1;
                self.push(Step::new(&krate, &format!("{krate}.doc"), Kind::Doc));
            }
            // (a crate with a compiler error in its folder, or none of its test programs built)
            let folder = self.ws.get(&krate).map(|c| format!("{}\\", c.rel.replace('/', "\\").to_lowercase()));
            let its_error = said.messages.iter().any(|(level, text)| {
                level == "error" && folder.as_ref().is_some_and(|f| text.to_lowercase().starts_with(f))
            });
            let mut placeholder = PartResult::new(&krate);
            if failed && (its_error || !said.programs.contains_key(&krate)) {
                placeholder.fail("its tests didn't build (see the build's FAIL lines)");
            }
            self.ended_step(&krate, placeholder);
        }
        if self.clippy_after_build {
            self.push(Step::new(CLIPPY, CLIPPY, Kind::Clippy));
        }
    }
}

/// A program's own lines (not a test program's: tests_result says those): past --timeout, and processes it left
/// running.
fn process_lines(piece: &mut PartResult, ended: &Ended) {
    if let Some(limit) = ended.timed_out {
        piece.fail(&format!(
            "still running after {} (--timeout), so it was ended with everything it started; see {}",
            report::duration(limit),
            ended.output
        ));
    }
    if ended.left_running > 0 {
        let were = if ended.left_running == 1 { "was" } else { "were" };
        piece.notes.push(format!(
            "note {}: {} it started {were} still running when it ended (ended now, with the part's job object)",
            piece.part,
            report::plural(ended.left_running as usize, "process")
        ));
    }
}

/// What a run runs: the parts, in their order; what --quick left out; whether it is a full run.
struct Plan {
    parts: Vec<String>,
    left_out: LeftOut,
    full: bool,
    /// The reference the page's tests run against (Vitest's --changed): a --since run that chose them for the
    /// page's own files only; None when they run whole.
    page_since: Option<String>,
}

/// A whole run with these options: the exit code.
pub fn run(o: &Options) -> i32 {
    let root = match &o.root {
        Some(r) => base::guard::long_path(r),
        None => own_project(),
    };
    if !root.join("rust").join("Cargo.toml").is_file() {
        eprintln!("check: {} isn't a project folder (no rust\\Cargo.toml in it)", root.display());
        return 2;
    }
    if let Some(out) = &o.out
        && let Some(why) = out_refused(out, &root)
    {
        eprintln!("check: {why}");
        return 2;
    }
    let (ws, ws_error) = match Workspace::read(&root) {
        Ok(ws) => (ws, None),
        Err(e) => (Workspace::default(), Some(e)),
    };
    let page = Page::read(&root);
    let every = chooser::all_parts(&ws);
    if let Some(name) = o.only.iter().find(|n| !every.contains(n)) {
        if let Some(e) = &ws_error {
            eprintln!("check: the workspace's crates couldn't be read, so no part named {name} is known: {e}");
            return 1;
        }
        eprintln!("check: no part named {name} (the parts: {})", every.join(", "));
        return 2;
    }
    let mut chosen = every.clone();
    let mut page_since = None;
    let mut described = None;
    if let Some(reference) = &o.since {
        let changes = match changes::since(&root, reference) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("check: {e}");
                return 2;
            }
        };
        if changes.files.is_empty() {
            println!("Nothing changed since {reference}: no tests to run.");
            return 0;
        }
        let choice = chooser::choose(&changes, &ws);
        chosen = choice.chosen(&ws);
        if choice.everything.is_empty() && !choice.whole_page {
            page_since = Some(reference.clone());
        }
        described = Some((choice, reference));
    }
    if !o.only.is_empty() {
        chosen.retain(|p| o.only.contains(p));
    }
    if o.bench {
        // (the bench tests are the crates' tests: no layout, no clippy, nothing of the page)
        chosen.retain(|p| p == BUILD || ws.get(p).is_some());
    }
    // (a crate's tests need its build)
    if chosen.iter().any(|p| ws.get(p).is_some()) && !chosen.iter().any(|p| p == BUILD) {
        let at = chosen.iter().position(|p| p != FMT).unwrap_or(chosen.len());
        chosen.insert(at, BUILD.to_owned());
    }
    let mut left_out = LeftOut::default();
    if o.quick {
        let would_run = |part: &str| chosen.iter().any(|p| p == part) && page::not_ready(&page, part).is_none();
        left_out.layout = would_run(LAYOUT) || would_run(PAGE_SPEED);
        left_out.e2e = would_run(E2E);
        chosen.retain(|p| p != LAYOUT && p != PAGE_SPEED && p != E2E);
    }
    // (said once the options have had their say: the parts counted are the ones that run)
    if let Some((choice, reference)) = &described {
        for line in chooser::describe_run(choice, &ws, reference, &chosen) {
            println!("{line}");
        }
    }
    let full = o.since.is_none() && o.only.is_empty() && !o.bench;
    let plan = Plan { parts: chosen, left_out, full, page_since };
    if o.list {
        if o.since.is_none() {
            let parts = if plan.parts.is_empty() { "none".to_owned() } else { plan.parts.join(", ") };
            println!("Parts to run: {parts}");
        }
        return 0;
    }
    if plan.parts.is_empty() {
        println!("Nothing to run.");
        return 0;
    }
    if own_build_would_be_replaced(&plan.parts) {
        eprintln!(
            "check: run it with --release (cargo run -p check --release): building the check crate's own tests \
             would replace this program, {}",
            std::env::current_exe().map(|e| e.display().to_string()).unwrap_or_default()
        );
        return 2;
    }
    execute(o, root, ws, ws_error, page, plan)
}

/// Whether a build of the check crate's own tests would replace the program that runs now: a runner built without
/// --release is target\debug\check.exe, where the test build puts check.exe too (Windows refuses to replace a
/// running program).
fn own_build_would_be_replaced(parts: &[String]) -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    let in_debug = exe.parent().and_then(Path::file_name).is_some_and(|d| d.eq_ignore_ascii_case("debug"));
    let named_check = exe.file_stem().is_some_and(|s| s.eq_ignore_ascii_case("check"));
    in_debug && named_check && parts.iter().any(|p| p == "check")
}

/// Why the logs can't go in --out's folder (None: they can): inside the project's rust folder, where cargo takes each
/// folder for a crate (members = ["*"]) and stops every command of the workspace on one that isn't. A relative --out
/// is read from the current folder, as 1.7.17's runner read it.
pub fn out_refused(out: &Path, root: &Path) -> Option<String> {
    let full = base::guard::long_path(out);
    files::inside(&full, &root.join("rust")).then(|| {
        format!(
            "--out can't be inside the rust folder ({}): cargo takes each folder there for a crate, and stops every \
             command of the workspace on one that isn't; give a folder outside it, e.g. --out ..\\test-output",
            full.display()
        )
    })
}

/// The logs' folder: --out, else a new one in TEMP.
fn logs_folder(o: &Options) -> PathBuf {
    if let Some(dir) = &o.out {
        return std::path::absolute(dir).unwrap_or_else(|_| dir.clone());
    }
    // (spelled the long way: TEMP is often written short, C:\Users\LONGNA~1\…)
    let temp = base::guard::long_path(&temp_folder());
    let pid = std::process::id();
    (0..)
        .map(|n| temp.join(if n == 0 { format!("aeq-check-{pid}") } else { format!("aeq-check-{pid}-{n}") }))
        .find(|candidate| !candidate.exists())
        .unwrap_or_else(|| temp.join(format!("aeq-check-{pid}")))
}

fn execute(o: &Options, root: PathBuf, ws: Workspace, ws_error: Option<String>, page: Page, plan: Plan) -> i32 {
    let began = Instant::now();
    let temporary = o.out.is_none();
    let out = logs_folder(o);
    if let Err(e) = files::make_folder(&out) {
        eprintln!("check: the logs' folder {} couldn't be made ({e})", out.display());
        return 1;
    }
    let cpus = std::thread::available_parallelism().map_or(1, |n| n.get());
    let jobs = jobs_for(o, cpus);
    let given = |k: &str| std::env::var(k).ok();
    let settings = if o.bench { bench_settings(cpus, &given) } else { shared_settings(jobs, cpus, &given) };
    let mut run = Run {
        o,
        root,
        out,
        ws,
        page,
        jobs,
        limit: o.limit(),
        settings,
        queue: VecDeque::new(),
        alone: VecDeque::new(),
        pending: plan.parts.iter().map(|p| (p.clone(), 1)).collect(),
        results: BTreeMap::new(),
        began: BTreeMap::new(),
        rests: BTreeMap::new(),
        crates: Vec::new(),
        page_since: plan.page_since.clone(),
        clippy_after_build: false,
        said: Vec::new(),
    };
    let parts = report::plural(plan.parts.len(), "part");
    let first = if o.bench {
        // (what each bench test program gets: the runner's settings, or the ones set already)
        let setting =
            |k: &str| run.settings.iter().find(|(name, _)| *name == k).map(|(_, v)| v.clone()).or_else(|| given(k));
        let threads = setting("RUST_TEST_THREADS").and_then(|t| t.trim().parse::<usize>().ok()).unwrap_or(1);
        let workers = setting("AUTOEQSTUDIO_MAX_WORKERS").unwrap_or_default();
        let limit = match o.timeout_minutes {
            Some(minutes) => format!("a time limit of {}", report::duration(minutes * 60.0)),
            None => "no time limit".to_owned(),
        };
        format!(
            "Running the bench tests: {parts}, one program and {} at a time with {workers} workers, {limit} (each \
             part's log: {})",
            report::plural(threads, "test"),
            run.out.display()
        )
    } else {
        format!("Running the checks: {parts}, {jobs} at a time (each part's log: {})", run.out.display())
    };
    run.say(&first);

    // (each part's first step queued, the build first: the tests wait for it; a part that can't run ends at once)
    let has = |part: &str| plan.parts.iter().any(|p| p == part);
    run.crates = plan.parts.iter().filter(|p| run.ws.get(p).is_some()).cloned().collect();
    if let Some(e) = &ws_error {
        // (one FAIL line for the workspace that cargo couldn't read; the other Rust parts say they need it)
        let rust_parts: Vec<&String> = plan.parts.iter().filter(|p| !PAGE_PARTS.contains(&p.as_str())).collect();
        for (i, part) in rust_parts.into_iter().enumerate() {
            let piece = if i == 0 {
                PartResult::failed(part, e)
            } else {
                PartResult::skipped(part, "needs the workspace's crates (see the FAIL line above)")
            };
            run.ended_step(part, piece);
        }
    } else {
        if has(BUILD) {
            // (cargo builds every crate's tests when it is given none; only the run's crates' tests then run)
            let every_crate = run.crates.is_empty() || run.crates.len() == run.ws.crates.len();
            let build_crates = (!every_crate).then(|| run.crates.clone());
            run.push(Step::new(BUILD, BUILD, Kind::Build(build_crates)));
        }
        if has(CLIPPY) {
            if has(BUILD) {
                run.clippy_after_build = true;
            } else {
                run.push(Step::new(CLIPPY, CLIPPY, Kind::Clippy));
            }
        }
    }
    let mut page_failed = false;
    for part in plan.parts.iter().filter(|p| PAGE_PARTS.contains(&p.as_str())) {
        match page::not_ready(&run.page, part) {
            Some(NotReady::Skip(why)) => run.ended_step(part, PartResult::skipped(part, &why)),
            // (one FAIL line for what every page part lacks; the others say they wait for it)
            Some(NotReady::Fail(why)) if !page_failed => {
                page_failed = true;
                run.ended_step(part, PartResult::failed(part, &why));
            }
            Some(NotReady::Fail(_)) => {
                run.ended_step(part, PartResult::skipped(part, "needs the page's packages (see the FAIL line above)"));
            }
            // (the e2e tests come after their test build, alone)
            None if part == E2E && page::has_e2e_build(&run.page) => {
                run.push(Step::new(part, "e2e.build", Kind::E2eBuild));
            }
            None => run.push(Step::new(part, part, Kind::Page).alone(part == E2E || part == PAGE_SPEED)),
        }
    }
    if ws_error.is_none() && has(FMT) {
        run.push(Step::new(FMT, FMT, Kind::Fmt));
    }

    let mut running: Vec<Running> = Vec::new();
    loop {
        while let Some(step) = run.next(&running) {
            if let Some(r) = run.start(step) {
                running.push(r);
            }
        }
        // (with nothing running, no next step means that none is left)
        if running.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
        let mut i = 0;
        while i < running.len() {
            let r = &mut running[i];
            // (--timeout is for tests that hang: cargo's own steps, a build from cold above all, may take long)
            let limited = matches!(
                r.step.kind,
                Kind::Tests { .. } | Kind::List { .. } | Kind::OwnMain { .. } | Kind::Doc | Kind::Page
            );
            let ended = match r.started.child.try_wait() {
                Ok(Some(status)) => Some(status.code()),
                Ok(None) if limited && r.began.elapsed() > run.limit => {
                    // (past --timeout: its job ends it with everything it started)
                    r.timed_out = true;
                    match &r.started.job {
                        Some(job) => job.end(),
                        None => {
                            let _ = r.started.child.kill();
                        }
                    }
                    Some(r.started.child.wait().ok().and_then(|s| s.code()))
                }
                Ok(None) => None,
                Err(_) => Some(None),
            };
            match ended {
                Some(code) => {
                    let r = running.swap_remove(i);
                    run.finish(r, code);
                }
                None => i += 1,
            }
        }
    }
    // (never quietly: a part whose steps didn't all end is said)
    let lost: Vec<String> = run.pending.iter().filter(|(_, n)| **n > 0).map(|(p, _)| p.clone()).collect();
    for part in lost {
        run.pending.insert(part.clone(), 1);
        run.ended_step(&part, PartResult::failed(&part, "it never finished (a fault of the runner)"));
    }

    // The end of the run.
    let mut results: Vec<PartResult> = plan.parts.iter().filter_map(|p| run.results.get(p).cloned()).collect();
    // (a copy of the runner that a test started guards its own writes: what it refused is a failure)
    let refused = base::guard::blocked();
    if base::guard::is_on() && !refused.is_empty() {
        let mut own = PartResult::new("runner");
        for b in refused {
            own.fail(&format!("the test guard blocked a write of the runner's own: {}", b.what));
        }
        results.push(own);
    }
    let failed = results.iter().any(|r| !r.fails.is_empty());
    let mut left_out = plan.left_out;
    left_out.slow_tests = results.iter().map(|r| r.left_out).sum();
    if plan.full && (!temporary || failed) {
        let _ = files::write_atomic(&run.out.join("times.txt"), report::times_text(&results).as_bytes());
    }
    let end = End {
        seconds: began.elapsed().as_secs_f64(),
        left_out,
        bench_left_out: results.iter().map(|r| r.bench_left_out).sum(),
        kept_logs: (temporary && failed).then(|| run.out.display().to_string()),
        full: plan.full,
    };
    let (lines, code) = report::end_lines(&results, &end);
    for line in &lines {
        run.say(line);
    }
    if o.ci {
        github(&results, &run.said);
    }
    if temporary && !failed {
        let _ = files::remove_tree(&run.out);
    }
    sweep_test_folders();
    code
}

/// The test sessions' folders that the run's test programs left in TEMP, deleted now that they have ended
/// (testkit's sweep: never a folder whose program still runs, nor one kept on purpose).
fn sweep_test_folders() {
    let env = Env::from_process();
    let mut done: Vec<String> = Vec::new();
    for name in ["TMP", "TEMP"] {
        if let Some(folder) = env.get(name)
            && !done.iter().any(|d| d.eq_ignore_ascii_case(folder))
        {
            done.push(folder.to_owned());
            testkit::sweep_stale(Path::new(folder));
        }
    }
}

/// For GitHub (--ci): each FAIL line as an error on the run's page, and the summary on the job's summary page.
fn github(results: &[PartResult], said: &[String]) {
    for r in results {
        for line in &r.fails {
            println!("{}", report::annotation(&r.part, line));
        }
    }
    if let Some(summary) = std::env::var_os("GITHUB_STEP_SUMMARY") {
        let text = format!("## The new app's checks\n\n```text\n{}\n```\n", said.join("\n"));
        let _ = files::append(Path::new(&summary), text.as_bytes());
    }
}
