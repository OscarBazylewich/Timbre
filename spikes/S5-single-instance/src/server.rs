//! The one-copy channel's server: what the running copy listens on, made as Qt's QLocalServer makes it on Windows
//! with UserAccessOption (start.py), so 1.7.17's own client finds it and is answered. (Qt keeps about 50 instances
//! waiting, measured; one is enough here, as clients are served in turn.)
//!
//! One thread, one client at a time, in the order they come. A pipe instance always waits for the next client: the
//! next one is made as soon as a client is on the current one, before that client is read, so the channel's name
//! never goes while the copy runs (a second start that found no name would start a second copy), and a client that
//! finds every instance busy waits for one (Qt's client waits up to 5 s).

use std::io;
use std::thread::JoinHandle;
use std::time::Duration;

use windows::Win32::Foundation::{
    ERROR_IO_PENDING, ERROR_NO_DATA, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, LocalFree, WAIT_OBJECT_0,
};
use windows::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::Storage::FileSystem::{FILE_FLAG_OVERLAPPED, PIPE_ACCESS_DUPLEX, ReadFile};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, ResetEvent, SetEvent, WaitForMultipleObjects};
use windows::core::PCWSTR;

use crate::names::{Channel, READ_AT_MOST, Word, heard};
use crate::win::{Handle, code, ms, wide};

/// What a client did on the channel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Heard {
    /// "show" or "quit", whole: the only messages the copy acts on.
    Word(Word),
    /// Anything else: its first bytes (16 at most). The copy does nothing.
    Other(Vec<u8>),
    /// A client that said nothing before it left or its time ran out: the restart's probes, a client whose
    /// same-user check refused this copy, or a program that only connects.
    Nothing,
}

/// How long a client may stay silent before it is let go: 1.7.17's client sends its word within milliseconds of
/// connecting (it checks the server's user first), so this only frees the channel from a program that connects and
/// says nothing (an estimate with a wide margin, not measured).
pub const SILENCE: Duration = Duration::from_secs(5);

/// Qt's settings for each pipe instance, read back from Qt 6.11.2's pipe in this spike: both ways, byte mode, remote
/// clients refused, any number of instances, no buffers (a write is done only when the other end has read it). The
/// default wait (WaitNamedPipe's, when a client asks for "the default") can't be read back: 3000 ms is Qt's
/// qlocalserver_win.cpp from memory; no client of this app's asks for it.
const BUFFER: u32 = 0;
const DEFAULT_WAIT_MS: u32 = 3000;

/// The running server; dropping it stops it (its channel goes with it).
pub struct Server {
    stop: Handle,
    thread: Option<JoinHandle<()>>,
}

impl Server {
    /// Stops listening and waits until the channel's instances are closed.
    pub fn stop(mut self) {
        self.end();
    }

    fn end(&mut self) {
        if let Some(t) = self.thread.take() {
            // SAFETY: the event lives as long as self.
            unsafe {
                let _ = SetEvent(self.stop.0);
            }
            let _ = t.join();
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.end();
    }
}

/// Listens on `channel`: when this returns Ok, the channel is there for clients. `on_heard` gets each client's
/// message on the server's thread (the app hands it to its main loop).
pub fn listen(channel: &Channel, on_heard: impl FnMut(Heard) + Send + 'static) -> io::Result<Server> {
    listen_with(channel, SILENCE, on_heard)
}

/// `listen` with another time for silent clients (the checks use a short one).
pub fn listen_with(
    channel: &Channel,
    silence: Duration,
    on_heard: impl FnMut(Heard) + Send + 'static,
) -> io::Result<Server> {
    let security = Security::user_only()?;
    let path = channel.pipe_path();
    let first = instance(&path, &security)?;
    // SAFETY: plain calls; the events are owned (manual reset, as overlapped I/O wants).
    let (stop, io_event) =
        unsafe { (Handle(CreateEventW(None, true, false, None)?), Handle(CreateEventW(None, true, false, None)?)) };
    let stop_seen = RawHandle(stop.0);
    let thread = std::thread::Builder::new()
        .name("one-copy channel".to_owned())
        .spawn(move || serve(&path, &security, first, &io_event, stop_seen, silence, on_heard))?;
    Ok(Server { stop, thread: Some(thread) })
}

/// The stop event as the server's thread sees it: the Server owns it and joins the thread before closing it.
struct RawHandle(HANDLE);
// SAFETY: see above; a kernel handle may be waited on from any thread.
unsafe impl Send for RawHandle {}

fn serve(
    path: &[u16],
    security: &Security,
    first: Handle,
    io_event: &Handle,
    stop: RawHandle,
    silence: Duration,
    mut on_heard: impl FnMut(Heard),
) {
    let stop = stop.0;
    let mut current = first;
    loop {
        match wait_for_client(&current, io_event.0, stop) {
            Step::Stop => return,
            Step::Done(_) => {}
            failed => {
                // (this instance can't be used again: a fresh one in its place, made before this one goes; after a
                // failure of another kind, a short pause first, so a fault that comes back can't keep the CPU busy)
                match failed {
                    Step::Left => on_heard(Heard::Nothing),
                    _ => std::thread::sleep(Duration::from_millis(50)),
                }
                match instance(path, security) {
                    Ok(fresh) => current = fresh,
                    Err(_) => return,
                }
                continue;
            }
        }
        let next = instance(path, security).ok();
        let Some(said) = read_message(&current, io_event.0, stop, silence) else { return };
        on_heard(said);
        match next {
            Some(n) => current = n, // (the instance read is closed here: its client is let go)
            None => {
                // SAFETY: an instance of this thread's; disconnected, it waits for a client again.
                if unsafe { DisconnectNamedPipe(current.0) }.is_err() {
                    return;
                }
            }
        }
    }
}

enum Step {
    Done(u32),
    /// A client came and left before the server took it (Windows: "the pipe is being closed").
    Left,
    Failed,
    Stop,
}

fn wait_for_client(pipe: &Handle, io_event: HANDLE, stop: HANDLE) -> Step {
    let mut ov = OVERLAPPED { hEvent: io_event, ..Default::default() };
    // SAFETY: `ov` stays here until the operation has finished (finish waits for it, also when cancelled).
    unsafe {
        let _ = ResetEvent(io_event);
        match ConnectNamedPipe(pipe.0, Some(&mut ov)) {
            Ok(()) => Step::Done(0),
            Err(e) if code(&e) == ERROR_PIPE_CONNECTED => Step::Done(0),
            Err(e) if code(&e) == ERROR_IO_PENDING => finish(pipe, &mut ov, stop, None),
            Err(e) if code(&e) == ERROR_NO_DATA => Step::Left,
            Err(_) => Step::Failed,
        }
    }
}

/// The client's message: one read of at most 16 bytes, as 1.7.17's server reads (start.py's said). None: stopped.
fn read_message(pipe: &Handle, io_event: HANDLE, stop: HANDLE, silence: Duration) -> Option<Heard> {
    let mut buf = [0u8; READ_AT_MOST];
    let mut ov = OVERLAPPED { hEvent: io_event, ..Default::default() };
    // SAFETY: `buf` and `ov` stay here until the read has finished (finish waits for it, also when cancelled).
    let step = unsafe {
        let _ = ResetEvent(io_event);
        match ReadFile(pipe.0, Some(&mut buf), None, Some(&mut ov)) {
            Ok(()) => {
                let mut n = 0;
                match GetOverlappedResult(pipe.0, &ov, &mut n, false) {
                    Ok(()) => Step::Done(n),
                    Err(_) => Step::Failed,
                }
            }
            Err(e) if code(&e) == ERROR_IO_PENDING => finish(pipe, &mut ov, stop, Some(silence)),
            Err(_) => Step::Failed, // (ERROR_BROKEN_PIPE: it left without a word)
        }
    };
    match step {
        Step::Stop => None,
        Step::Done(n) if n > 0 => {
            let got = &buf[..n as usize];
            Some(heard(got).map_or_else(|| Heard::Other(got.to_vec()), Heard::Word))
        }
        _ => Some(Heard::Nothing),
    }
}

/// Waits for a pending operation, the stop event or the time limit. On a stop or the limit the operation is
/// cancelled and waited for: Windows writes into `ov` (and the read's buffer) until it says the operation is over.
///
/// # Safety
/// `ov` is the OVERLAPPED of an operation pending on `pipe`.
unsafe fn finish(pipe: &Handle, ov: &mut OVERLAPPED, stop: HANDLE, limit: Option<Duration>) -> Step {
    let wait = limit.map_or(INFINITE, ms);
    let mut n = 0u32;
    // SAFETY: the caller's promise; every path waits for the operation's end.
    unsafe {
        let woke = WaitForMultipleObjects(&[ov.hEvent, stop], false, wait);
        if woke == WAIT_OBJECT_0 {
            return match GetOverlappedResult(pipe.0, ov, &mut n, false) {
                Ok(()) => Step::Done(n),
                Err(_) => Step::Failed,
            };
        }
        let _ = CancelIoEx(pipe.0, Some(ov));
        let done = GetOverlappedResult(pipe.0, ov, &mut n, true).is_ok();
        if woke.0 == WAIT_OBJECT_0.0 + 1 {
            Step::Stop
        } else if done {
            Step::Done(n) // (it came just as the time ran out)
        } else {
            Step::Failed
        }
    }
}

fn instance(path: &[u16], security: &Security) -> io::Result<Handle> {
    let sa = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: security.0.0,
        bInheritHandle: false.into(),
    };
    // SAFETY: plain call; `sa` and its descriptor outlive it.
    let h = unsafe {
        CreateNamedPipeW(
            PCWSTR(path.as_ptr()),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            PIPE_UNLIMITED_INSTANCES,
            BUFFER,
            BUFFER,
            DEFAULT_WAIT_MS,
            Some(&sa),
        )
    };
    if h.is_invalid() { Err(io::Error::last_os_error()) } else { Ok(Handle(h)) }
}

/// The channel's security as Qt's UserAccessOption makes it (read back from Qt 6.11.2's pipe in this spike: the same
/// text): owner this user, group this user's primary group, and one right, all access for this user. Programs of
/// other Windows users can't open the channel.
struct Security(PSECURITY_DESCRIPTOR);

// SAFETY: a descriptor in memory of its own, only read after it is made.
unsafe impl Send for Security {}

impl Security {
    fn user_only() -> io::Result<Self> {
        let (user, group) = crate::user::user_and_group()?;
        let text = wide(&format!("O:{user}G:{group}D:(A;;FA;;;{user})"));
        let mut sd = PSECURITY_DESCRIPTOR::default();
        // SAFETY: plain call; Windows allocates the descriptor, freed on drop.
        unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorW(PCWSTR(text.as_ptr()), SDDL_REVISION_1, &mut sd, None)?
        };
        Ok(Self(sd))
    }
}

impl Drop for Security {
    fn drop(&mut self) {
        // SAFETY: allocated by Windows for this value only.
        unsafe {
            LocalFree(Some(HLOCAL(self.0.0)));
        }
    }
}
