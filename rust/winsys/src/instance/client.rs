//! The one-copy channel's client, as start.py's ask_running speaks: a second start's "show", the installer's
//! `--quit` (it waits for the copy's process, not its channel), and the restart's wait for the old copy's channel. Also
//! EQ Switcher's channel, which Set up asks whether it runs and asks to quit (ui\winsys.py's eq_switcher_running and
//! eq_switcher_quit).

use std::io;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    ERROR_IO_PENDING, ERROR_PIPE_BUSY, GENERIC_READ, GENERIC_WRITE, HANDLE, WAIT_EVENT, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows::Win32::Foundation::{HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertSecurityDescriptorToStringSecurityDescriptorW, GetSecurityInfo, SDDL_REVISION_1, SE_KERNEL_OBJECT,
};
use windows::Win32::Security::{
    DACL_SECURITY_INFORMATION, GROUP_SECURITY_INFORMATION, LABEL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION,
    PSECURITY_DESCRIPTOR,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_NONE, OPEN_EXISTING, WriteFile,
};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::{GetNamedPipeInfo, GetNamedPipeServerProcessId, NAMED_PIPE_MODE, WaitNamedPipeW};
use windows::Win32::System::Threading::{
    CreateEventW, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
use windows::core::{PCWSTR, PWSTR};

use super::names::{Channel, Word};
use crate::win::{Handle, code, ms, take_local_text};

/// How long a client waits for its word to be read (start.py: `sock.waitForBytesWritten(500)`).
pub const WRITE_WAIT: Duration = Duration::from_millis(500);
/// How long a client waits for a free instance of a busy channel (Qt's QLocalSocket: WaitNamedPipe, 5000 ms).
pub const BUSY_WAIT: Duration = Duration::from_secs(5);
/// `--quit`'s wait for the copy's process (start.py: `ask_running(b"quit", wait_gone=15)`).
pub const QUIT_WAIT: Duration = Duration::from_secs(15);
/// `--restarted`'s wait for the old copy's channel to go (start.py: 15 s).
pub const RESTART_WAIT: Duration = Duration::from_secs(15);
/// The restart's probes: one every 300 ms (start.py). Each waits for a busy channel as Qt's connect does (Qt 6.11.2's
/// connectToServer waited 4.7 s on a busy one, measured: start.py's waitForConnected(300) comes after it).
const PROBE: Duration = Duration::from_millis(300);

/// What asking the running copy came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    /// No copy answered: no channel of that name, or none free within 5 s.
    NoCopy,
    /// The channel is served by a program of another Windows user (or one whose user can't be told): not this
    /// app, and nothing was sent (SH-ST-03).
    OtherUser,
    /// The word was sent; `taken`: the copy read it within 500 ms.
    Told { taken: bool },
    /// Asked to quit and waited: its process has ended.
    Gone,
    /// Asked to quit and waited: it still runs.
    StillRunning,
}

impl Asked {
    /// Whether a copy of this app answered: a start then ends (start.py: `if ask_running(b"show"): return 0`).
    pub fn answered(self) -> bool {
        matches!(self, Asked::Told { .. } | Asked::Gone | Asked::StillRunning)
    }

    /// `--quit`'s exit code: 1 only when the copy still runs (start.py: `0 if gone else 1`).
    pub fn quit_code(self) -> i32 {
        i32::from(self == Asked::StillRunning)
    }
}

/// Sends `word` to the running copy; with `wait_gone`, waits up to that long for the copy's process to end.
pub fn ask_running(channel: &Channel, word: Word, wait_gone: Option<Duration>) -> Asked {
    ask_running_as(channel, word, wait_gone, super::user::same_user)
}

/// `ask_running` with the same-user check given (the checks stand it in, as test_start.py does with _same_user).
pub fn ask_running_as(
    channel: &Channel,
    word: Word,
    wait_gone: Option<Duration>,
    same_user: impl Fn(HANDLE) -> bool,
) -> Asked {
    // (an event for the write, made first: without one (Windows out of handles) nothing can be asked)
    // SAFETY: plain call; the event is owned.
    let Ok(event) = (unsafe { CreateEventW(None, true, false, None) }).map(Handle) else { return Asked::NoCopy };
    let Some(pipe) = open(channel, BUSY_WAIT) else { return Asked::NoCopy };
    let mut pid = 0u32;
    // SAFETY: plain calls on handles owned here.
    let watch = unsafe {
        let _ = GetNamedPipeServerProcessId(pipe.0, &mut pid);
        // (a server whose process can't be told stays trusted, as in start.py)
        if pid != 0 {
            let Ok(query) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).map(Handle) else {
                return Asked::OtherUser;
            };
            if !same_user(query.0) {
                return Asked::OtherUser;
            }
        }
        // (opened while the copy's channel is connected, so the id can't belong to another process by then; start.py
        // opens it after sending)
        if pid != 0 && wait_gone.is_some() {
            OpenProcess(PROCESS_SYNCHRONIZE, false, pid).ok().map(Handle)
        } else {
            None
        }
    };
    if word == Word::Show && pid != 0 {
        // (the copy asked to show itself may bring its window to the front: Windows lets a program do that only when
        // the program in front allows it, and a second start is that program; spike S5's rule 8, its effect seen by W1)
        // SAFETY: plain call.
        let _ = unsafe { AllowSetForegroundWindow(pid) };
    }
    let mut ov = OVERLAPPED { hEvent: event.0, ..Default::default() };
    // SAFETY: `ov` and the word stay until the write has finished: taken, or cancelled and waited for below.
    let (taken, pending) = unsafe {
        match WriteFile(pipe.0, Some(word.bytes()), None, Some(&mut ov)) {
            Ok(()) => (true, false),
            Err(e) if code(&e) == ERROR_IO_PENDING => {
                let mut n = 0;
                let done = WaitForSingleObject(event.0, ms(WRITE_WAIT)) == WAIT_OBJECT_0
                    && GetOverlappedResult(pipe.0, &ov, &mut n, false).is_ok();
                (done, !done)
            }
            Err(_) => (false, false),
        }
    };
    let mut pipe = Some(pipe);
    if !pending || wait_gone.is_none() {
        // (the copy sees the channel close, as after Qt's disconnectFromServer; a "show" not read in 500 ms goes with
        // it, as it does when 1.7.17's second start ends)
        end_write(pipe.take(), &mut ov, pending);
    }
    let Some(wait) = wait_gone else { return Asked::Told { taken } };
    let gone = match &watch {
        // SAFETY: a process handle with SYNCHRONIZE.
        Some(process) => process_gone(wait, |ms| unsafe { WaitForSingleObject(process.0, ms) }),
        // (its process can't be watched: start.py then waits for the channel to go quiet)
        None => channel_gone(channel, wait),
    };
    // (a "quit" still unread is kept pending while the wait runs, as Qt keeps a closing socket's write)
    end_write(pipe.take(), &mut ov, pending);
    if gone { Asked::Gone } else { Asked::StillRunning }
}

/// Whether a process ended within `wait`, by `wait_for` (Windows' timed wait on the process, given its time in ms; a
/// stand-in in the checks). Windows' wait can end a little before its time (measured: 299.58 ms for 300), so what is
/// left is waited again: "still runs" never comes before `wait` by this program's clock.
pub fn process_gone(wait: Duration, mut wait_for: impl FnMut(u32) -> WAIT_EVENT) -> bool {
    let until = Instant::now() + wait;
    loop {
        // (rounded up to whole ms: ms() rounds down)
        let left = until.saturating_duration_since(Instant::now()).saturating_add(Duration::from_nanos(999_999));
        match wait_for(ms(left)) {
            WAIT_OBJECT_0 => return true,
            WAIT_TIMEOUT if Instant::now() < until => {}
            _ => return false,
        }
    }
}

/// Closes the client's end; a write still pending is cancelled and waited for first (Windows owns `ov` until then).
fn end_write(pipe: Option<Handle>, ov: &mut OVERLAPPED, pending: bool) {
    if let (Some(p), true) = (&pipe, pending) {
        let mut n = 0;
        // SAFETY: `ov` is the pending write's.
        unsafe {
            let _ = CancelIoEx(p.0, Some(ov));
            let _ = GetOverlappedResult(p.0, ov, &mut n, true);
        }
    }
}

/// Any program of this user's on the channel: connects, writes `bytes`, waits up to 2 s for them to be read (as
/// test_start.py's odd messages do), closes. No user check, no word. Gives how many bytes were taken, or None when
/// nothing answered.
pub fn send_raw(channel: &Channel, bytes: &[u8]) -> Option<u32> {
    let pipe = open(channel, BUSY_WAIT)?;
    // SAFETY: plain call; the event is owned.
    let event = unsafe { CreateEventW(None, true, false, None) }.map(Handle).ok()?;
    let mut ov = OVERLAPPED { hEvent: event.0, ..Default::default() };
    let mut n = 0;
    // SAFETY: `ov` and `bytes` stay until the write has finished, cancelled and waited for when not taken in 2 s.
    unsafe {
        match WriteFile(pipe.0, Some(bytes), None, Some(&mut ov)) {
            Ok(()) => {
                let _ = GetOverlappedResult(pipe.0, &ov, &mut n, false);
            }
            Err(e) if code(&e) == ERROR_IO_PENDING => {
                if WaitForSingleObject(event.0, 2000) != WAIT_OBJECT_0 {
                    let _ = CancelIoEx(pipe.0, Some(&ov));
                }
                let _ = GetOverlappedResult(pipe.0, &ov, &mut n, true);
            }
            Err(_) => {}
        }
    }
    Some(n)
}

/// How long a connection to EQ Switcher's channel is waited for (ui\winsys.py: waitForConnected(300)).
pub const EQ_SWITCHER_WAIT: Duration = Duration::from_millis(300);

/// Whether EQ Switcher runs: its channel answers within 300 ms (the connection is closed at once, saying nothing).
pub fn eq_switcher_running(channel: &Channel) -> bool {
    open(channel, EQ_SWITCHER_WAIT).is_some()
}

/// EQ Switcher asked to quit, and waited for up to `wait` (Set up gives 2 s): true when it has ended or none ran,
/// false when it still runs (an older EQ Switcher doesn't know the word). Its process is waited for, as `--quit` waits
/// for the copy's (1.7.17 asked its channel every 200 ms); a channel of another Windows user's program is not
/// EQ Switcher and is left alone.
pub fn eq_switcher_quit(channel: &Channel, wait: Duration) -> bool {
    !matches!(ask_running(channel, Word::Quit, Some(wait)), Asked::StillRunning)
}

/// Whether the channel has gone within `limit` (start.py's `--restarted` wait, and `--quit`'s when the copy's process
/// can't be watched): a probe every 300 ms that says nothing and closes at once, until one finds no channel.
pub fn channel_gone(channel: &Channel, limit: Duration) -> bool {
    let until = Instant::now() + limit;
    loop {
        if open(channel, BUSY_WAIT).is_none() {
            return true;
        }
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(PROBE);
    }
}

/// The client's end of the channel, as Qt's QLocalSocket opens it: read and write, no sharing, overlapped. A busy
/// channel (every instance taken) is waited for up to `busy_wait`; a missing one gives None at once.
fn open(channel: &Channel, busy_wait: Duration) -> Option<Handle> {
    let path = channel.pipe_path();
    let until = Instant::now() + busy_wait;
    loop {
        // SAFETY: plain calls; the handle is owned.
        let opened = unsafe {
            CreateFileW(
                PCWSTR(path.as_ptr()),
                (GENERIC_READ | GENERIC_WRITE).0,
                FILE_SHARE_NONE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                None,
            )
        };
        match opened {
            Ok(h) => return Some(Handle(h)),
            Err(e) if code(&e) == ERROR_PIPE_BUSY => {
                let left = until.saturating_duration_since(Instant::now());
                // SAFETY: plain call.
                if left.is_zero() || !unsafe { WaitNamedPipeW(PCWSTR(path.as_ptr()), ms(left)) }.as_bool() {
                    return None;
                }
            }
            Err(_) => return None,
        }
    }
}

/// A channel's pipe as Windows has it, read through a client's end that sends nothing (the checks compare the Rust
/// pipe with Qt's).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PipeFacts {
    pub server_pid: u32,
    /// GetNamedPipeInfo's flags (8: remote clients refused; the client's end; byte mode).
    pub flags: u32,
    pub out_buffer: u32,
    pub in_buffer: u32,
    pub max_instances: u32,
    /// Owner, group, rights and integrity label, as SDDL text.
    pub security: String,
}

pub fn describe(channel: &Channel) -> io::Result<PipeFacts> {
    let pipe = open(channel, BUSY_WAIT).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no such channel"))?;
    let mut f =
        PipeFacts { server_pid: 0, flags: 0, out_buffer: 0, in_buffer: 0, max_instances: 0, security: String::new() };
    let what = OWNER_SECURITY_INFORMATION
        | GROUP_SECURITY_INFORMATION
        | DACL_SECURITY_INFORMATION
        | LABEL_SECURITY_INFORMATION;
    // SAFETY: plain calls on a handle owned here; Windows' allocations are freed below.
    unsafe {
        GetNamedPipeServerProcessId(pipe.0, &mut f.server_pid)?;
        let mut flags = NAMED_PIPE_MODE::default();
        GetNamedPipeInfo(
            pipe.0,
            Some(&raw mut flags),
            Some(&raw mut f.out_buffer),
            Some(&raw mut f.in_buffer),
            Some(&raw mut f.max_instances),
        )?;
        f.flags = flags.0;
        let mut sd = PSECURITY_DESCRIPTOR::default();
        GetSecurityInfo(pipe.0, SE_KERNEL_OBJECT, what, None, None, None, None, Some(&raw mut sd)).ok()?;
        let mut text = PWSTR::null();
        let made = ConvertSecurityDescriptorToStringSecurityDescriptorW(sd, SDDL_REVISION_1, what, &mut text, None);
        LocalFree(Some(HLOCAL(sd.0)));
        made?;
        f.security = take_local_text(text).unwrap_or_default();
    }
    Ok(f)
}
