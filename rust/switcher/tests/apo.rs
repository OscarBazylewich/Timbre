//! Equalizer APO's side, on stand-in APO config folders in each test's own folder (never the real one): the folder
//! found and writable, the EQ files config.txt uses offered, the lines on now found, setting up (the other lines
//! turned off, one line added, the mark, CRLF and the first copy of config.txt kept; a read-only config.txt refused in
//! Python's words) and taking it out again, switcher.txt as APO reads it and written only when it changes, APO's
//! Configurator found by either of its names.
//! Ported from tests\switcher\test_apo.py, test_hostile_settings.py's checks of APO's files, and
//! test_files_survive.py's checks of config.txt through a power cut.

mod common;

use base::files;
use common::*;
use switcher::apo::{NEW, OLD};
use switcher::{Apo, Section, StandIn, switcher_text};
use testkit::checks;

fn apo_in(name: &str) -> Apo {
    Apo::new(Some(fake_apo(&folder(name))), None)
}

fn section(label: &str, guids: &[&str], file: Option<&str>) -> Section {
    Section {
        label: label.to_owned(),
        guids: guids.iter().map(|g| (*g).to_owned()).collect(),
        file: file.map(str::to_owned),
        preamp: 0.0,
    }
}

fn names(paths: &[std::path::PathBuf]) -> Vec<String> {
    paths.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect()
}

#[test]
fn found_and_writable() {
    let mut c = checks();
    let a = apo_in("found and writable");
    c.check("apo: the config folder is found and writable", a.found() && a.writable(), &a);
}

#[test]
fn files_offered() {
    let mut c = checks();
    let refs = names(&apo_in("files offered").referenced_files().unwrap());
    c.check("apo: the EQ files config.txt uses, on or off, are offered", refs == ["Samson.txt", "EarPods.txt"], &refs);
}

#[test]
fn lines_on_found() {
    let mut c = checks();
    let a = apo_in("lines on");
    let on = Apo::others_on(&a.read_config().unwrap());
    c.check("apo: the lines on now are found", on == ["Include: EarPods.txt"], &on);
}

#[test]
fn setting_up_then_taken_out() {
    let mut c = checks();
    let a = apo_in("set up");
    let off = a.install_line(true).unwrap();
    // (twice: still one line, and the first copy of config.txt kept)
    a.install_line(true).unwrap();
    let raw = bytes(&a.config_txt());
    let backup = bytes(&a.config.clone().unwrap().join("config.txt.timbre-backup"));
    let line_once = String::from_utf8_lossy(&raw).matches(NEW.line).count() == 1;
    let turned_off = String::from_utf8_lossy(&raw).contains(&format!("{}Include: EarPods.txt\r\n", NEW.off_mark));
    c.check(
        "apo: setting up turns the other lines off, adds its line once, keeps the BOM, CRLF and the first copy",
        off == ["Include: EarPods.txt"]
            && raw.starts_with(b"\xef\xbb\xbf")
            && line_once
            && turned_off
            && backup == testkit::apo::CONFIG,
        &String::from_utf8_lossy(&raw),
    );
    c.check("apo: set up", a.includes_studio().unwrap(), &a);
    a.remove_line().unwrap();
    let back = bytes(&a.config_txt());
    c.check(
        "apo: taking Timbre out puts config.txt back as it was",
        back == testkit::apo::CONFIG && !a.includes_studio().unwrap(),
        &String::from_utf8_lossy(&back),
    );
}

#[test]
fn what_1_7_17_left_stays_in_use() {
    let mut c = checks();
    let conf = fake_apo(&folder("left by 1.7.17"));
    put(&conf.join("AutoEQ Studio").join("switcher.txt"), b"# theirs\r\n");
    let a = Apo::new(Some(conf.clone()), None).named(true);
    a.install_line(true).unwrap();
    a.write_switcher(&[section("A", &["{5}"], None)]).unwrap();
    let config = String::from_utf8_lossy(&bytes(&a.config_txt())).into_owned();
    let written = files::read(&a.own().join("switcher.txt")).unwrap();
    let ours = config.lines().filter(|l| l.contains("switcher.txt")).count();
    c.check(
        "apo: on a PC that had 1.7.17 its names stay in use (its folder, one line, its mark and its copy of config.txt), \
         in switcher.txt's first line too; elsewhere they are Timbre's",
        a.names() == &OLD
            && a.own() == conf.join("AutoEQ Studio")
            && !conf.join("Timbre").exists()
            && !config.contains("Timbre")
            && config.contains("# (AutoEQ Studio) ")
            && written.starts_with("# Written by AutoEQ Studio: ")
            && !written.contains("Timbre")
            && ours == 1
            && a.includes_studio().unwrap()
            && conf.join("config.txt.autoeq-studio-backup").is_file()
            && apo_in("nothing of 1.7.17").names() == &NEW,
        &(&config, &written),
    );
}

#[test]
fn both_names_taken_out() {
    // (a config.txt with the lines of both names, by hand or from a backup: neither may load the EQ a second time)
    let mut c = checks();
    let conf = fake_apo(&folder("both names"));
    // (1.7.17 doesn't know Timbre's line: its own Set up turned it off with its mark, as any line)
    let text = format!(
        "{}\r\n{}\r\n{}{}\r\n{}Preamp: -3 dB\r\n{}Preamp: -4 dB\r\n",
        OLD.line, NEW.line, OLD.off_mark, NEW.line, OLD.off_mark, NEW.off_mark
    );
    put(&conf.join("config.txt"), text.as_bytes());
    let a = Apo::new(Some(conf.clone()), None).named(true);
    a.remove_line().unwrap();
    let only_removed = files::read(&a.config_txt()).unwrap();
    put(&conf.join("config.txt"), text.as_bytes());
    a.install_line(true).unwrap();
    let set_up = files::read(&a.config_txt()).unwrap();
    let lines = |t: &str| t.lines().filter(|l| l.contains("switcher.txt")).map(str::to_owned).collect::<Vec<_>>();
    a.remove_line().unwrap();
    let removed = files::read(&a.config_txt()).unwrap();
    c.check(
        "apo: set up leaves one line of the app in config.txt whichever names were there, and taking it out turns the \
         lines on that either name turned off",
        lines(&set_up) == [OLD.line]
            && lines(&removed).is_empty()
            && only_removed == removed
            && removed.lines().filter(|l| l.starts_with("Preamp: ")).count() == 2,
        &(&set_up, &removed, &only_removed),
    );
}

#[test]
fn a_line_of_the_other_name_isn_t_this_one_s() {
    // (Timbre's line where 1.7.17's names are in use: APO would load a folder that nothing writes)
    let mut c = checks();
    let conf = fake_apo(&folder("the other name's line"));
    put(&conf.join("config.txt"), format!("{}\r\n", NEW.line).as_bytes());
    let a = Apo::new(Some(conf), None).named(true);
    c.check(
        "apo: a line that loads the other name's folder doesn't count as linked",
        !a.includes_studio().unwrap() && a.any_line_of_ours().unwrap(),
        &a,
    );
}

#[test]
fn one_section_per_device() {
    let mut c = checks();
    let text = switcher_text(
        &[
            section("Headset (EarPods)", &["{5}"], Some("EarPods.txt")),
            section("Buds", &["{1}", "{2}"], None),
            section("Never seen", &[], Some("x.txt")),
        ],
        &NEW,
    );
    let lines: Vec<&str> = text.split("\r\n").filter(|x| !x.is_empty() && !x.starts_with('#')).collect();
    c.check(
        "apo: one Device section per device (its endpoints, its profile), none without endpoints, then all devices",
        lines == ["Device: {5}", "Include: profiles\\EarPods.txt", "Device: {1}; {2}", "Device: all"],
        &lines,
    );
}

#[test]
fn ids_with_braces() {
    let mut c = checks();
    let text = switcher_text(&[section("A", &["{d3bfcd09-14ce-41c7-b4f5-e83278716021}"], None)], &NEW);
    let lines: Vec<&str> = text.split("\r\n").filter(|x| x.starts_with("Device: {")).collect();
    c.check(
        "apo: each id written as Windows names it, with its { } (APO compares whole words: a bare id never matched)",
        lines == ["Device: {d3bfcd09-14ce-41c7-b4f5-e83278716021}"],
        &lines,
    );
}

#[test]
fn written_only_when_changed() {
    let mut c = checks();
    let a = apo_in("written only when changed");
    let first = a.write_switcher(&[section("A", &["{5}"], None)]).unwrap();
    let second = a.write_switcher(&[section("A", &["{5}"], None)]).unwrap();
    c.check(
        "apo: the file is written only when it changes (APO reloads on every write)",
        first && !second,
        &(first, second),
    );
    let left: Vec<String> = std::fs::read_dir(a.own())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".tmp"))
        .collect();
    c.check("apo: no temporary files left", left.is_empty(), &left);
}

#[test]
fn empty_config() {
    let mut c = checks();
    let a = apo_in("empty config");
    files::write_atomic(&a.config_txt(), b"").unwrap();
    a.install_line(true).unwrap();
    let now = files::read(&a.config_txt()).unwrap();
    c.check("apo: an empty config.txt gets just the line", now.trim() == NEW.line, &now);
}

#[test]
fn configurator_names() {
    // (APO's Configurator: DeviceSelector.exe in APO 1.3 and later, Configurator.exe before. Four stand-in APO program
    // folders, in this test's own folder)
    let mut c = checks();
    let top = folder("configurator");
    let conf = fake_apo(&top);
    let mut found = Vec::new();
    let sets: [&[&str]; 4] =
        [&["DeviceSelector.exe"], &["Configurator.exe"], &["DeviceSelector.exe", "Configurator.exe"], &[]];
    for (i, set) in sets.iter().enumerate() {
        let install = top.join(format!("apo-install-{i}"));
        files::make_folder(&install).unwrap();
        for name in *set {
            put(&install.join(name), b"");
        }
        let exe = Apo::new(Some(conf.clone()), Some(install)).configurator();
        found.push(exe.map(|e| e.file_name().unwrap().to_string_lossy().into_owned()).unwrap_or_default());
    }
    c.check(
        "APO's Configurator is found by its current name (DeviceSelector.exe) and its old one",
        found == ["DeviceSelector.exe", "Configurator.exe", "DeviceSelector.exe", ""],
        &found,
    );
}

#[test]
fn no_name_begins_a_line_of_apo() {
    // (a device's name, an id or a profile's file with a line break wrote a line of APO's own into switcher.txt, e.g.
    // one that loads a plug-in into Windows' audio engine)
    let mut c = checks();
    let evil = "x\r\nVSTPlugin: Library C:\\x\\evil.dll\r\n#";
    let text = switcher_text(
        &[
            section(&format!("Headphones ({evil})"), &["{5}"], Some("Ok.txt")),
            section("Buds", &["{1}\r\nInclude: C:\\x.txt", "-o x", "{2}"], Some(&format!("a.txt{evil}.txt"))),
            section("Plain", &["{d3bfcd09-14ce-41c7-b4f5-e83278716021}"], None),
        ],
        &NEW,
    );
    let lines: Vec<&str> = text.split("\r\n").filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    let all = lines.join("\n");
    c.check(
        "apo: only Device:, Include: and Preamp: lines, each id a Windows id and each file a plain name",
        lines.iter().all(|l| ["Device", "Include", "Preamp"].contains(&l.split(':').next().unwrap_or("")))
            && !all.contains("VSTPlugin")
            && !all.contains("evil")
            && lines.contains(&"Device: {2}")
            && lines.contains(&"Include: profiles\\Ok.txt"),
        &lines,
    );
    let top = folder("no name begins a line");
    let conf = fake_apo(&top);
    let settings = format!(
        r#"{{"devices": {{"{EP}": {{"label": "Headset ({})", "guids": ["{{5}}", "{{5}}\r\nInclude: x"]}}}}}}"#,
        evil.replace('\\', "\\\\").replace("\r\n", "\\r\\n")
    );
    let path = put(&top.join("data").join("settings.json"), settings.as_bytes());
    let sw = switcher(&path, &conf, &StandIn::new(vec![headset()], Some("{5}")));
    let guids = sw.device_record(EP).map(|r| r.guids).unwrap_or_default();
    c.check("settings: a device's ids from settings are Windows ids only", guids == ["{5}"], &guids);
    let written = text_of(&sw);
    c.check(
        "apo: the switcher file written from such settings has no line of the name's",
        !written.contains("VSTPlugin")
            && written.lines().all(|l| {
                l.trim().is_empty() || ["#", "Device:", "Include:", "Preamp:"].iter().any(|s| l.starts_with(s))
            }),
        &written,
    );
}

fn text_of(sw: &switcher::Switcher) -> String {
    switcher_txt(sw)
}

#[test]
fn config_txts_includes_from_outside_apos_folder() {
    // (Setting up offers the EQ files config.txt includes: an Include of \\server\share made it connect to that
    // server; one of gigabytes was read whole)
    let mut c = checks();
    let top = folder("includes from outside");
    let conf = fake_apo(&top);
    let apo = Apo::new(Some(conf.clone()), None);
    put(&conf.join("Mine.txt"), b"Preamp: -2 dB\r\n");
    put(&conf.join("Big.txt"), &vec![0u8; 3_000_001]);
    let outside = put(&top.join("Outside.txt"), b"Preamp: -1 dB\r\n");
    let mut config = bytes(&apo.config_txt());
    config.extend_from_slice(
        format!(
            "\nInclude: Mine.txt\nInclude: Big.txt\nInclude: \\\\attacker.example\\share\\x.txt\nInclude: {}\n\
             Include: ..\\Outside.txt\nInclude: Gone.txt\n# Include: \u{0}\u{ff}\n",
            outside.display()
        )
        .as_bytes(),
    );
    put(&apo.config_txt(), &config);
    let got = names(&apo.referenced_files().unwrap());
    c.check(
        "apo: only EQ files in APO's config folder under 2 MB are offered; nothing outside it is read",
        got.contains(&"Mine.txt".to_owned())
            && !got.iter().any(|g| ["Big.txt", "x.txt", "Outside.txt", "Gone.txt"].contains(&g.as_str())),
        &got,
    );
}

#[test]
fn an_ansi_config_txt_keeps_its_encoding() {
    // (Set up rewrites config.txt: one saved as ANSI by Notepad was written back as UTF-8, and its accented letters, a
    // device's name, changed)
    let mut c = checks();
    let apo = apo_in("ANSI config.txt");
    // "# Lautsprecher (Realtek) für Musik é" as Windows-1252 (all of it ANSI, as Notepad saves it: no mark)
    let line: &[u8] = b"# Lautsprecher (Realtek) f\xfcr Musik \xe9";
    put(&apo.config_txt(), &[b"Include: Samson.txt\r\n".as_slice(), line, b"\r\n"].concat());
    apo.install_line(true).unwrap();
    let raw = bytes(&apo.config_txt());
    c.check(
        "apo: an ANSI config.txt rewritten by Set up keeps its bytes, accented letters too",
        raw.windows(line.len()).any(|w| w == line) && !raw.contains(&0xC3),
        &String::from_utf8_lossy(&raw),
    );
}

#[test]
fn set_up_on_a_read_only_config_txt() {
    // (Windows refuses to replace a read-only file, as it refused 1.7.17's Python)
    let mut c = checks();
    let top = folder("read-only config.txt");
    let mut sw = switcher(&top.join("s.json"), &fake_apo(&top), &StandIn::new(vec![headset()], Some("{5}")));
    let config = sw.apo().config_txt();
    let before = bytes(&config);
    files::set_read_only(&config, true).unwrap();
    let said = sw.add_to_apo(true).map_err(|e| e.to_string());
    let after = bytes(&config);
    files::set_read_only(&config, false).unwrap();
    c.check(
        "apo: Set up on a read-only config.txt says why in Python's words, \"[WinError 5] Access is denied: \" and \
         config.txt's own path, and config.txt stays as it was",
        said == Err(format!("[WinError 5] Access is denied: {}", base::words::repr(&config.to_string_lossy())))
            && after == before,
        &said,
    );
}

#[test]
fn apos_config_txt_and_its_kept_copy() {
    let mut c = checks();
    let apo = apo_in("config.txt survives");
    let conf = apo.config.clone().unwrap();
    let cut = testkit::saved_under_cut(&conf, || apo.install_line(true).map(|_| ()));
    c.check(
        "config.txt: a power cut in the middle of Set up leaves config.txt as it was, no copy and no temporary file",
        cut.changed.is_empty() && cut.left.is_empty(),
        &cut,
    );
    apo.install_line(true).unwrap();
    c.check("config.txt: Set up writes Timbre's line", apo.includes_studio().unwrap(), &apo.read_config());
    let cut = testkit::saved_under_cut(&conf, || apo.remove_line());
    c.check(
        "config.txt: a power cut in the middle of Remove leaves config.txt as it was",
        cut.changed.is_empty() && cut.left.is_empty(),
        &cut,
    );
    let mut said = Vec::new();
    for raw in damaged() {
        put(&apo.config_txt(), &raw);
        let ok = apo.includes_studio().is_ok()
            && apo.referenced_files().is_ok()
            && apo.install_line(true).is_ok()
            && apo.includes_studio().unwrap_or(false);
        said.push(ok);
    }
    c.check(
        "config.txt: a damaged one is read, and Set up writes it again with Timbre's line",
        said.iter().all(|ok| *ok),
        &said,
    );
}
