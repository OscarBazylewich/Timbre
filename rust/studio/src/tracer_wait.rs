//! The wait for a picture from a website joined to the tracer (eq_page_files.py's _wait_done and
//! _picture_from_website): Find… asks the tracer what a new picture would replace, and the wait's picture goes into
//! the tracer, whose automatic read then starts. The app gives the windows' part (`Opens`).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};

use base::pyjson::{Dict, Value};

use crate::eq::Studio;
use crate::tracer_session::{Held, Session};
use crate::wait::{Captured, CapturedNotice, TracerHolds, TracerWork, WaitEntry, take_picture};

/// The windows' part once a picture came: the wait's window and the one that asked (`from`) close, and the tracer
/// opens or comes to the front.
pub trait Opens: Send + Sync {
    /// `notice` says that the picture is ready in the tracer (its taskbar button, the tray): for when another program
    /// is in use, once the tracer shows.
    fn tracer(&self, from: &str, notice: Box<dyn FnOnce() + Send>);
}

/// Your work in the tracer.
struct Holds(Weak<Studio>);

impl Holds {
    fn held(&self) -> Option<Held> {
        Session::of(&*self.0.upgrade()?).held()
    }
}

impl TracerWork for Holds {
    fn unadded_curves(&self) -> usize {
        match self.held() {
            Some(Held::Curve) => 1,
            Some(Held::Curves) => 2,
            Some(Held::Image) | None => 0,
        }
    }

    fn changed_picture(&self) -> bool {
        self.held() == Some(Held::Image)
    }
}

/// The entry as the tracer keeps it with its picture (its name, its website, what it is added as).
pub fn entry_dict(e: &WaitEntry) -> Dict {
    let text = |v: &str| Value::from(v.to_owned());
    [
        ("id", text(&e.id)),
        ("kind", text(&e.kind)),
        ("name", text(&e.name)),
        ("sub", text(&e.sub)),
        ("tag", text(&e.tag)),
        ("site", text(&e.site)),
        ("site_url", text(&e.site_url)),
        ("link", e.link.as_deref().map_or(Value::Null, text)),
        ("site_page", Value::from(e.site_page)),
        ("as", text(&e.as_kind)),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect()
}

struct IntoTracer {
    studio: Weak<Studio>,
    opens: Arc<dyn Opens>,
    notice: Arc<dyn Captured>,
}

impl Captured for IntoTracer {
    fn captured(&self, title: &str, message: &str) {
        let Some(studio) = self.studio.upgrade() else { return };
        let Some(got) = take_picture(&studio) else { return };
        Session::of(&studio).load_website(got.picture.rgb, got.jpeg, entry_dict(&got.entry));
        let (notice, title, message) = (self.notice.clone(), title.to_owned(), message.to_owned());
        self.opens.tracer(&got.from, Box::new(move || notice.captured(&title, &message)));
    }
}

#[derive(Default)]
struct Wired(AtomicBool);

/// Joins the wait to the tracer, once for a Studio (again: nothing). The notice put before (`CapturedNotice`) is the
/// one said.
pub fn wire(studio: &Arc<Studio>, opens: Arc<dyn Opens>) {
    if studio.part(|_| Wired::default()).0.swap(true, Ordering::SeqCst) {
        return;
    }
    struct Silent;
    impl Captured for Silent {
        fn captured(&self, _title: &str, _message: &str) {}
    }
    let notice = studio.part(|_| CapturedNotice(Arc::new(Silent))).0.clone();
    let studio_of = || Arc::downgrade(studio);
    studio.put(Arc::new(TracerHolds(Arc::new(Holds(studio_of())))));
    studio.put(Arc::new(CapturedNotice(Arc::new(IntoTracer { studio: studio_of(), opens, notice }))));
}
