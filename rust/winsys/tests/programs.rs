//! Opening with Windows and starting programs (tests\ui\test_winsys.py's Configurator check, check.py's run and
//! app.py's restart): everything through the recording shell, so nothing is opened or started; the real shell refuses
//! all of it while the tests' guard is on, but a test's own helper (this test program started again, with no window),
//! which shows that a program runs hidden, its output read, and stopped at its time limit.

mod common;

use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use base::files;
use common::*;
use switcher::apo::Apo;
use switcher::check::{BENCHMARK_SECONDS, ID_REFUSED, NO_BENCHMARK, TEMP_PREFIX};
use testkit::checks;
use winsys::programs::{
    Asked, Ran, Recorder, Shell, Started, Target, Windows, console_text, open, path_without, restart, run_benchmark,
    start_configurator, timed_out,
};

const GUID: &str = "{0a1b2c3d-0000-0000-0000-000000000001}";

fn this_test() -> String {
    std::thread::current().name().unwrap_or_default().to_owned()
}

#[test]
fn files_folders_and_web_pages_opened_with_windows() {
    let mut c = checks();
    let shell = Recorder::new();
    let done = (
        open(&shell, &Target::Folder(PathBuf::from(r"C:\Users\A\Documents\AutoEQ Studio\Saved EQs"))).is_ok(),
        open(&shell, &Target::File(PathBuf::from(r"C:\x\EQ.txt"))).is_ok(),
        open(&shell, &Target::Web("https://sourceforge.net/projects/equalizerapo/".into())).is_ok(),
        open(&shell, &Target::Web(" HTTP://example.com/x ".into())).is_ok(),
    );
    let refused = [
        "file:///C:/Windows/System32/calc.exe",
        "javascript:alert(1)",
        r"C:\Windows\System32\calc.exe",
        "ms-settings:privacy",
        "ftp://example.com",
    ]
    .iter()
    .map(|u| open(&shell, &Target::Web((*u).to_owned())).is_err())
    .collect::<Vec<_>>();
    c.check(
        "windows: a file, a folder or a web page opened with Windows by one function; only web addresses open as web \
         pages (http and https), anything else is refused before Windows is asked",
        done == (true, true, true, true)
            && refused.iter().all(|r| *r)
            && shell.asked()
                == [
                    Asked::Open { target: r"C:\Users\A\Documents\AutoEQ Studio\Saved EQs".into() },
                    Asked::Open { target: r"C:\x\EQ.txt".into() },
                    Asked::Open { target: "https://sourceforge.net/projects/equalizerapo/".into() },
                    Asked::Open { target: "HTTP://example.com/x".into() },
                ],
        &(done, refused, shell.asked()),
    );
    shell.answer(|_| Err(io::Error::from_raw_os_error(2)));
    let words = open(&shell, &Target::Folder(PathBuf::from(r"C:\gone"))).map_err(|e| e.to_string());
    c.check(
        "windows: a folder Windows can't open is said with Python's words, as os.startfile's",
        words == Err(r"[WinError 2] The system cannot find the file specified: 'C:\\gone'".to_owned()),
        &words,
    );
    let words = open(&shell, &Target::Web(" https://example.com/x".into())).map_err(|e| e.to_string());
    c.check(
        "windows: a web page Windows can't open is said with Python's words, naming the address",
        words == Err("[WinError 2] The system cannot find the file specified: 'https://example.com/x'".to_owned()),
        &words,
    );
}

#[test]
fn configurator_starts_without_our_qt() {
    let mut c = checks();
    // (started as from its Start menu shortcut: in its own folder, without this app's folders on PATH; APO's
    // Configurator found 1.7.17's Qt first and stopped with "no Qt platform plugin could be initialized")
    let ours = Path::new(r"C:\Users\A\AppData\Local\Programs\AutoEQ Studio");
    let path = format!(
        r"{}\runtime;C:\Windows\System32;;{}\runtime\sub\;c:\users\a\appdata\local\programs\autoeq studio;C:\Users\A\AppData\Local\Programs\AutoEQ Studio2",
        ours.display(),
        ours.display()
    );
    let kept = path_without(&path, &[ours]);
    let shell = Recorder::new();
    let exe = PathBuf::from(r"C:\Program Files\EqualizerAPO\DeviceSelector.exe");
    let before = std::env::var("PATH").unwrap_or_default();
    let started = start_configurator(&shell, &exe, &[Path::new(&before.split(';').next().unwrap_or("Q:\\none"))]);
    let after = std::env::var("PATH").unwrap_or_default();
    let asked = shell.asked();
    let passed = match asked.first() {
        Some(Asked::Start { exe: e, folder, path })
            if *e == exe && folder == Path::new(r"C:\Program Files\EqualizerAPO") =>
        {
            path.clone()
        }
        other => Some(format!("{other:?}")),
    };
    c.check(
        "APO's Configurator starts in its own folder without this app's Qt on PATH (its own Qt is found); the app's \
         PATH is as before after",
        kept == r"C:\Windows\System32;C:\Users\A\AppData\Local\Programs\AutoEQ Studio2"
            && started.as_ref().is_ok_and(|s| *s == Started::Started)
            && after == before
            && passed.as_ref().is_none_or(|p| !p.split(';').any(|x| Some(x) == before.split(';').next())),
        &(kept, started.as_ref().map_err(|e| e.to_string()), passed),
    );
    shell.answer(|_| Err(io::Error::from_raw_os_error(1223)));
    let declined = start_configurator(&shell, &exe, &[]).map_err(|e| e.to_string());
    shell.answer(|_| Err(io::Error::from_raw_os_error(2)));
    let failed = start_configurator(&shell, &exe, &[]).map_err(|e| e.to_string());
    c.check(
        "APO's Configurator: your No to Windows' \"allow changes?\" says nothing (error 1223); another error is said \
         with Python's words, for the box \"Couldn't open APO Configurator: …\"",
        declined == Ok(Started::Declined)
            && failed
                == Err(r"[WinError 2] The system cannot find the file specified: 'C:\\Program Files\\EqualizerAPO\\DeviceSelector.exe'"
                    .to_owned()),
        &(declined, failed),
    );
}

/// A stand-in APO install folder holding a Benchmark.exe (never run: the recording shell answers for it).
fn apo_with_benchmark(name: &str) -> (Apo, PathBuf) {
    let top = folder(name);
    let install = top.join("EqualizerAPO");
    files::make_folder(&install.join("config")).unwrap();
    files::write_atomic(&install.join("Benchmark.exe"), b"not run").unwrap();
    (Apo::new(Some(install.join("config")), Some(install)), top.join("tmp"))
}

#[test]
fn benchmark_run_hidden_in_a_folder_of_its_own() {
    let mut c = checks();
    let (apo, temp) = apo_with_benchmark("benchmark");
    files::make_folder(&temp).unwrap();
    let shell = Recorder::new();
    let config = apo.config_txt();
    let out = format!(
        "12:00:00.001 (TRACE) Loading configuration from {}\r\n12:00:00.002 (TRACE) Matching pattern \"{GUID}\" with device\r\n",
        config.display()
    );
    let lines = out.clone();
    shell.answer(move |_| Ok(Ran::Done { code: Some(0), out: lines.clone().into_bytes(), err: Vec::new() }));
    let found = run_benchmark(&shell, &apo, GUID, &temp);
    let asked = shell.asked();
    let (exe, args, folder, limit) = match asked.first() {
        Some(Asked::RunHidden { exe, args, folder, limit }) => (exe.clone(), args.clone(), folder.clone(), *limit),
        other => panic!("Benchmark run hidden, not {other:?}"),
    };
    let folder_name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    c.check(
        "check: Benchmark runs hidden for one endpoint, in a temporary folder of its own (aeqstudio-check-…, removed \
         after), for at most a minute; what it found is read from its output",
        exe == apo.install.as_ref().unwrap().join("Benchmark.exe")
            && args == switcher::check::benchmark_args(GUID, &folder.join("test.wav"))
            && folder.parent() == Some(temp.as_path())
            && folder_name.starts_with(TEMP_PREFIX)
            && folder_name.len() == TEMP_PREFIX.len() + 8
            && !folder.exists()
            && limit == Duration::from_secs(BENCHMARK_SECONDS)
            && found.as_ref().is_ok_and(|f| f.loaded == [config.to_string_lossy()] && f.matched == [GUID]),
        &(exe, args, folder, limit, found),
    );
    let refused = (
        run_benchmark(&shell, &apo, "-v", &temp).err(),
        run_benchmark(&shell, &Apo::new(apo.config.clone(), None), GUID, &temp).err(),
    );
    c.check(
        "check: an id of another form and a missing Benchmark.exe are refused with today's words before anything runs",
        refused == (Some(ID_REFUSED.to_owned()), Some(NO_BENCHMARK.to_owned())) && shell.asked().len() == 1,
        &refused,
    );
    shell.answer(|_| Ok(Ran::TimedOut));
    let late = run_benchmark(&shell, &apo, GUID, &temp);
    let t = part("timeout_words");
    let cmd: Vec<String> = list(t.get("cmd").unwrap()).iter().map(|v| text(v).to_owned()).collect();
    let words = timed_out(Path::new(&cmd[0]), &cmd[1..], int(t.get("timeout").unwrap()) as u64);
    shell.answer(|_| Err(io::Error::from_raw_os_error(740)));
    let failed = run_benchmark(&shell, &apo, GUID, &temp);
    c.check(
        "check: Benchmark past its time limit, or not started, is said in Python's words (subprocess's \"timed out\", \
         OSError's)",
        words == text(t.get("words").unwrap())
            && late
                .as_ref()
                .err()
                .is_some_and(|w| w.starts_with("Command '[") && w.ends_with("' timed out after 60 seconds"))
            && failed == Err("[WinError 740] The requested operation requires elevation".to_owned()),
        &(words, late, failed),
    );
    c.check(
        "check: Benchmark's output read as Python read it in text mode (Windows' ANSI code page, line ends made \\n)",
        console_text(b"a\r\nb\rc\n") == "a\nb\nc\n"
            && console_text(b"").is_empty()
            && console_text(&[0x41, 0xe9]) == "A\u{e9}",
        &console_text(&[0x41, 0xe9]),
    );
}

#[test]
fn the_restart_starts_a_new_copy() {
    let mut c = checks();
    let shell = Recorder::new();
    let exe = PathBuf::from(r"C:\Programs\AutoEQ Studio\runtime\AutoEQ Studio.exe");
    restart(&shell, &exe, false).unwrap();
    restart(&shell, &exe, true).unwrap();
    c.check(
        "restart: a new copy of this program starts with --restarted (and --tray when the window is hidden), apart \
         from this one",
        shell.asked()
            == [
                Asked::StartApart { exe: exe.clone(), args: vec!["--restarted".into()] },
                Asked::StartApart { exe, args: vec!["--restarted".into(), "--tray".into()] },
            ],
        &shell.asked(),
    );
}

#[test]
fn the_real_shell_opens_and_starts_nothing_in_a_test() {
    let mut c = checks();
    let here = folder("never opened");
    let exe = PathBuf::from(r"C:\Windows\System32\notepad.exe");
    let tried = [
        Windows.open(&here.to_string_lossy()).is_err(),
        Windows.start(&exe, &here, None).is_err(),
        Windows.run_hidden(&exe, &[], &here, Duration::from_secs(1)).is_err(),
        Windows.start_apart(&exe, &[]).is_err(),
    ];
    let blocked = base::guard::take_blocked(&this_test());
    c.check(
        "windows: while the tests' guard is on, nothing is opened with Windows and no program is started (each refused \
         and recorded before Windows is asked)",
        tried == [true; 4] && blocked.len() == 4,
        &(tried, blocked),
    );
}

const HELPER_TEST: &str = "a_program_that_writes_and_waits";

/// What a program run hidden does: writes a line and an error line, then ends, or waits for longer than it is let.
/// It acts only when started in a folder holding its order (order.txt: "write" or "wait"), as the test below starts it.
#[test]
#[ignore = "run by a_program_runs_hidden_and_is_stopped_at_its_limit"]
fn a_program_that_writes_and_waits() {
    let Ok(order) = std::fs::read_to_string("order.txt") else { return };
    println!("out: Loading configuration from C:\\x\\config.txt");
    eprintln!("err: a line of errors");
    if order == "wait" {
        std::thread::sleep(Duration::from_secs(30));
    }
}

/// This test program run hidden by the real shell (a test's own helper), in a folder of its own holding its order.
fn run_helper_hidden(order: &str, limit: Duration) -> io::Result<Ran> {
    let here = folder(&format!("run hidden {order}"));
    files::write_atomic(&here.join("order.txt"), order.as_bytes()).unwrap();
    let me = std::env::current_exe().unwrap();
    let args: Vec<String> =
        [HELPER_TEST, "--ignored", "--exact", "--nocapture"].iter().map(|a| (*a).to_owned()).collect();
    Windows.run_hidden(&me, &args, &here, limit)
}

#[test]
fn a_program_runs_hidden_and_is_stopped_at_its_limit() {
    let mut c = checks();
    let ran = run_helper_hidden("write", limit(20.0));
    let t = std::time::Instant::now();
    let stopped = run_helper_hidden("wait", Duration::from_millis(500));
    let took = t.elapsed();
    let ok = match &ran {
        Ok(Ran::Done { code: Some(0), out, err }) => {
            let (out, err) = (console_text(out), console_text(err));
            out.contains("out: Loading configuration from C:\\x\\config.txt\n") && err.contains("err: a line of errors")
        }
        _ => false,
    };
    c.check(
        "windows: a program run hidden ends with its output and errors read; one past its time limit is stopped",
        ok && matches!(stopped, Ok(Ran::TimedOut)) && took < limit(10.0),
        &(ran.map(|r| format!("{r:?}").chars().take(300).collect::<String>()), stopped, took),
    );
}
