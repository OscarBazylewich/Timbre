//! What Windows says for the places: the stand-in variables first (Windows isn't asked for a folder they name),
//! Equalizer APO's folders read as paths.apo_folders read them (the fixture's "apo_folders", over a stand-in
//! registry), and Windows' own Documents and Downloads, read only.

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use base::places::{Env, Facts, Places, System};
use common::*;
use testkit::checks;
use winsys::folders::{APO_KEY, KnownFolder, WindowsSystem, known_folder};
use winsys::registry::{Hive, REG_EXPAND_SZ, StandIn, sz_bytes};

static ASKED: AtomicUsize = AtomicUsize::new(0);

fn counted(which: KnownFolder) -> Option<String> {
    ASKED.fetch_add(1, Ordering::SeqCst);
    Some(format!(r"Q:\Windows says\{which:?}"))
}

#[test]
fn the_stand_in_variables_first() {
    let mut c = checks();
    let with = Env::from_pairs([("AUTOEQSTUDIO_DOCUMENTS", r"Q:\Docs"), ("AUTOEQSTUDIO_DOWNLOADS", r"Q:\Down")]);
    let system = WindowsSystem::with_asker(&with, Arc::new(StandIn::new()), counted);
    let before = ASKED.load(Ordering::SeqCst);
    let stood_in = (system.documents(), system.downloads(), ASKED.load(Ordering::SeqCst) - before);
    let without = WindowsSystem::with_asker(&Env::default(), Arc::new(StandIn::new()), counted);
    let asked = (without.documents(), without.downloads());
    c.check(
        "places: Documents and Downloads from the stand-in variables when they are set, and Windows not asked; else \
         from Windows",
        stood_in == (Some(r"Q:\Docs".into()), Some(r"Q:\Down".into()), 0)
            && asked == (Some(r"Q:\Windows says\Documents".into()), Some(r"Q:\Windows says\Downloads".into())),
        &(stood_in, asked),
    );
}

#[test]
fn equalizer_apo_s_folders_as_1717_read_them() {
    let mut c = checks();
    let mut wrong = Vec::new();
    for case in list(part("apo_folders")) {
        let r = StandIn::new();
        if let Some(values) = case.get("values").and_then(|v| v.as_dict()) {
            r.make_key(Hive::LocalMachine, APO_KEY);
            for (name, v) in values {
                let l = list(v);
                let kind = if text(&l[0]) == "expand_sz" { REG_EXPAND_SZ } else { winsys::registry::REG_SZ };
                r.put(Hive::LocalMachine, APO_KEY, name, kind, &sz_bytes(text(&l[1])));
            }
        }
        let env = Env::default();
        let system = WindowsSystem::with_asker(&env, Arc::new(r), counted);
        let beside = |_: &str| false;
        let places = Places::work_out(&Facts {
            env: &env,
            program: r"Q:\Programs\Timbre",
            installed: true,
            test_build: false,
            chosen: None,
            documents: None,
            beside: &beside,
            old_name: false,
        });
        let got = places
            .apo_folders(&system)
            .map(|(i, c)| (i.to_string_lossy().into_owned(), c.to_string_lossy().into_owned()));
        let want = case
            .get("install")
            .and_then(|i| i.as_str())
            .map(|i| (i.to_owned(), text(case.get("config").unwrap()).to_owned()));
        if got != want {
            wrong.push((text(case.get("case").unwrap()).to_owned(), got, want));
        }
    }
    c.check(
        "places: Equalizer APO's install and config folders from its registry key as paths.apo_folders read them (the \
         config folder in its install folder when ConfigPath is missing; none without InstallPath or the key)",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn windows_known_folders_are_read() {
    let mut c = checks();
    // (read only: where Windows keeps this user's folders; nothing is opened)
    let (docs, down) = (known_folder(KnownFolder::Documents), known_folder(KnownFolder::Downloads));
    let absolute = |p: &Option<String>| p.as_deref().is_some_and(|p| base::ntpath::splitroot(p).1 == "\\");
    c.check(
        "places: Windows says where this user's Documents and Downloads are (full paths)",
        absolute(&docs) && absolute(&down),
        &(docs, down),
    );
}
