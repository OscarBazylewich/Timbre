//! Bringing AutoEQ Local's files in, once (tests\eq\test_bring_over.py, ported): AutoEQ Local found beside the
//! program, nothing brought while Timbre's EQ part has settings of its own, its files copied in (the settings
//! last) but not its logs or the rig builds' download cache, a file already here kept, and only once; its record of
//! where each file came from added to the app's (the app's own kept); and never on a test's data folder alone. Also
//! the bring-over's parts of tests\eq\test_more_inputs_hostile.py (a folder link that goes round, files of another
//! form) and test_files_survive.py (a power cut in the middle).
//!
//! The places are worked out for a copy of the app in the test's own folder, with AutoEQ Local beside it (1.7.17's
//! test ran its steps in a Python of its own, because its paths were fixed as the EQ part loaded).

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use base::files;
use base::places::{Env, Facts, Places};
use base::pyjson::{self, Value};
use common::{TickClock, junction};
use store::bring_over::{self, Destinations};
use store::history::History;
use testkit::{checks, saved_under_cut, session};

fn write(path: &Path, text: &str) {
    files::make_folder(path.parent().unwrap()).unwrap();
    files::write_atomic(path, text.as_bytes()).unwrap();
}

/// The places of a copy of the app run from `top` (not installed), with these stand-in variables.
fn places_of(top: &Path, vars: &[(&str, PathBuf)], unset: &[&str]) -> Places {
    let mut env: Env = session().env();
    for (k, p) in vars {
        env.set(k, &p.to_string_lossy());
    }
    for k in unset {
        env.remove(k);
    }
    let program = top.to_string_lossy().into_owned();
    Places::work_out(&Facts {
        env: &env,
        program: &program,
        installed: false,
        test_build: false,
        chosen: None,
        documents: None,
        beside: &|_| false,
        old_name: false,
    })
}

fn relative(done: &[PathBuf], top: &Path) -> Vec<String> {
    done.iter().map(|p| p.strip_prefix(top).map(|r| r.to_string_lossy().into_owned()).unwrap_or_default()).collect()
}

/// The chain of 1.7.17's three steps, in order, on a copy of the app with a stand-in AutoEQ Local beside it.
#[test]
fn brought_once() {
    let mut c = checks();
    let base = session().folder("bring over chain");
    let top = base.join("Timbre");
    let places = places_of(&top, &[("AUTOEQSTUDIO_ROOT", top.clone()), ("AUTOEQSTUDIO_DATA", top.join("data"))], &[]);
    // a fake AutoEQ Local beside it, with what it keeps
    let src = base.join("AutoEQ Local");
    for (rel, text) in [
        (r"data\settings.json", r#"{"mode": "best_fit"}"#),
        (r"data\history.json", "[]"),
        (r"data\listen.json", "{}"),
        (r"data\app.log", "log"),
        (r"data\cache\databases.json", r#"{"local": 1}"#),
        (r"data\cache\timing.json", "{}"),
        (r"data\cache\rig-build\x.json", "{}"),
        (r"inputs\target\T.csv", "20 0"),
        (r"output\My EQ - filters.txt", "x"),
        (r"downloads\site\M L.txt", "20 0"),
    ] {
        write(&src.join(rel), text);
    }
    write(&places.cache.join("databases.json"), r#"{"studio": 1}"#);
    write(&places.eq_settings, "{}");
    let found = places.autoeq_local();
    let needed = bring_over::needed(&places);
    let brought = bring_over::bring_over(&places).unwrap();
    // (paths compared the long way on both sides, never as text)
    c.check(
        "studio: AutoEQ Local is found beside it; nothing brought while it has its own settings",
        found.as_ref().is_some_and(|f| base::guard::long_path(f) == base::guard::long_path(&src))
            && !needed
            && brought.is_empty(),
        &(found, needed, brought),
    );
    // (the earlier step's own files gone: as on a first use)
    for p in [&places.eq_settings, &places.eq_data.join("history.json"), &places.eq_data.join("listen.json")] {
        if p.exists() {
            files::remove_file(p).unwrap();
        }
    }
    let done = relative(&bring_over::bring_over(&places).unwrap(), &top);
    let kept = files::read(&places.cache.join("databases.json")).unwrap_or_default();
    let mut sorted = done.clone();
    sorted.sort();
    let mut wanted = vec![
        r"data\eq\cache\timing.json",
        r"Targets\T.csv",
        r"Saved EQs\My EQ - filters.txt",
        r"downloads\site\M L.txt",
        r"data\eq\history.json",
        r"data\eq\listen.json",
        r"data\eq\settings.json",
    ];
    wanted.sort();
    c.check(
        "studio: AutoEQ Local's files are copied in (settings last), its logs and the rig builds' cache aren't, and a \
         file already here is kept",
        sorted == wanted
            && done.last().is_some_and(|d| d.ends_with("settings.json"))
            && kept == r#"{"studio": 1}"#
            && src.join(r"data\settings.json").is_file(),
        &done,
    );
    let again = bring_over::bring_over(&places).unwrap();
    c.check("studio: brought once", again.is_empty() && !bring_over::needed(&places), &again);
    c.check(
        "studio: the message after a bring-over, as 1.7.17 says it",
        bring_over::imported_words(7)
            == "Imported 7 files from AutoEQ Local. Your original AutoEQ Local files were kept.",
        &bring_over::imported_words(7),
    );
}

#[test]
fn records_merged_never_on_a_test_data_folder_alone() {
    let mut c = checks();
    // #66, #67: the bring-over: never into the real folders on a test's data folder alone; sources.json merged
    let d = session().folder("bring over merge");
    let (a, b) = (d.join("a.json"), d.join("b.json"));
    write(&a, r#"{"x.txt": {"site": "A"}, "y.txt": {"site": "B"}}"#);
    write(&b, r#"{"y.txt": {"site": "mine"}}"#);
    let mut done = Vec::new();
    bring_over::merge_sources(&a, &b, &mut done);
    let merged = files::read_json(&b).map(|m| pyjson::dumps(&m, &pyjson::Style::COMPACT)).unwrap_or_default();
    // (AutoEQ Local beside the program, as it would be found; only the data folder moved, as a test's)
    let top = d.join("Timbre");
    write(&d.join(r"AutoEQ Local\data\settings.json"), "{}");
    let places = places_of(&top, &[("AUTOEQSTUDIO_DATA", top.join("data"))], &["AUTOEQSTUDIO_ROOT"]);
    let blocked = !bring_over::needed(&places) && places.autoeq_local().is_some();
    c.check(
        "review: bring-over adds AutoEQ Local's file records to the app's (keeps its own); never on a test's data folder \
         alone",
        merged == r#"{"y.txt": {"site": "mine"}, "x.txt": {"site": "A"}}"# && blocked,
        &(merged, blocked),
    );
    let installed = Places::work_out(&Facts {
        env: &session().env(),
        program: &top.to_string_lossy(),
        installed: true,
        test_build: false,
        chosen: None,
        documents: None,
        beside: &|_| true,
        old_name: false,
    });
    c.check(
        "bring over: an installed copy never brings AutoEQ Local's files over (it starts fresh)",
        !bring_over::needed(&installed) && bring_over::bring_over(&installed).is_ok_and(|d| d.is_empty()),
        &(),
    );
}

#[test]
fn autoeq_local_brought_over_with_a_folder_link_and_odd_files() {
    let mut c = checks();
    // (a junction back to a folder above made the walk go round; files of another form are copied and then read by
    // readers that check them: History's, the search's cache, the settings)
    let base = session().folder("bring over link");
    let src = base.join("AutoEQ Local");
    let target = src.join("inputs").join("target");
    write(&target.join("T.csv"), "20,0\n");
    write(&src.join(r"data\history.json"), r#"[{"key": ["a"]}, 5]"#);
    write(&src.join(r"data\settings.json"), &"[".repeat(50_000));
    write(&src.join(r"data\cache\library.json"), "[1, 2]");
    let link = target.join("loop");
    let linked = junction(&src, &link);
    let dest = base.join("studio");
    let to = Destinations {
        eq_data: dest.join("data"),
        cache: dest.join("data").join("cache"),
        sources: dest.join("inputs").join("sources.json"),
        folders: vec![(r"inputs\target", dest.join("Targets"))],
    };
    let done = bring_over::bring_over_from(&src, &to);
    if linked {
        files::remove_tree(&link).unwrap();
    }
    let mut copied = relative(done.as_deref().unwrap_or_default(), &dest);
    copied.sort();
    c.check(
        "bring over: AutoEQ Local's files are copied once each into the app's folders, no folder link followed",
        linked
            && copied == [r"Targets\T.csv", r"data\cache\library.json", r"data\history.json", r"data\settings.json"]
            && src.join("inputs").join("target").join("T.csv").is_file(),
        &(linked, copied),
    );
    let history = History::new(dest.join("data").join("history.json"), Arc::new(TickClock::new()));
    let read = history.entries();
    // (the search's cache of another form read as none: library's (R11) part of this check)
    c.check(
        "bring over: the copied files of another form are read as empty, no error",
        matches!(&read, Ok(e) if e.is_empty()),
        &read,
    );
}

#[test]
fn autoeq_locals_files_brought_over_through_a_power_cut() {
    let mut c = checks();
    let base = session().folder("bring over cut");
    let src = base.join("AutoEQ Local");
    write(&src.join(r"inputs\target\T.csv"), "20,0\n");
    write(&src.join(r"data\history.json"), "[]");
    let dest = base.join("studio");
    files::make_folder(&dest).unwrap();
    let to = Destinations {
        eq_data: dest.join("data"),
        cache: dest.join("data").join("cache"),
        sources: dest.join("inputs").join("sources.json"),
        folders: vec![(r"inputs\target", dest.join("Targets"))],
    };
    let cut = saved_under_cut(&dest, || bring_over::bring_over_from(&src, &to).map(|_| ()));
    c.check(
        "bring over: a power cut in the middle leaves no half copy, and it is done again at the next start",
        cut.changed.is_empty() && cut.left.is_empty(),
        &cut,
    );
    let done = bring_over::bring_over_from(&src, &to).unwrap();
    let t = files::read(&dest.join("Targets").join("T.csv")).unwrap_or_default();
    c.check(
        "bring over: the next start brings the files whole",
        done.len() == 2 && t.replace("\r\n", "\n") == "20,0\n",
        &done,
    );
    let read = files::read_json(&to.eq_data.join("history.json"));
    c.check("bring over: History brought over reads as it was", read == Some(Value::List(Vec::new())), &read);
}
