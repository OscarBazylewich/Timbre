//! The command line: its options, read without running anything (a wrong one exits with 2 before any part starts).

use std::path::PathBuf;
use std::time::Duration;

/// What --help prints.
pub const USAGE: &str = "\
AutoEQ Studio's checks in one command. From the rust folder:

    cargo run -p check --release -- [options]

--quick         leave out the slow tests: Rust tests marked #[ignore = \"slow: ...\"], the page's layout tests
                and the e2e tests (the summary says how many)
--since REF     only the parts that the changes since this branch left REF need, committed or not (e.g. main)
--only PARTS    only these parts, by name: fmt, build, clippy, a crate's name, svelte-check, page, layout, e2e
                (several: --only base,rules)
--out DIR       keep every part's logs in DIR, outside the rust folder (e.g. --out ..\\test-output; else a temporary
                folder, deleted when everything passed)
--all           also print every check's own line
--list          say which parts would run, and why; run nothing
--jobs N        how many parts run at once (else AUTOEQSTUDIO_TEST_JOBS, else half the processors, 1 to 8)
--timeout MIN   end a test program or a page script still running after this many minutes, with everything it
                started (default 30)
--ci            for GitHub: each FAIL line also as an error on the run's page, the summary on its summary page
--root DIR      the project to check (default: the one this program was built from)

Exit code: 0 when everything that ran passed, 1 when something failed, 2 for a wrong command line.";

/// Minutes a test program or a page script may run before it is ended (--timeout).
pub const DEFAULT_TIMEOUT: f64 = 30.0;

/// --timeout's minutes as a time: a number too large to count (1e18 minutes) is no limit, as 1.7.17's runner took it.
pub fn time_limit(minutes: f64) -> Duration {
    Duration::try_from_secs_f64(minutes * 60.0).unwrap_or(Duration::MAX)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    pub quick: bool,
    pub since: Option<String>,
    pub only: Vec<String>,
    pub out: Option<PathBuf>,
    pub all: bool,
    pub list: bool,
    pub jobs: Option<usize>,
    pub timeout_minutes: f64,
    pub ci: bool,
    pub root: Option<PathBuf>,
    pub help: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            quick: false,
            since: None,
            only: Vec::new(),
            out: None,
            all: false,
            list: false,
            jobs: None,
            timeout_minutes: DEFAULT_TIMEOUT,
            ci: false,
            root: None,
            help: false,
        }
    }
}

/// The options from the arguments (without the program's name), or what is wrong with them, in words.
pub fn parse(args: &[String]) -> Result<Options, String> {
    let mut o = Options::default();
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        let (name, inline) = match arg.split_once('=') {
            Some((n, v)) if n.starts_with("--") => (n, Some(v.to_owned())),
            _ => (arg, None),
        };
        // (an option's value: after "=", or the next argument)
        let mut value = |what: &str| -> Result<String, String> {
            if let Some(v) = &inline {
                return Ok(v.clone());
            }
            i += 1;
            match args.get(i) {
                Some(v) if !v.starts_with("--") => Ok(v.clone()),
                _ => Err(format!("{name} needs {what}")),
            }
        };
        match name {
            "--quick" | "--all" | "--list" | "--ci" | "--help" | "-h" if inline.is_some() => {
                return Err(format!("{name} takes no value"));
            }
            "--quick" => o.quick = true,
            "--all" => o.all = true,
            "--list" => o.list = true,
            "--ci" => o.ci = true,
            "--help" | "-h" => o.help = true,
            "--since" => o.since = Some(value("a git reference (e.g. --since main)")?),
            "--only" => {
                let parts = value("the names of parts (e.g. --only base,rules)")?;
                let names: Vec<String> =
                    parts.split(',').map(str::trim).filter(|p| !p.is_empty()).map(str::to_owned).collect();
                if names.is_empty() {
                    return Err("--only needs the names of parts (e.g. --only base,rules)".to_owned());
                }
                for n in names {
                    if !o.only.contains(&n) {
                        o.only.push(n);
                    }
                }
            }
            "--out" => o.out = Some(PathBuf::from(value("a folder for the logs")?)),
            "--root" => o.root = Some(PathBuf::from(value("the project's folder")?)),
            "--jobs" => {
                let text = value("a number of parts at once (1 or more)")?;
                match text.trim().parse::<usize>() {
                    Ok(n) if n >= 1 => o.jobs = Some(n),
                    _ => return Err(format!("--jobs needs a number of parts at once, 1 or more (not \"{text}\")")),
                }
            }
            "--timeout" => {
                let text = value("a number of minutes (e.g. 30, or 0.5)")?;
                match text.trim().parse::<f64>() {
                    Ok(m) if m > 0.0 && m.is_finite() => o.timeout_minutes = m,
                    _ => {
                        return Err(format!(
                            "--timeout needs a number of minutes above 0, e.g. 30 or 0.5 (not \"{text}\")"
                        ));
                    }
                }
            }
            other if other.starts_with('-') => return Err(format!("no such option: {other}")),
            other => return Err(format!("takes no paths or words: {other} (--only names the parts to run)")),
        }
        i += 1;
    }
    Ok(o)
}
