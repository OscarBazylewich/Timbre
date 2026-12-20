//! Spike S5's checks against 1.7.17's own code (python\prove.py, which says what each does): start.py's one-copy
//! server and client, from a copy of the tag python-final, run headless against this spike's s5-instance, both ways.
//! Needs the project's Python (the .venv of the main folder, found above this folder), git and PowerShell (the copy
//! goes to the Recycle Bin). About 7 s on this PC (2026-12-19), most of it the copy and Python's starts.

use std::path::Path;
use std::process::Command;

#[test]
fn speaks_1717s_protocol_both_ways() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let python = here
        .ancestors()
        .map(|folder| folder.join(".venv").join("Scripts").join("python.exe"))
        .find(|p| p.is_file())
        .expect("the project's Python: .venv\\Scripts\\python.exe in a folder above this one");
    let out = Command::new(python)
        .args(["-X", "utf8", "-B"])
        .arg(here.join("python").join("prove.py"))
        .arg(env!("CARGO_BIN_EXE_s5-instance"))
        .output()
        .expect("prove.py runs");
    let said = String::from_utf8_lossy(&out.stdout);
    println!("{said}");
    let checks = said.lines().filter(|l| l.starts_with("ok ")).count();
    assert!(
        out.status.success() && said.contains("All of S5's checks against python-final passed.") && checks == 10,
        "prove.py (exit code {:?}, {checks} checks ok):\n{said}\n{}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr)
    );
}
