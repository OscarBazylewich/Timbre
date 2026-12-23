//! `check download-all` on folders of the test's own, with a stand-in for the internet: what it gets, what it leaves
//! out, a second run, and its words. (1.7.17's checks of download_all.py: "list only" databases left out.)

use std::sync::{Arc, Mutex};
use std::time::Duration;

use base::files;
use base::places::{Env, Places};
use base::pyjson::{self, Value};
use check::cli::{DownloadOptions, parse_download_all};
use check::download_all::all;
use net::{Kind, Net, StandIn};
use testkit::{StandIns, checks, clock_at, session};

/// A whole curve of 80 points.
fn curve() -> String {
    (0..80).map(|i| format!("{:.2}\t{}\n", 20.0 * 1.1f64.powi(i), 80 + i % 5)).collect()
}

/// A database's record: its measurements by file name, two channels each.
fn record(site: &str, names: &[&str], time: f64) -> String {
    let items: Vec<String> = names
        .iter()
        .map(|n| format!(r#"{{"kind":"measurement","name":"{n}","sub":"","tag":"T","ref":{{"file":"{n}"}}}}"#))
        .collect();
    format!(
        r#""{site}":{{"time":{time},"v":{},"conf":{{"base":"{site}data/","samples":0,"channels":["L","R"]}},"items":[{}]}}"#,
        databases::LIST_VERSION,
        items.join(",")
    )
}

struct Run {
    code: Result<i32, String>,
    said: Vec<String>,
}

fn run(places: &Places, web: &Arc<StandIn>, only: &str, dry_run: bool) -> Run {
    let said = Mutex::new(Vec::new());
    let o = DownloadOptions { only: only.to_owned(), dry_run, help: false };
    let say = |line: &str| said.lock().unwrap().push(line.to_owned());
    let net = Net::with_fetcher("2.0.0", web.clone());
    let temporary = session().folder("download all, temporary").join("lists");
    let code = all(places, &temporary, net, clock_at(2026, 12, 19, 12, 0, 0), &o, Duration::ZERO, &say);
    assert!(!temporary.exists(), "the copy of the lists is still there");
    Run { code, said: said.into_inner().unwrap() }
}

fn downloaded(places: &Places) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(&places.downloads)
        .into_iter()
        .flatten()
        .flatten()
        .flat_map(|d| std::fs::read_dir(d.path()).into_iter().flatten().flatten())
        .map(|f| f.file_name().to_string_lossy().into_owned())
        .collect();
    out.sort();
    out
}

#[test]
fn every_curve_of_the_app_s_lists() {
    let mut c = checks();
    let top = session().folder("download all");
    let s = |name: &str| top.join(name).to_string_lossy().into_owned();
    let env = Env::from_pairs([
        ("APPDATA", s("roam")),
        ("LOCALAPPDATA", s("local")),
        ("AUTOEQSTUDIO_DOCUMENTS", s("docs")),
        ("USERPROFILE", s("home")),
    ]);
    let places = Places::of_installed(&env, &StandIns::default());
    let web = Arc::new(StandIn::new());
    let none = run(&places, &web, "", false);
    c.check(
        "download-all: with no lists on this PC it says what to do, and asks nothing of the internet",
        none.code.as_ref().is_err_and(|e| e.contains("Open Find… in Timbre while online")) && web.asked().is_empty(),
        &none.code,
    );

    // (three databases, their lists a year old: one whole, one that has a file missing, one that refuses)
    let old = clock_at(2025, 12, 19, 12, 0, 0);
    let time = base::clock::Clock::now(&*old).unix;
    let lists = places.cache.join("databases.json");
    let sites = ["https://one.example/", "https://two.example/", "https://three.example/"];
    // (one that you removed: its list stays in the file; and one address written in two ways)
    let (removed, twice) = ("https://removed.example/", "https://ONE.example");
    let text = [
        record(sites[0], &["Aria", "Gate"], time),
        record(sites[1], &["Blessing", "Gone"], time),
        record(sites[2], &["Refused", "Second"], time),
        record(removed, &["Not wanted"], time),
        record(twice, &["Aria", "Gate"], time),
    ];
    files::make_folder(&places.cache).unwrap();
    files::write_atomic(&lists, format!(r#"{{{}}}"#, text.join(",")).as_bytes()).unwrap();
    let settings = format!(r#"{{"databases":{{"extra":["{}","{twice}"]}}}}"#, sites.join("\",\""));
    files::make_folder(places.eq_settings.parent().unwrap()).unwrap();
    files::write_atomic(&places.eq_settings, settings.as_bytes()).unwrap();
    let kept = std::fs::read(&lists).unwrap();
    for (site, name) in [(sites[0], "Aria"), (sites[0], "Gate"), (sites[1], "Blessing")] {
        for side in ["L", "R"] {
            web.page(&format!("{site}data/{name}%20{side}.txt"), &curve());
        }
    }
    for side in ["L", "R"] {
        // (a file is looked for in the data folder and in measurements\ in it)
        for sub in ["", "measurements/"] {
            let refused = format!("{}data/{sub}Refused%20{side}.txt", sites[2]);
            web.fails(&refused, Kind::Status(403), "HTTP Error 403: Forbidden");
            let gone = format!("{}data/{sub}Gone%20{side}.txt", sites[1]);
            web.fails(&gone, Kind::Status(404), "HTTP Error 404: Not Found");
        }
    }
    let dry = run(&places, &web, "", true);
    c.check(
        "download-all: --dry-run counts the entries and their websites, and downloads nothing (lists of any age: a \
         refresh is the app's); a database that isn't on in Sources is left out, and one address counts once",
        dry.code == Ok(0)
            && dry.said[0].starts_with("6 entries in 3 databases; 0 left out")
            && dry.said[0].ends_with("6 to get, from 3 websites.")
            && dry.said.len() == 4
            && web.asked().is_empty()
            && !places.downloads.exists(),
        &(&dry.code, &dry.said, web.asked()),
    );

    let first = run(&places, &web, "", false);
    let log = files::read(&places.data.join("download_all.log")).unwrap_or_default();
    let asked = web.asked();
    c.check(
        "download-all: every entry's files are where the app's Use looks for them; an entry that failed is said and in \
         the log, and the others go on; a website that refuses is not asked for its next entry, and the log names the \
         entry that it refused",
        first.code == Ok(0)
            && downloaded(&places).len() == 6
            && places.downloads.join("one.example").join("Aria (T) L.txt").is_file()
            && first
                .said
                .iter()
                .any(|l| l.starts_with("Done: 3 entries downloaded or already there, 1 failed, 2 refused"))
            && log.lines().count() == 2
            && log.contains("Gone")
            && log.contains("Refused: its website refused the download")
            && !asked.iter().any(|a| a.contains("Second")),
        &(&first.code, &first.said, downloaded(&places), &log, &asked),
    );
    c.check("download-all: the lists file of the app is left as it is", std::fs::read(&lists).unwrap() == kept, &());

    let second = run(&places, &web, "", false);
    let new: Vec<String> = web.asked().split_off(asked.len());
    c.check(
        "download-all: a second run asks only for what failed (what is there is not fetched again), and leaves out the \
         website that refused a download less than 7 days ago",
        second.said[0].contains("; 2 left out") && !new.is_empty() && new.iter().all(|a| a.contains("Gone")),
        &(&second.said, &new),
    );
    let only = run(&places, &web, "ONE.example", true);
    c.check(
        "download-all: --only takes the databases with these words in their name or address, in any case",
        only.said[0].ends_with("2 to get, from 1 websites."),
        &only.said,
    );
    c.check(
        "download-all: the refusal is kept where the app keeps it, so Find… shows it too",
        files::read_json(&places.cache.join("list_only.json"))
            .is_some_and(|v| pyjson::dumps(&v, &Default::default()).contains("three.example")),
        &files::read_json(&places.cache.join("list_only.json")).unwrap_or(Value::Null),
    );
}

#[test]
fn its_options() {
    let mut c = checks();
    let parse = |args: &[&str]| parse_download_all(&args.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>());
    c.check(
        "download-all: its options are read, and a wrong one is said before anything starts",
        parse(&["--only", "super", "--dry-run"])
            == Ok(DownloadOptions { only: "super".to_owned(), dry_run: true, help: false })
            && parse(&["--only"]).is_err()
            && parse(&["--only", "--dry-run"]).is_err()
            && parse(&["--all"]) == Err("no such option: --all".to_owned()),
        &(),
    );
}
