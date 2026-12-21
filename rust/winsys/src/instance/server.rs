//! The one-copy channel's server: what the running copy listens on, made as Qt's QLocalServer makes it on Windows
//! with UserAccessOption (start.py), so 1.7.17's own client finds it and is answered.
//!
//! One thread reads every client on its own, as Qt's server does: a program that connects and says nothing holds only
//! its own pipe instance, so the next start's "show" is read at once (1.7.17's client gives it 500 ms; a word not read
//! by then is lost while that start still ends with 0). One instance always waits for the next client: a new one is
//! made as soon as a client is on it, before that client is read, so the channel's name never goes while the copy runs
//! (a second start that found no name would start a second copy). What clients say is heard in the order they came.
//! (Qt keeps about 50 instances waiting, measured in spike S5; one is enough here, as each client is taken as soon as
//! it comes.) The server's thread ends only when stopped: when Windows won't make a new instance, a used one is made
//! to wait again, or the making is tried again 50 ms later; the first such failure of a run is logged.

use std::io;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{
    ERROR_IO_INCOMPLETE, ERROR_IO_PENDING, ERROR_NO_DATA, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, LocalFree, WAIT_FAILED,
    WAIT_OBJECT_0, WIN32_ERROR,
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

use super::names::{Channel, READ_AT_MOST, Word, heard};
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
/// connecting (it checks the server's user first), so this only frees the instance of a program that connects and
/// says nothing (an estimate with a wide margin, not measured).
pub const SILENCE: Duration = Duration::from_secs(5);

/// The most clients read at the same time: Windows waits on at most 64 handles at once (MAXIMUM_WAIT_OBJECTS), and
/// the server waits on its stop and the waiting instance too. More clients wait their turn on the waiting instance:
/// only programs of the user's that connect and say nothing could ever be this many at once.
const CLIENTS_AT_ONCE: usize = 62;

/// After a failure nothing explains, no new wait for a client before this much later, so a fault that comes back
/// can't keep the CPU busy.
const PAUSE: Duration = Duration::from_millis(50);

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
    let first = Parts::make(&path, &security)?;
    // SAFETY: plain call; the event is owned (manual reset: every waiting thread sees it).
    let stop = unsafe { Handle(CreateEventW(None, true, false, None)?) };
    let stop_seen = RawHandle(stop.0);
    let thread = std::thread::Builder::new().name("one-copy channel".to_owned()).spawn(move || {
        let mut serving = Serving {
            path: &path,
            security: &security,
            silence,
            on_heard,
            waiting: Some(Instance::new(first)),
            clients: Vec::new(),
            calm_until: None,
            logged: std::cell::Cell::new(false),
        };
        serving.run(stop_seen);
    })?;
    Ok(Server { stop, thread: Some(thread) })
}

/// The stop event as the server's thread sees it: the Server owns it and joins the thread before closing it.
struct RawHandle(HANDLE);
// SAFETY: see above; a kernel handle may be waited on from any thread.
unsafe impl Send for RawHandle {}

/// The server's thread: the instance that waits for the next client, and the clients being read.
struct Serving<'a, F> {
    path: &'a [u16],
    security: &'a Security,
    silence: Duration,
    on_heard: F,
    /// The instance the next client connects to (none only while Windows refuses to make one: tried again).
    waiting: Option<Instance>,
    /// The clients being read, in the order they came.
    clients: Vec<Client>,
    /// After a failure nothing explains: no new wait for a client before then.
    calm_until: Option<Instant>,
    /// A failure was logged already (one line per run, not one every 50 ms).
    logged: std::cell::Cell<bool>,
}

struct Client {
    instance: Instance,
    /// When its silence ends.
    until: Instant,
    /// How its read ended, when that was known as it was taken (it came and left; its word was there already).
    ended: Option<Ended>,
}

impl<F: FnMut(Heard)> Serving<'_, F> {
    fn run(&mut self, stop: RawHandle) {
        loop {
            self.hear_clients();
            self.take_clients();
            if self.wait(stop.0) {
                return; // (the instances are dropped with self: each cancels what it waits for, then closes)
            }
        }
    }

    /// Each client whose read has ended, or whose silence has, is let go and heard, in the order they came. Its
    /// instance is closed, or kept to wait for the next client when no new instance could be made.
    fn hear_clients(&mut self) {
        let now = Instant::now();
        let mut i = 0;
        while i < self.clients.len() {
            let c = &mut self.clients[i];
            let ended =
                c.ended.take().or_else(|| c.instance.poll()).or_else(|| (now >= c.until).then(|| c.instance.cancel()));
            let Some(ended) = ended else {
                i += 1;
                continue;
            };
            let c = self.clients.remove(i);
            let said = c.instance.heard(ended);
            if self.waiting.is_none() {
                self.waiting = self.renewed(Some(c.instance));
            } else {
                drop(c.instance);
            }
            (self.on_heard)(said);
        }
    }

    /// The waiting instance waits for a client; each client on it is taken: a new instance first, so the channel's
    /// name stays, then the client's read is started.
    fn take_clients(&mut self) {
        while self.clients.len() < CLIENTS_AT_ONCE {
            if self.calm_until.is_some_and(|t| Instant::now() < t) {
                return;
            }
            self.calm_until = None;
            if self.waiting.is_none() {
                self.waiting = self.renewed(None);
            }
            let Some(w) = self.waiting.as_mut() else {
                self.calm_until = Some(Instant::now() + PAUSE);
                return;
            };
            match if w.pending { w.poll() } else { w.connect() } {
                None => return, // (it waits)
                Some(Ok(_)) => self.take(None),
                // (a client that came and left before it was taken: it said nothing)
                Some(Err(e)) if e == ERROR_NO_DATA => self.take(Some(Err(e))),
                Some(Err(e)) => {
                    self.log(&format!("the wait for a client failed (Windows error {})", e.0));
                    let failed = self.waiting.take();
                    self.waiting = self.renewed(failed);
                    self.calm_until = Some(Instant::now() + PAUSE);
                }
            }
        }
    }

    fn take(&mut self, ended: Option<Ended>) {
        let Some(mut instance) = self.waiting.take() else { return };
        self.waiting = self.renewed(None);
        let ended = ended.or_else(|| instance.read());
        self.clients.push(Client { instance, until: Instant::now() + self.silence, ended });
    }

    /// Waits for something new: the stop, a client on the waiting instance, a client's message, the end of a silence
    /// or of a pause. True when stopped.
    fn wait(&self, stop: HANDLE) -> bool {
        let mut events = vec![stop];
        if self.clients.len() < CLIENTS_AT_ONCE
            && let Some(w) = self.waiting.as_ref().filter(|w| w.pending)
        {
            events.push(w.event.0);
        }
        events.extend(self.clients.iter().map(|c| c.instance.event.0));
        let now = Instant::now();
        let timeout = if self.clients.iter().any(|c| c.ended.is_some()) {
            0
        } else {
            let next = self.clients.iter().map(|c| c.until).chain(self.calm_until).min();
            next.map_or(INFINITE, |t| ms(t.saturating_duration_since(now)))
        };
        // SAFETY: plain call on handles this thread owns.
        let woke = unsafe { WaitForMultipleObjects(&events, false, timeout) };
        if woke == WAIT_FAILED {
            std::thread::sleep(PAUSE); // (not seen: every handle is this thread's own; no busy loop if it happens)
        }
        woke == WAIT_OBJECT_0
    }

    /// The instance for the next client: a new one, made before `old` (a used one) goes; else `old`, disconnected
    /// from its client to wait again; else none for now.
    fn renewed(&self, old: Option<Instance>) -> Option<Instance> {
        match Parts::make(self.path, self.security) {
            Ok(parts) => Some(Instance::new(parts)),
            // SAFETY: plain call; nothing is pending on `old`.
            Err(e) => {
                self.log(&format!("Windows made no new instance of it ({e})"));
                old.filter(|o| !o.pending && unsafe { DisconnectNamedPipe(o.pipe.0) }.is_ok())
            }
        }
    }

    fn log(&self, what: &str) {
        if !self.logged.replace(true) {
            base::log::say(&format!("One-copy channel: {what}; tried again"));
        }
    }
}

/// How an operation on an instance ended: the bytes it moved, or Windows' error.
type Ended = Result<u32, WIN32_ERROR>;

/// A new pipe instance and its event, not used yet (they go to the server's thread).
struct Parts {
    pipe: Handle,
    event: Handle,
}

impl Parts {
    fn make(path: &[u16], security: &Security) -> io::Result<Parts> {
        let pipe = pipe_instance(path, security)?;
        // SAFETY: plain call; the event is owned (manual reset, as overlapped I/O wants).
        let event = unsafe { Handle(CreateEventW(None, true, false, None)?) };
        Ok(Parts { pipe, event })
    }
}

/// A pipe instance with the one operation that may be pending on it: the wait for a client, or the read of what the
/// client says. What Windows writes into until the operation is over (the OVERLAPPED, the bytes read) is boxed, so it
/// stays in place when the instance moves; dropping an instance cancels its operation and waits for that first.
struct Instance {
    pipe: Handle,
    event: Handle,
    ov: Box<OVERLAPPED>,
    bytes: Box<[u8; READ_AT_MOST]>,
    pending: bool,
}

impl Instance {
    fn new(parts: Parts) -> Self {
        let ov = Box::new(OVERLAPPED { hEvent: parts.event.0, ..Default::default() });
        Self { pipe: parts.pipe, event: parts.event, ov, bytes: Box::new([0; READ_AT_MOST]), pending: false }
    }

    /// Starts the wait for a client: how it ended when it did at once (a client is on it already, or came and left),
    /// else None (it waits).
    fn connect(&mut self) -> Option<Ended> {
        self.fresh();
        // SAFETY: `ov` is boxed and stays until the operation is over (Drop waits for it).
        match unsafe { ConnectNamedPipe(self.pipe.0, Some(&mut *self.ov)) } {
            Ok(()) => Some(Ok(0)),
            Err(e) if code(&e) == ERROR_PIPE_CONNECTED => Some(Ok(0)),
            Err(e) => self.started(code(&e)),
        }
    }

    /// Starts the read of the client's message: one read of at most 16 bytes, as 1.7.17's server reads (start.py's
    /// said). How it ended when it did at once (the word was there; the client has gone), else None.
    fn read(&mut self) -> Option<Ended> {
        self.fresh();
        // SAFETY: `ov` and the bytes are boxed and stay until the read is over (Drop waits for it).
        match unsafe { ReadFile(self.pipe.0, Some(&mut self.bytes[..]), None, Some(&mut *self.ov)) } {
            Ok(()) => {
                self.pending = true; // (done already: poll reads its count from `ov`)
                self.poll()
            }
            Err(e) => self.started(code(&e)),
        }
    }

    fn fresh(&mut self) {
        *self.ov = OVERLAPPED { hEvent: self.event.0, ..Default::default() };
        // SAFETY: the instance's own event, with nothing pending on it.
        unsafe {
            let _ = ResetEvent(self.event.0);
        }
    }

    fn started(&mut self, e: WIN32_ERROR) -> Option<Ended> {
        if e == ERROR_IO_PENDING {
            self.pending = true;
            None
        } else {
            Some(Err(e))
        }
    }

    /// How the pending operation ended, once it has; None while it runs.
    fn poll(&mut self) -> Option<Ended> {
        self.result(false)
    }

    /// The pending operation cancelled and waited for: Windows writes into `ov` and the bytes until it says the
    /// operation is over. It may have ended just before (a word that came as the silence ended is still heard).
    fn cancel(&mut self) -> Ended {
        if self.pending {
            // SAFETY: the instance's own pending operation.
            unsafe {
                let _ = CancelIoEx(self.pipe.0, Some(&*self.ov));
            }
        }
        self.result(true).unwrap_or(Err(ERROR_IO_INCOMPLETE))
    }

    fn result(&mut self, wait: bool) -> Option<Ended> {
        if !self.pending {
            return None;
        }
        let mut n = 0;
        // SAFETY: `ov` is the pending operation's.
        match unsafe { GetOverlappedResult(self.pipe.0, &*self.ov, &mut n, wait) } {
            Err(e) if code(&e) == ERROR_IO_INCOMPLETE => None,
            r => {
                self.pending = false;
                Some(r.map(|()| n).map_err(|e| code(&e)))
            }
        }
    }

    /// What the client said, from how its read ended.
    fn heard(&self, ended: Ended) -> Heard {
        match ended {
            Ok(n) if n > 0 => {
                let got = &self.bytes[..n as usize];
                heard(got).map_or_else(|| Heard::Other(got.to_vec()), Heard::Word)
            }
            _ => Heard::Nothing,
        }
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        if self.pending {
            let _ = self.cancel();
        }
    }
}

fn pipe_instance(path: &[u16], security: &Security) -> io::Result<Handle> {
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
        let (user, group) = super::user::user_and_group()?;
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
