//! Start with Windows (ui\winsys.py's start_command, autostart_on, autostart_refresh, set_autostart): the value
//! RUN_NAME in your user's Run list (HKCU\Software\Microsoft\Windows\CurrentVersion\Run), which Task Manager's
//! Startup apps shows. The Run value is the truth; settings.json's "autostart" only follows it.
//!
//! The value keeps 1.7.17's form, `"<program>" "<app>\app\start.py" --tray`: over 1.7.17 the new exe sits where its
//! launcher was ({app}\runtime\AutoEQ Studio.exe) and ignores the start.py argument, so 1.7.17's value starts the new
//! app, and the new app's value starts 1.7.17 again if you go back (plan 5.2, 5.6). A value counts as this copy's when
//! its program is this exe, or (1.7.17's rule) when it ends with this copy's start.py and --tray (an older value that
//! ran pythonw.exe); such a value is brought up to date at start.
//!
//! Also EQ Switcher's Run value, which Set up offers to take off (ui\winsys.py's eq_switcher_autostart and _off), and
//! `--uninstall`'s two steps (start.py's uninstall).

use std::io;
use std::path::Path;

use base::{ntpath, words};
use switcher::apo::Apo;

use crate::registry::{Hive, Registry};

/// Your user's Run list (HKCU).
pub const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// The app's value there, under the app's name up to 1.7.17: so there is one value for both, never two copies started.
/// Nobody sees it: Task Manager and Windows' Settings show the program's own name, Timbre.
pub const RUN_NAME: &str = "AutoEQ Studio";
/// EQ Switcher's value there (EQ Switcher\app\winsys.py's name).
pub const EQ_SWITCHER_RUN: &str = "EQ Switcher";

/// 1.7.17's start.py for a program in {app}\runtime: {app}\app\start.py.
pub fn start_py(exe: &Path) -> String {
    let program = exe.to_string_lossy();
    ntpath::join(&ntpath::join(&ntpath::dirname(&ntpath::dirname(&program)), "app"), "start.py")
}

/// The command Windows runs at sign-in: this program, starting in the tray, in 1.7.17's form.
pub fn command(exe: &Path) -> String {
    format!("\"{}\" \"{}\" --tray", exe.to_string_lossy(), start_py(exe))
}

/// A command's program, as Windows reads it: inside the first quotes, or up to the first space.
pub fn program_of(command: &str) -> &str {
    let c = command.trim_start_matches([' ', '\t']);
    match c.strip_prefix('"') {
        Some(rest) => rest.split('"').next().unwrap_or(rest),
        None => c.split([' ', '\t']).next().unwrap_or(c),
    }
}

/// Whether a Run value starts this copy: its program is this exe, or it ends with this copy's start.py and --tray
/// (1.7.17's rule, its case and "/" or "\" ignored as os.path.normcase ignored them).
pub fn is_this_copys(value: &str, exe: &Path) -> bool {
    let exe_text = exe.to_string_lossy();
    words::normcase(program_of(value)) == words::normcase(&exe_text)
        || words::normcase(value).ends_with(&words::normcase(&format!("\"{}\" --tray", start_py(exe))))
}

/// The Run value RUN_NAME when it is a text (as 1.7.17 read it: any other kind isn't one).
pub fn value(registry: &dyn Registry) -> Option<String> {
    registry.value(Hive::CurrentUser, RUN_KEY, RUN_NAME).and_then(|v| v.text().map(str::to_owned))
}

/// Whether this copy starts with Windows (Settings' tick box).
pub fn is_on(registry: &dyn Registry, exe: &Path) -> bool {
    value(registry).is_some_and(|v| is_this_copys(&v, exe))
}

/// Start with Windows on (this copy's command written) or off (the value deleted, whichever copy's it was, as
/// Settings' tick box did).
pub fn set(registry: &dyn Registry, exe: &Path, on: bool) -> io::Result<()> {
    if on {
        registry.set_text(Hive::CurrentUser, RUN_KEY, RUN_NAME, &command(exe))
    } else {
        registry.delete_value(Hive::CurrentUser, RUN_KEY, RUN_NAME)
    }
}

/// At each start: a value of this copy's that isn't this command (an older form) written again. Nothing when it's
/// off or another copy's. True when it was written.
pub fn refresh(registry: &dyn Registry, exe: &Path) -> io::Result<bool> {
    match value(registry) {
        Some(v) if is_this_copys(&v, exe) && v != command(exe) => set(registry, exe, true).map(|()| true),
        _ => Ok(false),
    }
}

/// The words of the box "Start with Windows" when the value couldn't be written.
pub fn couldnt_update(e: &io::Error) -> String {
    format!("Couldn't update setting: {}", crate::registry::words(e))
}

/// Whether EQ Switcher's Run value is there (any kind).
pub fn eq_switcher_on(registry: &dyn Registry) -> bool {
    registry.value(Hive::CurrentUser, RUN_KEY, EQ_SWITCHER_RUN).is_some()
}

/// EQ Switcher's Run value taken off (none there is no error).
pub fn eq_switcher_off(registry: &dyn Registry) -> io::Result<()> {
    registry.delete_value(Hive::CurrentUser, RUN_KEY, EQ_SWITCHER_RUN)
}

/// `--uninstall`'s steps once the running copy has quit (start.py's uninstall): Timbre's line out of
/// Equalizer APO's config.txt (the lines it turned off come back on), then this copy's Start with Windows entry
/// deleted (another copy's is left). Your files and the profiles stay. Gives the lines for the log; an error stops
/// the steps there, as it did in 1.7.17.
pub fn uninstall(apo: &Apo, registry: &dyn Registry, exe: &Path) -> io::Result<Vec<String>> {
    let mut said = Vec::new();
    if apo.found() && apo.any_line_of_ours()? {
        apo.remove_line()?;
        said.push("Uninstall: Timbre taken out of Equalizer APO's config.txt".to_owned());
    }
    if is_on(registry, exe) {
        set(registry, exe, false)?;
        said.push("Uninstall: Start with Windows turned off".to_owned());
    }
    Ok(said)
}
