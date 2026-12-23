//! The command line: its options, read without running anything (a wrong one exits with 2 before any part starts).

use std::path::PathBuf;
use std::time::Duration;

/// What --help prints.
pub const USAGE: &str = "\
Timbre's checks in one command. From the rust folder:

    cargo run -p check --release -- [options]

--quick         leave out the slow tests: Rust tests marked #[ignore = \"slow: ...\"], the page's layout tests
                and the e2e tests (the summary says how many)
--bench         only the bench tests, marked #[ignore = \"bench: ...\"]: measurements run on demand, which other
                runs leave out (their summary says how many); one program and one test at a time with every
                processor as a worker (RUST_TEST_THREADS and AUTOEQSTUDIO_MAX_WORKERS, unless set), no time limit
                unless --timeout
--since REF     only the parts that the changes since this branch left REF need, committed or not (e.g. main)
--only PARTS    only these parts, by name: fmt, build, clippy, a crate's name, svelte-check, page, layout, speed,
                e2e (several: --only base,rules)
--out DIR       keep every part's logs in DIR, outside the rust folder (e.g. --out ..\\test-output; else a temporary
                folder, deleted when everything passed)
--all           also print every check's own line
--list          say which parts would run, and why; run nothing
--jobs N        how many parts run at once (else AUTOEQSTUDIO_TEST_JOBS, else half the processors, 1 to 8)
--timeout MIN   end a test program or a page script still running after this many minutes, with everything it
                started (default 30; none with --bench)
--ci            for GitHub: each FAIL line also as an error on the run's page, the summary on its summary page
--root DIR      the project to check (default: the one this program was built from)

    cargo run -p check --release -- installer [options]

makes Timbre's installer (installer --help lists its options)

    cargo run -p check --release -- download-all [options]

downloads every curve of the online databases for the installed Timbre (download-all --help lists its options)

    cargo run -p check --release -- licenses

makes THIRD-PARTY-LICENSES.txt again (after a library is added, updated or removed)

Exit code: 0 when everything that ran passed, 1 when something failed, 2 for a wrong command line.";

/// The first word of the command that makes the installer.
pub const INSTALLER: &str = "installer";

/// What installer --help prints.
pub const INSTALLER_USAGE: &str = "\
Timbre's installer in one command (needs Inno Setup 6). From the rust folder:

    cargo run -p check --release -- installer [options]

It runs the quick checks, builds the app and makes releases\\Timbre Setup <version>.exe.

--test-build    the same as \"Timbre (test)\", with names of its own: installing and uninstalling it never
                touches your own installation
--out DIR       put the installer in DIR (else the project's releases folder)
--no-test       leave out the quick checks
--lists         first download new lists of the online databases into the project's data\\eq\\cache (the installer
                packs them, for a first start without internet)
--try           make the test build in a temporary folder, install, start, update and uninstall it there, and say
                what was right; no installer is left (half a minute once the app is built)
--try-back      the same for going over from 1.7.17 and back: make 1.7.17's own test build too, use both over each
                other in a temporary folder, and say what was right (some minutes; needs the project's .venv)

Exit code: 0 when the installer was made (or tried and right), 1 when not, 2 for a wrong command line.";

/// The first word of the command that downloads every curve.
pub const DOWNLOAD_ALL: &str = "download-all";

/// What download-all --help prints.
pub const DOWNLOAD_ALL_USAGE: &str = "\
Every curve of the online databases that are on in Timbre's Sources, downloaded for the installed Timbre, so that Find…
has them offline. From the rust folder:

    cargo run -p check --release -- download-all [options]

It uses the lists that Timbre has (refresh them first in Find… > Sources). It takes hours the first time; Ctrl+C stops
it, and the next run gets only what is missing.

--only WORDS    only the databases with these words in their name or address
--dry-run       say how many entries it would get, and from where; download nothing

Exit code: 0 when it went through (what failed is listed), 1 when it couldn't start, 2 for a wrong command line.";

/// The first word of the command that makes the licenses' file.
pub const LICENSES: &str = "licenses";

/// What licenses --help prints.
pub const LICENSES_USAGE: &str = "\
The licenses of the software from other people that is in Timbre, collected into THIRD-PARTY-LICENSES.txt. From the
rust folder:

    cargo run -p check --release -- licenses

Do it after a library is added, updated or removed (a test says when). It needs the page's packages (npm ci in web\\).

Exit code: 0 when the file was made, 1 when not, 2 for a wrong command line.";

/// Minutes a test program or a page script may run before it is ended (--timeout), but in a run of the bench tests.
pub const DEFAULT_TIMEOUT: f64 = 30.0;

/// --timeout's minutes as a time: a number too large to count (1e18 minutes) is no limit, as 1.7.17's runner took it.
pub fn time_limit(minutes: f64) -> Duration {
    Duration::try_from_secs_f64(minutes * 60.0).unwrap_or(Duration::MAX)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Options {
    pub quick: bool,
    pub bench: bool,
    pub since: Option<String>,
    pub only: Vec<String>,
    pub out: Option<PathBuf>,
    pub all: bool,
    pub list: bool,
    pub jobs: Option<usize>,
    /// --timeout's minutes (None: not given).
    pub timeout_minutes: Option<f64>,
    pub ci: bool,
    pub root: Option<PathBuf>,
    pub help: bool,
}

impl Options {
    /// How long a test program or a page script may run: --timeout, else DEFAULT_TIMEOUT, or no limit for the bench
    /// tests (a measurement can take long on a slow PC).
    pub fn limit(&self) -> Duration {
        match self.timeout_minutes {
            Some(minutes) => time_limit(minutes),
            None if self.bench => Duration::MAX,
            None => time_limit(DEFAULT_TIMEOUT),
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
            "--quick" | "--bench" | "--all" | "--list" | "--ci" | "--help" | "-h" if inline.is_some() => {
                return Err(format!("{name} takes no value"));
            }
            "--quick" => o.quick = true,
            "--bench" => o.bench = true,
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
                    Ok(m) if m > 0.0 && m.is_finite() => o.timeout_minutes = Some(m),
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
    if o.bench && o.quick {
        return Err("--bench runs only the bench tests, which --quick would leave out: give one of them".to_owned());
    }
    Ok(o)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InstallerOptions {
    pub test_build: bool,
    pub out: Option<PathBuf>,
    pub no_test: bool,
    pub lists: bool,
    pub try_it: bool,
    pub try_back: bool,
    pub help: bool,
}

/// download-all's options.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DownloadOptions {
    pub only: String,
    pub dry_run: bool,
    pub help: bool,
}

/// download-all's options (after its name), or what is wrong with them, in words.
pub fn parse_download_all(args: &[String]) -> Result<DownloadOptions, String> {
    let mut o = DownloadOptions::default();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--dry-run" => o.dry_run = true,
            "--help" | "-h" => o.help = true,
            "--only" => match rest.next() {
                Some(words) if !words.is_empty() && !words.starts_with("--") => o.only = words.clone(),
                _ => return Err("--only needs words of a database's name or address".to_owned()),
            },
            other => return Err(format!("no such option: {other}")),
        }
    }
    Ok(o)
}

/// The installer command's options (after its name), or what is wrong with them, in words.
pub fn parse_installer(args: &[String]) -> Result<InstallerOptions, String> {
    let mut o = InstallerOptions::default();
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--test-build" => o.test_build = true,
            "--no-test" => o.no_test = true,
            "--lists" => o.lists = true,
            "--try" => o.try_it = true,
            "--try-back" => o.try_back = true,
            "--help" | "-h" => o.help = true,
            "--out" => match rest.next() {
                Some(dir) if !dir.starts_with("--") => o.out = Some(PathBuf::from(dir)),
                _ => return Err("--out needs a folder for the installer".to_owned()),
            },
            other => match other.strip_prefix("--out=") {
                Some(dir) if !dir.is_empty() => o.out = Some(PathBuf::from(dir)),
                _ => return Err(format!("no such option: {other}")),
            },
        }
    }
    if o.try_it && o.try_back {
        return Err("--try and --try-back: give one of them".to_owned());
    }
    if (o.try_it || o.try_back) && o.out.is_some() {
        return Err("--try and --try-back leave no installer: give them without --out".to_owned());
    }
    Ok(o)
}
