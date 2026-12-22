//! The built exe itself, read and never started: its name, version and icon as Windows shows them (rust\check's
//! reader, which also stops an installer made with a wrong one).

use check::installer::exe;
use testkit::checks;

#[test]
fn the_exe_carries_the_app_s_name_version_and_icon() {
    let mut c = checks();
    let built = std::fs::read(env!("CARGO_BIN_EXE_autoeq-studio")).unwrap_or_default();
    let read = exe::read(&built).unwrap_or_default();
    let version = env!("CARGO_PKG_VERSION");
    let mut problems = exe::problems(&built, "AutoEQ Studio", "AutoEQ Studio.exe", version);
    // (a debug build holds the test build's commands, and only they keep it from being shipped)
    problems.retain(|p| !p.contains("the test build's own commands"));
    c.check(
        "exe: named AutoEQ Studio with the app's version and icon, no broken signature, no console window",
        problems.is_empty() && read.version.get("FileDescription").is_some_and(|d| d == "AutoEQ Studio"),
        &(problems, &read.version, &read.icon, read.numbers),
    );
    c.check(
        "exe: this debug build is known to hold the test build's own commands (a release build holds none: the \
         installer's check of the built exe)",
        read.test_commands == cfg!(debug_assertions),
        &read.test_commands,
    );
}
