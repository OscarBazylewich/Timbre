//! AutoEQ Studio's web access (app\net.py and eq\databases.py's _get, _open, _OPENER and _WebRedirects): one switch,
//! Online / Offline, for the whole app (Settings' tick box "Offline: use only the data on this PC"), and the one
//! client that fetches anything from the internet, so nothing can slip past the switch or the limits:
//!
//! - Offline, nothing goes out: `check` and `get` refuse before any connection, saying how to go online.
//! - Web addresses only (http and https), also at each redirect a site sends (a config's file://server/share/ made
//!   Windows connect to that server and send the user's login).
//! - 20 s for each wait for the server, 90 s for a whole file (a server that sent a byte every 19 s kept a list's
//!   loading busy for days), 20 MB a file.
//! - The app names itself: User-Agent "AutoEQ-Studio/<version> (personal EQ tool)".
//! - An answer of the server that is no page (HTTP 401, 403, 404 …) keeps its number, so a download can tell a
//!   refusal from a missing file.
//! - Every switch starts offline; the app sets the saved one as it starts.
//! - Each request goes through the proxy 1.7.17's urllib took for its address: the environment's proxy variables,
//!   else Windows' proxy setting, with their lists of addresses reached without it (`proxy`).
//! - While the tests' write guard is on (a test, or a test copy of the app), the web client connects to this PC only
//!   and through no proxy (a connection it refuses fails the test that tried, at its end, as a refused write does);
//!   tests use `StandIn`, which serves recorded answers, or a server on 127.0.0.1.
//!
//! `url` takes addresses apart and joins them as Python's urllib.parse did, so the addresses made from a site's own
//! words are 1.7.17's.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub mod proxy;
mod stand_in;
pub mod url;
mod web;

pub use proxy::{Proxies, Way, WindowsProxy};
pub use stand_in::{Answer, StandIn};
pub use web::Web;

/// What every refusal while offline says, after what wanted the internet (net.check's words).
pub const OFFLINE: &str = "Offline. Untick Offline in Settings to download.";
/// A link to a website clicked while offline: said in the window's line.
pub const OFFLINE_WEBSITES: &str = "Offline: untick Offline in Settings to open websites";

/// The User-Agent of every request: the app names itself.
pub fn user_agent(version: &str) -> String {
    format!("AutoEQ-Studio/{version} (personal EQ tool)")
}

/// The limits of one fetch.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    /// Each wait for the server: to connect, and for each piece of the answer.
    pub wait: Duration,
    /// The whole file, from the request to its last byte.
    pub total: Duration,
    /// The most bytes a file may have.
    pub size: usize,
}

impl Default for Limits {
    /// The app's: 20 s a wait, 90 s a file, 20 MB.
    fn default() -> Limits {
        Limits { wait: Duration::from_secs(20), total: Duration::from_secs(90), size: 20_000_000 }
    }
}

impl Limits {
    /// The default limits with a wait of `seconds` (AutoEq's file tree from GitHub: 60 s).
    pub fn waiting(seconds: u64) -> Limits {
        Limits { wait: Duration::from_secs(seconds), ..Limits::default() }
    }

    /// "the site took over 90 s to send the file" (the total as Python printed it: 90, 0.3).
    pub fn too_slow(&self) -> String {
        let secs = self.total.as_secs_f64();
        let shown =
            if secs.fract() == 0.0 { format!("{}", self.total.as_secs()) } else { base::pyjson::float_repr(secs) };
        format!("the site took over {shown} s to send the file")
    }

    /// "file is too large (over 20 MB)".
    pub fn too_large(&self) -> String {
        format!("file is too large (over {} MB)", self.size / 1_000_000)
    }
}

/// A page or file fetched: its text (read as UTF-8, any bytes that aren't left out, as 1.7.17 read them) and the
/// address it came from in the end, after any redirect.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub text: String,
    pub url: String,
}

/// What kind of failure a fetch met.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The app is offline: nothing went out.
    Offline,
    /// The address is no web address (nothing was opened).
    NotWeb,
    /// The tests' guard refused a host that isn't this PC (nothing was opened).
    Guard,
    /// The server answered with this HTTP status instead of the page (401 and 403: it refuses other programs).
    Status(u16),
    /// Anything else: the connection, a redirect to an address that is no web page, a time or size limit.
    Failed,
}

/// A fetch that failed: its kind and the words Sources shows for it (as 1.7.17 said them).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetError {
    pub kind: Kind,
    pub words: String,
}

impl NetError {
    pub fn new(kind: Kind, words: impl Into<String>) -> NetError {
        NetError { kind, words: words.into() }
    }

    /// The HTTP status the server answered with, if that was the failure.
    pub fn status(&self) -> Option<u16> {
        match self.kind {
            Kind::Status(code) => Some(code),
            _ => None,
        }
    }
}

impl std::fmt::Display for NetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.words)
    }
}

impl std::error::Error for NetError {}

/// Who fetches a web address: `Web` (the internet), or `StandIn` in tests.
pub trait Fetch: Send + Sync {
    /// The page at `url` (a web address, checked already) within the limits, sending this User-Agent.
    fn get(&self, url: &str, limits: &Limits, user_agent: &str) -> Result<Page, NetError>;
}

type Listener = dyn Fn(bool) -> bool + Send + Sync;

struct Inner {
    offline: AtomicBool,
    listeners: Mutex<Vec<(u64, Arc<Listener>)>>,
    next_listener: AtomicU64,
    fetcher: Arc<dyn Fetch>,
    user_agent: String,
}

/// The switch and the client, shared by every part of the app (a clone is the same switch).
#[derive(Clone)]
pub struct Net(Arc<Inner>);

impl Net {
    /// The internet, for the app of this version (its User-Agent), through the proxy the environment's variables name
    /// (Windows' proxy setting too: `with_windows_proxy`). Offline at first, whatever the tests' guard says, so a
    /// switch nobody has set reaches nothing: the app sets the saved one as it starts (`set_offline`).
    pub fn new(version: &str) -> Net {
        Net::with_windows_proxy(version, WindowsProxy::default())
    }

    /// The internet through the proxy 1.7.17 took: the environment's proxy variables, else Windows' proxy setting
    /// (as winsys reads it from the registry: net never reads the registry). Offline at first, as `new`.
    pub fn with_windows_proxy(version: &str, windows: WindowsProxy) -> Net {
        Net::with_fetcher(version, Arc::new(Web::with_proxies(Proxies::of_this_process(windows))))
    }

    /// The switch with another fetcher (a test's StandIn). Offline at first, as `new`.
    pub fn with_fetcher(version: &str, fetcher: Arc<dyn Fetch>) -> Net {
        Net(Arc::new(Inner {
            offline: AtomicBool::new(true),
            listeners: Mutex::new(Vec::new()),
            next_listener: AtomicU64::new(0),
            fetcher,
            user_agent: user_agent(version),
        }))
    }

    pub fn offline(&self) -> bool {
        self.0.offline.load(Ordering::SeqCst)
    }

    /// Online or offline for the whole app; each listener is told when it changes. No message: the tick box shows
    /// it.
    pub fn set_offline(&self, on: bool) {
        if self.0.offline.swap(on, Ordering::SeqCst) == on {
            return;
        }
        // (told outside the lock: a listener may ask the switch, or listen, again)
        let listeners: Vec<(u64, Arc<Listener>)> = self.0.listeners.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let gone: Vec<u64> = listeners.iter().filter(|(_, f)| !f(on)).map(|(id, _)| *id).collect();
        if !gone.is_empty() {
            self.0.listeners.lock().unwrap_or_else(|e| e.into_inner()).retain(|(id, _)| !gone.contains(id));
        }
    }

    /// `f(offline)` called at each change of the switch, until it answers false (a window that's gone is let go).
    pub fn on_change(&self, f: impl Fn(bool) -> bool + Send + Sync + 'static) {
        let id = self.0.next_listener.fetch_add(1, Ordering::SeqCst);
        self.0.listeners.lock().unwrap_or_else(|e| e.into_inner()).push((id, Arc::new(f)));
    }

    /// Before anything that needs the internet: Err while offline, with "<what>: Offline. Untick Offline in Settings
    /// to download." (the words alone without `what`).
    pub fn check(&self, what: Option<&str>) -> Result<(), NetError> {
        if !self.offline() {
            return Ok(());
        }
        let words = match what {
            Some(w) if !w.is_empty() => format!("{w}: {OFFLINE}"),
            _ => OFFLINE.to_owned(),
        };
        Err(NetError::new(Kind::Offline, words))
    }

    /// The User-Agent this switch's requests send.
    pub fn user_agent(&self) -> &str {
        &self.0.user_agent
    }

    /// A web address's text and the address it came from in the end: refused while offline, and for an address that
    /// is not http or https ("not a web address: …"), before anything is opened.
    pub fn get(&self, url: &str, limits: &Limits) -> Result<Page, NetError> {
        self.check(None)?;
        let scheme = url::scheme(url).map_err(|e| NetError::new(Kind::NotWeb, e))?;
        if scheme != "http" && scheme != "https" {
            return Err(NetError::new(Kind::NotWeb, format!("not a web address: {}", base::words::cut(url, 80))));
        }
        let page = self.0.fetcher.get(&unwrap(url), limits, &self.0.user_agent)?;
        if page.text.len() > limits.size {
            return Err(NetError::new(Kind::Failed, limits.too_large()));
        }
        Ok(page)
    }
}

/// The address a request is made for (urllib.request's unwrap): white space off both ends, and a "<URL:…>" wrapper
/// taken off.
fn unwrap(url: &str) -> String {
    let mut u = base::words::strip(url);
    if u.starts_with('<') && u.ends_with('>') && u.len() >= 2 {
        u = base::words::strip(&u[1..u.len() - 1]);
    }
    if let Some(rest) = u.strip_prefix("URL:") {
        u = base::words::strip(rest);
    }
    u.to_owned()
}
