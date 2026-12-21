//! Opening a file, a folder or a web page with Windows, and starting other programs: Equalizer APO's Configurator,
//! its Benchmark tool (Devices' "does the EQ apply?" check) and a new copy of the app (the restart). All of it goes
//! through a `Shell`: `Windows` does it (never while the tests' guard is on: refused and recorded), `Recorder` keeps
//! what was asked, for tests.

use std::io::{self, Read};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

use base::words::{self, Call};
use switcher::apo::Apo;
use switcher::check::{self, Found};
use windows::Win32::Foundation::{HANDLE, RPC_E_CHANGED_MODE, WAIT_OBJECT_0};
use windows::Win32::Globalization::{CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS, MultiByteToWideChar};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Threading::WaitForSingleObject;
use windows::Win32::UI::Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{PCWSTR, w};

/// Windows' answer when you say No to its "allow changes?" question (ERROR_CANCELLED): not an error to show.
pub const DECLINED: i32 = 1223;
/// CREATE_NO_WINDOW: a console program started with no window of its own (Benchmark).
const NO_WINDOW: u32 = 0x0800_0000;

/// How a program run to its end ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ran {
    /// It ended: its exit code (none when it couldn't be read), what it wrote to its output and to its errors.
    Done { code: Option<i32>, out: Vec<u8>, err: Vec<u8> },
    /// It ran past its time limit and was stopped.
    TimedOut,
}

/// What winsys asks Windows to open or start.
pub trait Shell: Send + Sync {
    /// Windows' "open" of a file, a folder or a web address (what a double-click on it does).
    fn open(&self, target: &str) -> io::Result<()>;
    /// A program started as from its Start menu shortcut, in `folder`, with `path` as its PATH when given (Windows may
    /// ask "allow changes?" for a program that needs it).
    fn start(&self, exe: &Path, folder: &Path, path: Option<&str>) -> io::Result<()>;
    /// A program run with no window, in `folder`, its output and errors read; stopped after `limit`.
    fn run_hidden(&self, exe: &Path, args: &[String], folder: &Path, limit: Duration) -> io::Result<Ran>;
    /// A program started apart from this one and not waited for (the restart).
    fn start_apart(&self, exe: &Path, args: &[String]) -> io::Result<()>;
}

/// What can be opened with Windows (one function for each: `open`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    File(PathBuf),
    Folder(PathBuf),
    /// A web address: only http:// and https:// ones are opened.
    Web(String),
}

/// A file or a folder opened with Windows (File Explorer for a folder), or a web page in your browser. A web address of
/// another kind (file:, a program's own scheme) is refused before Windows is asked. An error has Python's words, as
/// os.startfile's said them.
pub fn open(shell: &dyn Shell, target: &Target) -> io::Result<()> {
    match target {
        Target::File(p) | Target::Folder(p) => {
            shell.open(&p.to_string_lossy()).map_err(words::worded(Call::Windows, p))
        }
        Target::Web(url) => {
            let low = url.trim().to_ascii_lowercase();
            if !(low.starts_with("http://") || low.starts_with("https://")) {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("Not a web address: {url}")));
            }
            shell.open(url.trim()).map_err(words::worded(Call::Windows, Path::new(url.trim())))
        }
    }
}

/// How starting the Configurator went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Started {
    Started,
    /// You said No to Windows' "allow changes?": nothing to say.
    Declined,
}

/// PATH without this app's own folders (any folder inside one of `mine`), so a program started from the app finds
/// its own parts first: APO's Configurator, a Qt program, found 1.7.17's Qt on the PATH it was given and stopped with
/// "no Qt platform plugin could be initialized" (ui\winsys.py's start_program).
pub fn path_without(path: &str, mine: &[&Path]) -> String {
    let inside = |p: &str| {
        let p = words::normcase(&std::path::absolute(p).map_or_else(|_| p.to_owned(), |a| a.to_string_lossy().into()));
        mine.iter().any(|m| {
            let m = words::normcase(&m.to_string_lossy());
            let m = m.trim_end_matches('\\');
            p == m || p.starts_with(&format!("{m}\\"))
        })
    };
    path.split(';').filter(|p| !p.is_empty() && !inside(p)).collect::<Vec<_>>().join(";")
}

/// Equalizer APO's Configurator (switcher's Apo::configurator: DeviceSelector.exe or Configurator.exe) started as from
/// its Start menu shortcut: in its own folder, with the app's folders (`mine`) taken off PATH. Your No to Windows'
/// "allow changes?" is Declined; another error has Python's words, for the box "APO's Configurator" ("Couldn't open
/// APO Configurator: …").
pub fn start_configurator(shell: &dyn Shell, exe: &Path, mine: &[&Path]) -> io::Result<Started> {
    let before = std::env::var("PATH").unwrap_or_default();
    let cleaned = path_without(&before, mine);
    let path = (cleaned != before).then_some(cleaned);
    let folder = exe.parent().unwrap_or(Path::new(""));
    match shell.start(exe, folder, path.as_deref()) {
        Ok(()) => Ok(Started::Started),
        Err(e) if e.raw_os_error() == Some(DECLINED) => Ok(Started::Declined),
        Err(e) => Err(words::worded(Call::Windows, exe)(e)),
    }
}

/// Equalizer APO's Benchmark asked what it does for one device's endpoint (switcher\check.py's run): the ids and the
/// tool are checked first (switcher's words), then Benchmark runs with no window in a temporary folder of its own (in
/// `temp`, removed after), for at most a minute. What it found, or the words for Devices' line ("Couldn't read
/// Equalizer APO status: <these words>").
pub fn run_benchmark(shell: &dyn Shell, apo: &Apo, guid: &str, temp: &Path) -> Result<Found, String> {
    let exe = check::benchmark(apo, guid).map_err(|e| e.to_string())?;
    let folder = (0..100)
        .map(|_| temp.join(format!("{}{}", check::TEMP_PREFIX, random_name())))
        .find(|f| !f.exists())
        .ok_or_else(|| "[Errno 17] No usable temporary directory name found".to_owned())?;
    base::files::make_folder(&folder).map_err(|e| words::os_words(&e, Call::Windows, &folder))?;
    let args = check::benchmark_args(guid, &folder.join("test.wav"));
    let ran = shell.run_hidden(&exe, &args, &folder, Duration::from_secs(check::BENCHMARK_SECONDS));
    let _ = base::files::remove_tree(&folder);
    match ran {
        Ok(Ran::Done { out, err, .. }) => Ok(check::benchmark_found(&console_text(&out), &console_text(&err))),
        Ok(Ran::TimedOut) => Err(timed_out(&exe, &args, check::BENCHMARK_SECONDS)),
        Err(e) => Err(match e.raw_os_error() {
            Some(code) => words::win_error(code),
            None => e.to_string(),
        }),
    }
}

/// Python's words for a program stopped at its time limit (subprocess.TimeoutExpired): "Command '[…]' timed out
/// after 60 seconds", the command as Python's str() of its list.
pub fn timed_out(exe: &Path, args: &[String], seconds: u64) -> String {
    let parts: Vec<String> = std::iter::once(exe.to_string_lossy().into_owned())
        .chain(args.iter().cloned())
        .map(|a| words::repr(&a))
        .collect();
    format!("Command '[{}]' timed out after {seconds} seconds", parts.join(", "))
}

/// A console program's output as 1.7.17's Python read it in text mode: Windows' ANSI code page, line ends made "\n".
pub fn console_text(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    // SAFETY: plain calls; the second fills a buffer of the size the first gave.
    let text = unsafe {
        let n = MultiByteToWideChar(CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), bytes, None);
        let mut units = vec![0u16; n.max(0) as usize];
        let n = MultiByteToWideChar(CP_ACP, MULTI_BYTE_TO_WIDE_CHAR_FLAGS(0), bytes, Some(&mut units));
        String::from_utf16_lossy(&units[..n.max(0) as usize])
    };
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Eight letters, digits or "_" at random, as Python's tempfile names its folders.
fn random_name() -> String {
    use std::hash::{BuildHasher, Hasher, RandomState};
    const CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789_";
    let mut h = RandomState::new().build_hasher();
    h.write_u32(std::process::id());
    let mut n = h.finish();
    (0..8)
        .map(|_| {
            let c = CHARS[(n % CHARS.len() as u64) as usize] as char;
            n /= CHARS.len() as u64;
            c
        })
        .collect()
}

/// The app started again (after Load a backup, or a new folder for your files): a new copy of this program with
/// `--restarted`, and `--tray` when the window is hidden (ui\app.py's restart). The caller then quits; the new copy
/// waits for it.
pub fn restart(shell: &dyn Shell, exe: &Path, hidden: bool) -> io::Result<()> {
    let mut args = vec!["--restarted".to_owned()];
    if hidden {
        args.push("--tray".to_owned());
    }
    shell.start_apart(exe, &args)
}

/// The real Windows. Nothing is opened or started while the tests' guard is on, but a test's own helper (this test
/// program started again, with no window).
pub struct Windows;

/// One ShellExecuteEx at a time, so the PATH a program is given is the one it gets.
static STARTING: Mutex<()> = Mutex::new(());

fn refuse_under_guard(what: &str) -> io::Result<()> {
    if base::guard::is_on() { Err(base::guard::refuse(what)) } else { Ok(()) }
}

/// COM ready on this thread for Windows' shell (ShellExecuteEx asks for it), let go after.
struct ShellCom(bool);

impl ShellCom {
    fn new() -> ShellCom {
        // SAFETY: plain call; undone by Drop when it succeeded.
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        ShellCom(hr.is_ok() && hr != RPC_E_CHANGED_MODE)
    }
}

impl Drop for ShellCom {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: once for the CoInitializeEx that succeeded on this thread.
            unsafe { CoUninitialize() };
        }
    }
}

fn shell_execute(file: &str, folder: Option<&Path>) -> io::Result<()> {
    let _com = ShellCom::new();
    let file = crate::win::wide(file);
    let folder = folder.map(|f| crate::win::wide(&f.to_string_lossy()));
    let mut info = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: w!("open"),
        lpFile: PCWSTR(file.as_ptr()),
        lpDirectory: folder.as_ref().map_or(PCWSTR::null(), |f| PCWSTR(f.as_ptr())),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: the texts live until the call returns.
    unsafe { ShellExecuteExW(&mut info) }.map_err(|e| crate::win::io_error(&e))
}

impl Shell for Windows {
    fn open(&self, target: &str) -> io::Result<()> {
        refuse_under_guard(&format!("opening with Windows ({target})"))?;
        shell_execute(target, None)
    }

    fn start(&self, exe: &Path, folder: &Path, path: Option<&str>) -> io::Result<()> {
        refuse_under_guard(&format!("starting a program ({})", exe.display()))?;
        let _one = STARTING.lock().unwrap_or_else(|e| e.into_inner());
        // (Windows' shell gives a program this process's own variables: PATH is changed for the call, then put back)
        let before = std::env::var_os("PATH");
        if let Some(p) = path {
            // SAFETY: Rust's documentation: setting a variable is always safe on Windows.
            unsafe { std::env::set_var("PATH", p) };
        }
        let done = shell_execute(&exe.to_string_lossy(), Some(folder));
        if path.is_some() {
            // SAFETY: as above.
            unsafe {
                match &before {
                    Some(b) => std::env::set_var("PATH", b),
                    None => std::env::remove_var("PATH"),
                }
            }
        }
        done
    }

    fn run_hidden(&self, exe: &Path, args: &[String], folder: &Path, limit: Duration) -> io::Result<Ran> {
        let helper = std::env::current_exe().is_ok_and(|me| me == exe);
        if !helper {
            refuse_under_guard(&format!("starting a program ({})", exe.display()))?;
        }
        let mut child = Command::new(exe)
            .args(args)
            .current_dir(folder)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .creation_flags(NO_WINDOW)
            .spawn()?;
        let read = |pipe: Option<Box<dyn Read + Send>>| {
            std::thread::spawn(move || {
                let mut bytes = Vec::new();
                if let Some(mut p) = pipe {
                    let _ = p.read_to_end(&mut bytes);
                }
                bytes
            })
        };
        let out = read(child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
        let err = read(child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>));
        // SAFETY: the child's own process handle, alive while `child` is.
        let ended =
            unsafe { WaitForSingleObject(HANDLE(child.as_raw_handle()), crate::win::ms(limit)) } == WAIT_OBJECT_0;
        if !ended {
            let _ = child.kill();
            let _ = child.wait();
            let _ = (out.join(), err.join());
            return Ok(Ran::TimedOut);
        }
        let code = child.wait()?.code();
        Ok(Ran::Done { code, out: out.join().unwrap_or_default(), err: err.join().unwrap_or_default() })
    }

    fn start_apart(&self, exe: &Path, args: &[String]) -> io::Result<()> {
        refuse_under_guard(&format!("starting a program ({})", exe.display()))?;
        Command::new(exe)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map(|_| ())
    }
}

/// One thing asked of a `Recorder`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    Open { target: String },
    Start { exe: PathBuf, folder: PathBuf, path: Option<String> },
    RunHidden { exe: PathBuf, args: Vec<String>, folder: PathBuf, limit: Duration },
    StartApart { exe: PathBuf, args: Vec<String> },
}

/// How a Recorder answers each ask.
pub type Answer = Box<dyn Fn(&Asked) -> io::Result<Ran> + Send + Sync>;

/// A Shell for tests: it keeps what it was asked, in order, does nothing, and answers as told (everything went well,
/// with no output, unless `answer` says otherwise).
#[derive(Default)]
pub struct Recorder {
    asked: Mutex<Vec<Asked>>,
    answer: Mutex<Option<Answer>>,
}

impl Recorder {
    pub fn new() -> Recorder {
        Recorder::default()
    }

    /// Each later ask answered so (an error, or for run_hidden what the program did).
    pub fn answer(&self, answer: impl Fn(&Asked) -> io::Result<Ran> + Send + Sync + 'static) {
        *self.answer.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(answer));
    }

    pub fn asked(&self) -> Vec<Asked> {
        self.asked.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn ask(&self, asked: Asked) -> io::Result<Ran> {
        self.asked.lock().unwrap_or_else(|e| e.into_inner()).push(asked.clone());
        match &*self.answer.lock().unwrap_or_else(|e| e.into_inner()) {
            Some(answer) => answer(&asked),
            None => Ok(Ran::Done { code: Some(0), out: Vec::new(), err: Vec::new() }),
        }
    }
}

impl Shell for Recorder {
    fn open(&self, target: &str) -> io::Result<()> {
        self.ask(Asked::Open { target: target.to_owned() }).map(|_| ())
    }

    fn start(&self, exe: &Path, folder: &Path, path: Option<&str>) -> io::Result<()> {
        let asked =
            Asked::Start { exe: exe.to_path_buf(), folder: folder.to_path_buf(), path: path.map(str::to_owned) };
        self.ask(asked).map(|_| ())
    }

    fn run_hidden(&self, exe: &Path, args: &[String], folder: &Path, limit: Duration) -> io::Result<Ran> {
        self.ask(Asked::RunHidden { exe: exe.to_path_buf(), args: args.to_vec(), folder: folder.to_path_buf(), limit })
    }

    fn start_apart(&self, exe: &Path, args: &[String]) -> io::Result<()> {
        self.ask(Asked::StartApart { exe: exe.to_path_buf(), args: args.to_vec() }).map(|_| ())
    }
}
