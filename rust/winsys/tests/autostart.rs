//! Start with Windows (tests\ui\test_winsys.py's start command and which entries count, test_start.py's --uninstall
//! case): the Run value in 1.7.17's form (the fixture's "autostart", recorded with stand-in places), which values
//! count as this copy's, writing, deleting and bringing it up to date, the words of a refusal, EQ Switcher's value,
//! and --uninstall's two steps. All on the in-memory registry: the real one is never written by a test.

mod common;

use std::path::{Path, PathBuf};

use base::files;
use common::*;
use switcher::apo::Apo;
use testkit::checks;
use winsys::autostart::{
    EQ_SWITCHER_RUN, RUN_KEY, RUN_NAME, command, couldnt_update, eq_switcher_off, eq_switcher_on, is_on, is_this_copys,
    program_of, refresh, set, start_py, uninstall, value,
};
use winsys::registry::{Hive, Registry, StandIn};

fn exe() -> PathBuf {
    PathBuf::from(text(part("autostart").get("launcher").unwrap()))
}

fn registry() -> StandIn {
    let r = StandIn::new();
    r.make_key(Hive::CurrentUser, RUN_KEY);
    r
}

#[test]
fn start_command() {
    let mut c = checks();
    let a = part("autostart");
    let cmd = command(&exe());
    c.check(
        "start with Windows: the command runs the app's own Python without a console, in the tray",
        cmd == text(a.get("command").unwrap())
            && start_py(&exe()) == text(a.get("start").unwrap())
            && RUN_KEY == text(a.get("run_key").unwrap())
            && RUN_NAME == text(a.get("run_name").unwrap())
            && EQ_SWITCHER_RUN == text(a.get("eq_switcher_run").unwrap()),
        &cmd,
    );
}

#[test]
fn launcher_named_and_which_entries_count() {
    let mut c = checks();
    // (1.7.17 counted a value whose end is this copy's start.py and --tray; the new app also counts one whose program is
    // this exe, so these two of 1.7.17's "no" answers are "yes" here: a value of this program without --tray or with a
    // space after it still starts this copy)
    let this_program = ["\" --tray", "start.py\"", "--tray "];
    let wrong: Vec<_> = list(part("autostart").get("on").unwrap())
        .iter()
        .map(|pair| {
            let l = list(pair);
            (text(&l[0]), l[1].as_bool().unwrap())
        })
        .filter(|(v, was)| {
            let now = is_this_copys(v, &exe());
            let ours = program_of(v).eq_ignore_ascii_case(&exe().to_string_lossy());
            if *was { !now } else { now != (ours && this_program.iter().any(|end| v.ends_with(end))) }
        })
        .collect();
    c.check(
        "start with Windows: the program is this one's own exe; an older entry (by pythonw.exe) still counts as on, another program's or copy's doesn't",
        wrong.is_empty()
            && program_of(&command(&exe())) == exe().to_string_lossy()
            && program_of("C:\\x\\a.exe --tray") == "C:\\x\\a.exe"
            && !is_this_copys("", &exe()),
        &wrong,
    );
}

#[test]
fn on_off_and_brought_up_to_date() {
    let mut c = checks();
    let r = registry();
    let off = is_on(&r, &exe());
    set(&r, &exe(), true).unwrap();
    let on = (is_on(&r, &exe()), value(&r));
    let fresh = refresh(&r, &exe()).unwrap();
    set(&r, &exe(), false).unwrap();
    let gone = (is_on(&r, &exe()), value(&r));
    // (an older form of this copy's value, by pythonw.exe: brought up to date; another copy's: left alone)
    let start = text(part("autostart").get("start").unwrap());
    let old = format!("\"Q:\\Programs\\AutoEQ Studio\\runtime\\pythonw.exe\" \"{start}\" --tray");
    r.put_text(Hive::CurrentUser, RUN_KEY, RUN_NAME, &old);
    let rewritten = (refresh(&r, &exe()).unwrap(), value(&r));
    let other = "\"Q:\\Other\\runtime\\Timbre.exe\" \"Q:\\Other\\app\\start.py\" --tray";
    r.put_text(Hive::CurrentUser, RUN_KEY, RUN_NAME, other);
    let left = (refresh(&r, &exe()).unwrap(), value(&r), is_on(&r, &exe()));
    // (a value that isn't a text isn't one: 1.7.17 read only a str)
    r.put_dword(Hive::CurrentUser, RUN_KEY, RUN_NAME, 1);
    let number = (value(&r), is_on(&r, &exe()));
    c.check(
        "start with Windows: on writes this copy's command, off deletes the value; at start an older value of this \
         copy's is written again, another copy's is left alone (the Run value is the truth)",
        !off && on == (true, Some(command(&exe())))
            && !fresh
            && gone == (false, None)
            && rewritten == (true, Some(command(&exe())))
            && left == (false, Some(other.to_owned()), false)
            && number == (None, false),
        &(on, gone, rewritten, left, number, r.writes()),
    );
}

#[test]
fn a_refused_write_in_1717s_words() {
    let mut c = checks();
    let r = registry();
    r.fail_writes(Some(5));
    let said = set(&r, &exe(), true).map_err(|e| couldnt_update(&e));
    c.check(
        "start with Windows: a value that can't be written is said in the box \"Start with Windows\" as \"Couldn't \
         update setting: <error>\"",
        said == Err("Couldn't update setting: [WinError 5] Access is denied".to_owned()),
        &said,
    );
}

#[test]
fn eq_switcher_s_value_taken_off() {
    let mut c = checks();
    let r = registry();
    let none = eq_switcher_on(&r);
    r.put_text(Hive::CurrentUser, RUN_KEY, EQ_SWITCHER_RUN, "\"C:\\x\\pythonw.exe\" \"C:\\x\\start.py\" --tray");
    let there = eq_switcher_on(&r);
    eq_switcher_off(&r).unwrap();
    let again = eq_switcher_off(&r).is_ok();
    c.check(
        "Set up: EQ Switcher's Start with Windows value is seen and taken off (none there is no error); AutoEQ \
         Studio's is left",
        !none && there && !eq_switcher_on(&r) && again && r.value(Hive::CurrentUser, RUN_KEY, RUN_NAME).is_none(),
        &r.writes(),
    );
}

/// A stand-in APO config folder in a test's own folder, with Timbre's line in config.txt.
fn apo_with_our_line(name: &str) -> Apo {
    let conf = folder(name).join("config");
    files::make_folder(&conf).unwrap();
    files::write_atomic(
        &conf.join("config.txt"),
        b"# (Timbre) Include: EarPods.txt\r\nInclude: Timbre\\switcher.txt\r\n",
    )
    .unwrap();
    Apo::new(Some(conf), None)
}

#[test]
fn uninstall_turns_start_with_windows_off() {
    let mut c = checks();
    let r = registry();
    set(&r, &exe(), true).unwrap();
    let apo = Apo::new(None, None);
    let said = uninstall(&apo, &r, &exe()).unwrap();
    c.check(
        "installer: --uninstall turns this copy's Start with Windows off",
        said == ["Uninstall: Start with Windows turned off"] && value(&r).is_none(),
        &(said, r.writes()),
    );
    let r = registry();
    let other = "\"Q:\\Other\\runtime\\Timbre.exe\" \"Q:\\Other\\app\\start.py\" --tray";
    r.put_text(Hive::CurrentUser, RUN_KEY, RUN_NAME, other);
    let apo = apo_with_our_line("uninstall");
    let said = uninstall(&apo, &r, &exe()).unwrap();
    let config = files::read(&apo.config_txt()).unwrap();
    c.check(
        "installer: --uninstall takes Timbre's line out of APO's config.txt (the lines it turned off come back \
         on) and leaves another copy's Start with Windows; each step is said for the log",
        said == ["Uninstall: Timbre taken out of Equalizer APO's config.txt"]
            && config == "Include: EarPods.txt\r\n"
            && value(&r).as_deref() == Some(other),
        &(said, config),
    );
}

#[test]
fn uninstall_leaves_no_line_of_either_name() {
    // (the version with the other name was used on this PC too: its line would keep an EQ on that no app can turn off)
    let mut c = checks();
    let mut wrong = Vec::new();
    for (n, (old, config, left)) in [
        (true, "Include: Timbre\\switcher.txt\r\n# (Timbre) Preamp: -3 dB\r\n", "Preamp: -3 dB\r\n"),
        (false, "Include: AutoEQ Studio\\switcher.txt\r\n# mine\r\n", "# mine\r\n"),
        (true, "# (AutoEQ Studio) Include: Timbre\\switcher.txt\r\nPreamp: -1 dB\r\n", "Preamp: -1 dB\r\n"),
        // (no line of the app's: nothing is turned on)
        (true, "# (AutoEQ Studio) Preamp: -9 dB\r\n", "# (AutoEQ Studio) Preamp: -9 dB\r\n"),
    ]
    .into_iter()
    .enumerate()
    {
        let conf = folder(&format!("either name {n}"));
        files::write_atomic(&conf.join("config.txt"), config.as_bytes()).unwrap();
        let apo = Apo::new(Some(conf), None).named(old);
        uninstall(&apo, &registry(), &exe()).unwrap();
        let now = files::read(&apo.config_txt()).unwrap();
        if now != left {
            wrong.push((n, now));
        }
    }
    c.check(
        "installer: --uninstall takes the app's line out of APO's config.txt under either of its names, turned off or not",
        wrong.is_empty(),
        &wrong,
    );
}

#[test]
fn start_py_beside_any_program() {
    let mut c = checks();
    let got = (
        start_py(Path::new(r"C:\Users\A\AppData\Local\Programs\Timbre\runtime\Timbre.exe")),
        command(Path::new(r"D:\a b\runtime\x.exe")),
    );
    c.check(
        "start with Windows: 1.7.17's start.py is beside the program's folder, in app\\ (so going back to 1.7.17 keeps \
         the value working)",
        got == (
            r"C:\Users\A\AppData\Local\Programs\Timbre\app\start.py".to_owned(),
            r#""D:\a b\runtime\x.exe" "D:\a b\app\start.py" --tray"#.to_owned(),
        ),
        &got,
    );
}
