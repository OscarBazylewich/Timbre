//! Does the EQ apply? Equalizer APO's Benchmark output read (the files it loads, the sections that match the device)
//! and said in plain words for each case; without APO's Benchmark tool, or for a device id of another form, said
//! before anything runs; the device's one-line answer and its look. APO's real Benchmark.exe is never run (this crate
//! starts no program: winsys does, given what is checked here). Ported from tests\switcher\test_check.py,
//! test_hostile_settings.py's check of Benchmark's words, and tests\ui\test_devices_screen.py's check of the line.

mod common;

use std::path::{Path, PathBuf};

use common::*;
use switcher::check::{
    Answer, BENCHMARK_SECONDS, CHECKING, Found, Look, NOT_CONNECTED, NOT_FOUND, TEMP_PREFIX, benchmark, benchmark_args,
    benchmark_found, check_line, couldnt_read, device_line, explain, parse,
};
use switcher::devices::{ACTIVE, NOT_PRESENT};
use switcher::{Apo, Endpoint, StandIn};
use testkit::checks;

/// The bench: a stand-in APO config folder (no program folder), the places of Timbre's switcher.txt, a profile
/// "My IEM.txt" (never written: the "missing" case needs it missing) and Loudness.txt, and what parse() read in six
/// lines as Benchmark -v writes them.
struct Bench {
    apo: Apo,
    ours: PathBuf,
    eq: PathBuf,
    other: PathBuf,
    found: Found,
}

fn bench(name: &str) -> Bench {
    let top = folder(name);
    let conf = top.join("bench").join("config");
    base::files::make_folder(&conf.join("Timbre").join("profiles")).unwrap();
    let apo = Apo::new(Some(conf.clone()), None);
    let ours = conf.join("Timbre").join("switcher.txt");
    let eq = conf.join("Timbre").join("profiles").join("My IEM.txt");
    let other = conf.join("Loudness.txt");
    let out = [
        format!("12:00:00.001 (TRACE) Loading configuration from {}", apo.config_txt().display()),
        "12:00:00.002 (TRACE) Matching pattern \"all\" with device ...".to_owned(),
        format!("12:00:00.003 (TRACE) Loading configuration from {}", other.display()),
        format!("12:00:00.004 (TRACE) Loading configuration from {}  ", ours.display()),
        "12:00:00.005 (TRACE) Matching pattern \"{5}; {6}\" with device Headset".to_owned(),
        format!("12:00:00.006 (TRACE) Loading configuration from {}", eq.display()),
    ]
    .join("\n");
    let found = parse(&out);
    Bench { apo, ours, eq, other, found }
}

fn loaded(paths: &[&Path], matched: &[&str]) -> Found {
    Found {
        loaded: paths.iter().map(|p| p.to_string_lossy().into_owned()).collect(),
        matched: matched.iter().map(|m| (*m).to_owned()).collect(),
    }
}

impl Bench {
    /// What Benchmark found without the EQ's file loaded (its first three files).
    fn first_three(&self) -> Found {
        Found { loaded: self.found.loaded[..3].to_vec(), matched: self.found.matched.clone() }
    }

    fn explain(&self, found: &Found, name: Option<&str>, on_device: bool, said_on_card: bool) -> (bool, String) {
        explain(&self.apo, found, name, name.map(|_| self.eq.as_path()), on_device, said_on_card)
    }
}

#[test]
fn benchmark_lines_read() {
    let mut c = checks();
    let b = bench("lines read");
    let want = loaded(&[&b.apo.config_txt(), &b.other, &b.ours, &b.eq], &["{5}; {6}"]);
    c.check(
        "check: Benchmark's lines read (the files loaded, the sections matched but \"all\")",
        b.found == want,
        &b.found,
    );
}

#[test]
fn said_plainly() {
    let mut c = checks();
    let b = bench("said plainly");
    let applies = b.explain(&b.found, Some("My IEM"), true, false);
    let off = b.explain(&b.first_three(), None, true, false);
    let not_ours = b.explain(&loaded(&[&b.apo.config_txt()], &[]), Some("My IEM"), true, false);
    let no_section = b.explain(&loaded(&[&b.apo.config_txt(), &b.ours], &[]), Some("My IEM"), true, false);
    let missing = b.explain(&b.first_three(), Some("My IEM"), true, false);
    let no_apo = b.explain(&b.found, Some("My IEM"), false, false);
    c.check(
        "check: said plainly: the EQ applies (and what config.txt adds on top), off, config.txt without Timbre's \
         line, no section for the device, the EQ's file missing, APO not on the device",
        applies.0
            && applies.1.contains("APO is using “My IEM”")
            && applies.1.contains("Loudness.txt")
            && off.0
            && off.1.contains("off for this device")
            && !not_ours.0
            && not_ours.1.contains("isn't linked to Timbre")
            && !no_section.0
            && no_section.1.contains("No APO section")
            && !missing.0
            && missing.1.contains("missing")
            && !no_apo.0
            && no_apo.1.contains("isn't installed"),
        &(applies, off, not_ours, no_section, missing, no_apo),
    );
}

#[test]
fn a_line_that_apo_skips_is_not_called_unlinked() {
    let mut c = checks();
    let b = bench("skipped line");
    let without = loaded(&[&b.apo.config_txt()], &[]);
    base::files::write_atomic(
        &b.apo.config_txt(),
        b"Device: Speakers\r\nPreamp: -2 dB\r\nInclude: Timbre\\switcher.txt\r\n",
    )
    .unwrap();
    let skipped = b.explain(&without, Some("My IEM"), true, false);
    let line = check_line(Some(skipped.0), &skipped.1);
    base::files::write_atomic(&b.apo.config_txt(), b"Preamp: -2 dB\r\n").unwrap();
    let not_linked = b.explain(&without, Some("My IEM"), true, false);
    let old = b.apo.clone().named(true);
    base::files::write_atomic(&old.config_txt(), b"Device: Speakers\r\nInclude: AutoEQ Studio\\switcher.txt\r\n")
        .unwrap();
    let old_line = explain(&old, &without, Some("My IEM"), None, true, false).1;
    c.check(
        "check: config.txt has Timbre's line but APO doesn't load it (a Device: line above it): said with what to \
         do, not that APO isn't linked; without the line, that it isn't",
        skipped
            == (
                false,
                "Equalizer APO skips Timbre's line in config.txt for this device. Move it to the top of the \
                 file."
                    .to_owned(),
            )
            && line == "Equalizer APO skips Timbre's line in config.txt for this device"
            && not_linked.1.starts_with("Equalizer APO isn't linked to Timbre.")
            // (named as it stands in the file)
            && old_line.starts_with("Equalizer APO skips AutoEQ Studio's line in config.txt "),
        &(skipped, line, not_linked, old_line),
    );
}

#[test]
fn sentences_without_a_full_stop_joined() {
    // (the owner's words end some sentences without a full stop: between two sentences one is put, so that the next
    // does not run on; the last keeps the owner's end)
    let mut c = checks();
    let b = bench("full stops");
    let no_section = b.explain(&loaded(&[&b.apo.config_txt(), &b.ours, &b.other], &[]), Some("My IEM"), false, false).1;
    let off = b.explain(&b.first_three(), None, true, false).1;
    let missing = b.explain(&b.first_three(), Some("My IEM"), true, false).1;
    c.check(
        "check: sentences without a full stop are joined with one, and the text keeps the owner's end",
        no_section
            == "No APO section for this device: APO reads Timbre's config, but doesn't apply EQ to this device. \
                config.txt also loads these files for this device: Loudness.txt. Also, Equalizer APO isn't installed \
                on this device, so EQ won't apply. Enable it in APO Configurator, then restart Windows."
            && off
                == "EQ is off for this device (APO sees its section with no active profile). config.txt also loads \
                    these files for this device: Loudness.txt"
            && missing
                == "“My IEM” is selected, but APO isn't loading it (file missing from APO folder). config.txt also \
                    loads these files for this device: Loudness.txt",
        &(no_section, off, missing),
    );
}

#[test]
fn the_card_says_apo_is_not_installed() {
    // (the owner decided: Devices' card of a device without APO says so in its own warning bar, so its line leaves
    // that sentence out (said_on_card) and keeps every other finding; ok is then the configuration's own, and an EQ
    // that is loaded isn't said to be in use, which would be the opposite of that bar (2026-12-22). Without
    // said_on_card the answer is all of it, as Check again's bubble shows it)
    let mut c = checks();
    let b = bench("said on the card");
    let right = b.explain(&b.found, Some("My IEM"), false, true);
    let problem = b.explain(&b.first_three(), Some("My IEM"), false, true);
    let whole = b.explain(&b.found, Some("My IEM"), false, false);
    let with_apo = b.explain(&b.found, Some("My IEM"), true, true);
    c.check(
        "check: with the card saying that APO isn't installed on the device, the answer leaves that sentence out and \
         keeps the other findings (the EQ that is loaded will apply when APO is enabled there); without it, the \
         answer has all",
        right
            == (
                true,
                "“My IEM” will apply when APO is enabled on this device. config.txt also loads these files for this \
                 device: Loudness.txt"
                    .to_owned(),
            )
            && problem
                == (
                    false,
                    "“My IEM” is selected, but APO isn't loading it (file missing from APO folder). config.txt also \
                     loads these files for this device: Loudness.txt"
                        .to_owned(),
                )
            && whole
                == (
                    false,
                    "Equalizer APO isn't installed on this device, so EQ won't apply. Enable it in APO Configurator, \
                     then restart Windows. APO is using “My IEM”: device section found and EQ file loaded. config.txt \
                     also loads these files for this device: Loudness.txt"
                        .to_owned(),
                )
            && with_apo == b.explain(&b.found, Some("My IEM"), true, false),
        &(right, problem, whole, with_apo),
    );
}

#[test]
fn without_benchmark_tool() {
    // (the stand-in APO folder has no program folder, so it is said before anything could start)
    let mut c = checks();
    let b = bench("no Benchmark");
    let raised = benchmark(&b.apo, "{5}").map_err(|e| e.to_string()).err().unwrap_or_default();
    c.check(
        "check: without APO's Benchmark tool, said (nothing run)",
        raised.contains("Benchmark tool not found"),
        &raised,
    );
}

#[test]
fn benchmarks_words_and_a_device_id_of_another_form() {
    // (Benchmark's output read line by line: junk gives nothing found; an id beginning "-" went to it as an option)
    let mut c = checks();
    let junk = format!("{}\nLoaded\nMatched\n{}", "\u{0}\u{ff}".repeat(1000), "x".repeat(100_000));
    let found = parse(&junk);
    c.check("check: junk words of Benchmark give nothing found", found == Found::default(), &found);
    for guid in ["-o C:\\x", "{5}\r\nInclude: x", ""] {
        let said =
            benchmark(&Apo::default(), guid).map_err(|e| e.to_string()).err().unwrap_or_else(|| "ran".to_owned());
        let start: String = guid.chars().take(6).collect();
        c.check(
            &format!(
                "check: a device id of another form ({}) is refused before anything runs",
                switcher::py::repr(&start)
            ),
            said.starts_with("This device's id isn't one Windows gives"),
            &said,
        );
    }
}

#[test]
fn line_keeps_a_profiles_name_whole() {
    // (the one-line answer kept a profile's name whole: "Truthear GATe (Diffuse field)" was cut at its bracket; the
    // line is one sentence or fragment, so it has no end period (style.md, rule 4 of the checklist), as the owner
    // typed these texts)
    let mut c = checks();
    let lines = [
        check_line(
            Some(true),
            "APO is using “Truthear GATe (Diffuse field)”: device section found and EQ file loaded. config.txt also \
             loads these files for this device: x.txt",
        ),
        check_line(Some(false), "“A. B (C)” is selected, but APO isn't loading it (file missing from APO folder)"),
        check_line(Some(true), "EQ is off for this device (APO sees its section with no active profile)"),
        check_line(
            None,
            "Couldn't read Equalizer APO status: Benchmark tool not found. Install Equalizer APO 1.3 or newer.",
        ),
        check_line(
            Some(false),
            "Equalizer APO isn't installed on this device, so EQ won't apply. Enable it in APO Configurator, then \
             restart Windows.",
        ),
    ];
    c.check(
        "window: the device's line keeps a profile's name whole (brackets, a full stop) and drops the rest, with no end \
         period",
        lines
            == [
                "APO is using “Truthear GATe (Diffuse field)”",
                "“A. B (C)” is selected, but APO isn't loading it",
                "EQ is off for this device",
                "Couldn't read Equalizer APO status",
                "Equalizer APO isn't installed on this device, so EQ won't apply",
            ],
        &lines,
    );
}

// ---------------------------------------------------------------- what asking a device needs, and its line

#[test]
fn a_device_is_asked_by_its_endpoint_in_use() {
    let mut c = checks();
    let top = folder("the endpoint asked");
    let conf = fake_apo(&top);
    let devices = StandIn::new(
        vec![
            headset(),
            // (the earbuds: their Hands-Free endpoint for calls, an old copy not present, and the one in use)
            Endpoint::new("{7}", "Headphones", "Buds Hands-Free", ACTIVE, false),
            Endpoint::new("{1}", "Headphones", "Buds", NOT_PRESENT, true),
            Endpoint::new("{2}", "Headphones", "Buds", ACTIVE, false),
            // (other earbuds: in a call, their music endpoint not present and their Hands-Free one in use)
            Endpoint::new("{11}", "Headphones", "Pods", NOT_PRESENT, true),
            Endpoint::new("{12}", "Headset", "Pods Hands-Free", ACTIVE, false),
            // (a Hands-Free endpoint whose music endpoint Windows doesn't list: a device of its own)
            Endpoint::new("{13}", "Headset", "Car Hands-Free", ACTIVE, true),
        ],
        Some("{5}"),
    );
    let mut sw = switcher(&top.join("s.json"), &conf, &devices);
    let pid = sw.import_profile(&conf.join("EarPods.txt"), None).unwrap();
    let before = sw.check_job(EP).map(|j| (j.guid, j.name, j.file));
    sw.add_to_device(EP, &pid, true, None, false).unwrap();
    let job = sw.check_job(EP).unwrap();
    let asked = |key: &str| sw.check_job(key).map(|j| (j.guid, j.apo_on_device));
    let buds = asked(BUDS);
    let pods = asked("Headphones|Pods");
    let car = asked("Headset|Car Hands-Free");
    // (unplugged: Windows lists it no more)
    devices.change(|eps| eps.retain(|e| e.guid == "{5}"));
    sw.refresh(false).unwrap();
    let gone = sw.check_job(BUDS);
    c.check(
        "check: a device is asked by its first endpoint in use that isn't Bluetooth's Hands-Free one (none in use: its \
         first that isn't; only a Hands-Free one: that), with the EQ on and its file in the profiles folder; APO on \
         the device as its card says; none when Windows doesn't list it",
        before == Some(("{5}".to_owned(), None, None))
            && job.guid == "{5}"
            && job.name.as_deref() == Some("EarPods")
            && job.file.as_deref() == Some(sw.apo().profiles().join("EarPods.txt").as_path())
            && job.apo_on_device
            && buds == Some(("{2}".to_owned(), false))
            && pods == Some(("{11}".to_owned(), true))
            && car == Some(("{13}".to_owned(), true))
            && gone.is_none()
            && (CHECKING, NOT_CONNECTED, NOT_FOUND)
                == (
                    "Checking Equalizer APO…",
                    "Not connected: connect this device to check its EQ",
                    "Device not found in Windows. Connect it first.",
                ),
        &(before, job, buds, pods, car),
    );
}

#[test]
fn an_answer_and_the_line_it_shows() {
    let mut c = checks();
    let top = folder("an answer");
    let conf = fake_apo(&top);
    let devices = StandIn::new(vec![Endpoint::new("{5}", "Headset", "EarPods", ACTIVE, false)], Some("{5}"));
    let mut sw = switcher(&top.join("s.json"), &conf, &devices);
    let pid = sw.import_profile(&conf.join("EarPods.txt"), None).unwrap();
    sw.add_to_device(EP, &pid, true, None, false).unwrap();
    let job = sw.check_job(EP).unwrap();
    let file = sw.apo().profiles().join("EarPods.txt");
    let ours = sw.apo().own().join("switcher.txt");
    let config = sw.apo().config_txt();
    let applies = job.answer(Ok(&loaded(&[&config, &ours, &file], &["{5}"])));
    let failed = job.answer(Err("Benchmark tool not found. Install Equalizer APO 1.3 or newer."));
    let shown = applies.line.as_ref().map(|(ok, words)| device_line(applies.ok, &applies.text, Some((*ok, words))));
    let plain = [
        device_line(Some(true), "APO is using “X”: device section found and EQ file loaded", None),
        device_line(Some(false), "“X” is selected, but APO isn't loading it", None),
        device_line(failed.ok, &failed.text, None),
    ];
    c.check(
        "check: on a device without APO the whole answer says so (for Check again's bubble) and the line shows the \
         rest, a gray note when the configuration is right, which doesn't say that APO is using the EQ; an answer it \
         applies is “✓ ” and green, a bad one a warning, one that couldn't be read gray with its reason in the \
         tooltip",
        applies.ok == Some(false)
            && applies.text.starts_with("Equalizer APO isn't installed on this device")
            && applies.line == Some((true, "“EarPods” will apply when APO is enabled on this device".to_owned()))
            && shown
                == Some((
                    "“EarPods” will apply when APO is enabled on this device".to_owned(),
                    "“EarPods” will apply when APO is enabled on this device".to_owned(),
                    Look::Muted,
                ))
            && failed
                == Answer {
                    ok: None,
                    text: "Couldn't read Equalizer APO status: Benchmark tool not found. Install Equalizer APO 1.3 or \
                           newer."
                        .to_owned(),
                    line: None,
                }
            && plain[0].0 == "✓ APO is using “X”"
            && plain[0].2 == Look::Good
            && plain[1].2 == Look::Warn
            && plain[2] == ("Couldn't read Equalizer APO status".to_owned(), failed.text.clone(), Look::Muted)
            && couldnt_read("why") == "Couldn't read Equalizer APO status: why",
        &(applies, shown, plain),
    );
}

#[test]
fn the_answer_is_asked_again_when_what_it_depends_on_changes() {
    let mut c = checks();
    let top = folder("asked again");
    let conf = fake_apo(&top);
    let devices = StandIn::new(vec![headset()], Some("{5}"));
    let mut sw = switcher(&top.join("s.json"), &conf, &devices);
    let pid = sw.import_profile(&conf.join("EarPods.txt"), None).unwrap();
    let first = sw.check_sig(EP);
    let same = sw.check_sig(EP) == first;
    sw.add_to_device(EP, &pid, true, None, false).unwrap();
    let switched = sw.check_sig(EP) != first;
    // (config.txt dated long ago, so that its writing is seen however soon it comes: Windows dates a write by its
    // clock's last tick)
    let long_ago = std::time::UNIX_EPOCH + std::time::Duration::from_secs(86_400);
    base::files::set_times(&sw.apo().config_txt(), long_ago, long_ago).unwrap();
    let now = sw.check_sig(EP);
    // (config.txt written: Set up)
    sw.add_to_apo(true).unwrap();
    let set_up = sw.check_sig(EP) != now;
    c.check(
        "check: what a device's answer depends on stays while nothing changes, and changes with the EQ on and with \
         config.txt written",
        same && switched && set_up,
        &(same, switched, set_up),
    );
}

#[test]
fn the_answer_is_asked_again_when_the_device_or_switcher_txt_changes() {
    let mut c = checks();
    let top = folder("asked again for the device");
    let conf = fake_apo(&top);
    let devices = StandIn::new(vec![headset()], Some("{5}"));
    let mut sw = switcher(&top.join("s.json"), &conf, &devices);
    let pid = sw.import_profile(&conf.join("EarPods.txt"), None).unwrap();
    sw.add_to_device(EP, &pid, true, None, false).unwrap();
    let mut endpoint = |state, apo| {
        devices.change(|eps| (eps[0].state, eps[0].apo) = (state, apo));
        sw.refresh(false).unwrap();
        sw.check_sig(EP)
    };
    let first = endpoint(ACTIVE, true);
    // (unplugged, still in Windows' list: only "connected" changes)
    let unplugged = endpoint(NOT_PRESENT, true);
    let back = endpoint(ACTIVE, true);
    // (APO taken off the device in its Configurator)
    let no_apo = endpoint(ACTIVE, false);
    let apo_back = endpoint(ACTIVE, true);
    // (switcher.txt dated long ago, so that its writing is seen however soon it comes; then written by EQ off for now,
    // which leaves the EQ chosen as it is)
    let long_ago = std::time::UNIX_EPOCH + std::time::Duration::from_secs(86_400);
    base::files::set_times(&sw.apo().own().join("switcher.txt"), long_ago, long_ago).unwrap();
    let dated = sw.check_sig(EP);
    sw.compare_toggle(Some(EP)).unwrap();
    let written = sw.check_sig(EP);
    c.check(
        "check: what a device's answer depends on changes when the device is plugged in or out, when APO is put on it \
         or taken off, and when switcher.txt is written",
        unplugged != first && back == first && no_apo != back && apo_back == first && written != dated,
        &(first, unplugged, no_apo, dated, written),
    );
}

#[test]
fn benchmark_is_given_what_it_needs() {
    let mut c = checks();
    let top = folder("Benchmark's arguments");
    let install = top.join("apo");
    // (a stand-in file named as APO's tool: never run)
    put(&install.join("Benchmark.exe"), b"");
    let apo = Apo::new(Some(install.join("config")), Some(install.clone()));
    let exe = benchmark(&apo, "{d3bfcd09-14ce-41c7-b4f5-e83278716021}");
    let wav = top.join("aeqstudio-check-1").join("test.wav");
    let wav_text = wav.to_string_lossy().into_owned();
    let args = benchmark_args("{5}", &wav);
    let found = benchmark_found(
        &format!("Loading configuration from {}\r\n", apo.config_txt().display()),
        "Matching pattern \"{5}\" with device x",
    );
    c.check(
        "check: Benchmark is APO's own tool in its install folder, asked for the device's endpoint with its trace, no \
         pause and one second of test sound in a temporary folder, at most a minute; its output and errors are both \
         read",
        exe.as_deref().ok() == Some(install.join("Benchmark.exe").as_path())
            && args == ["--guid", "{5}", "-v", "--nopause", "-l", "1", "-o", wav_text.as_str()]
            && (BENCHMARK_SECONDS, TEMP_PREFIX) == (60, "aeqstudio-check-")
            && found == loaded(&[&apo.config_txt()], &["{5}"]),
        &(exe, args, found),
    );
}
