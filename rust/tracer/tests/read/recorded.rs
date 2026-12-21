//! The whole automatic read against python-final, read by read, on each recorded look-alike (fixtures\read\read.json,
//! and fixtures\local\read-local.json on this PC), made by rust\tools\record_read_fixtures.py: auto_read's reads of
//! each look-alike of the Python tests of the whole read, with the true words, as those tests read them.

use crate::common::{field, list, text};
use crate::read_kit::*;
use testkit::checks;

#[test]
fn each_committed_look_alike_read_as_1_7_17_read_it() {
    let mut c = checks();
    let cases = list(field(fx(), "cases"));
    let (wrong, n) = cases_diff(cases);
    c.check(
        "automatic read: each read of auto_read as 1.7.17 made it (its checks and words, its curves and their points, \
         the axis values and settings, the target line found beside the curve or alone with its hidden columns, the \
         channels the band lost) and the same read as the result, on each committed look-alike (record_auto_fixtures.py's \
         and record_band_fixtures.py's, a target line alone, a website's graph of a target, a target beside a \
         measurement, each for the entries' kinds)",
        wrong.is_empty() && n == cases.len(),
        &(n, &wrong),
    );
}

#[test]
fn each_local_look_alike_read_as_1_7_17_read_it() {
    let mut c = checks();
    let names = ["automatic read: each read of auto_read as 1.7.17 made it, and the same read as the result, on each \
                  look-alike kept on this PC (those of the Python tests of the target line, the whole read, the real \
                  pages' traits, the band's rules and the steep forms of a real screen copy)"];
    match local() {
        None => c.skipped(NO_LOCAL, &names),
        Some(l) => {
            let cases = list(field(l, "cases"));
            let (wrong, n) = cases_diff(cases);
            let missing: Vec<&str> =
                cases.iter().filter(|k| picture(k).is_none()).map(|k| text(field(k, "name"))).collect();
            c.check(names[0], wrong.is_empty() && missing.is_empty(), &(n, &missing, &wrong));
        }
    }
}

#[test]
fn the_read_s_files_kept_small() {
    let mut c = checks();
    let files: Vec<std::path::PathBuf> = std::fs::read_dir(read_dir())
        .expect("the fixtures folder")
        .map(|e| e.expect("a file of the folder").path())
        .collect();
    let size: u64 = files.iter().map(|p| p.metadata().map(|m| m.len()).unwrap_or(0)).sum();
    c.check(
        "automatic read: the whole read's committed look-alikes and record (fixtures\\read) hold under 900 KB (the \
         owner's core pictures, about 10 MB for the whole tracer)",
        size < 900_000,
        &size,
    );
    let named: Vec<String> = list(field(fx(), "cases"))
        .iter()
        .filter(|k| text(field(k, "dir")) == "read")
        .map(|k| text(field(k, "file")).to_owned())
        .chain(["read.json".to_owned()])
        .collect();
    let stray: Vec<String> =
        files.iter().filter_map(|p| p.file_name()?.to_str().map(String::from)).filter(|n| !named.contains(n)).collect();
    c.check("automatic read: fixtures\\read holds only the files read.json names", stray.is_empty(), &stray);
}
