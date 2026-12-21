//! The measurement's colour, its band and the checks of its curve against python-final, read by read, on each
//! recorded look-alike (fixtures\band\band.json, and fixtures\local\band-local.json on this PC), made by
//! rust\tools\record_band_fixtures.py: auto_read's reads of each look-alike with the true words, as the Python tests of
//! tests\tracer\test_trace_band_rules.py, test_trace_steep_end.py and test_trace_website.py read them. (Those tests'
//! checks of a whole read, "read within 0.5 dB", are R24's; their labels stay free for it.)

mod auto_kit;
mod band_kit;
mod common;

use band_kit::*;
use common::{field, list, text};
use testkit::checks;

#[test]
fn each_committed_look_alike_s_band_as_1_7_17_made_it() {
    let mut c = checks();
    let cases = list(field(fx(), "cases"));
    let (wrong, n) = cases_diff(cases);
    c.check(
        "automatic read: the measurement's colour, its band (each column's edges, lines and curve, the columns left \
         out and why, the pieces kept) and the checks of its curve with their words as 1.7.17 made them, read by read, \
         on each committed look-alike (record_auto_fixtures.py's 14, two with a part of the curve erased, and 4 of \
         the steep forms, the parts out of the grid and a JPEG)",
        wrong.is_empty() && n == cases.len(),
        &(n, &wrong),
    );
}

#[test]
fn the_band_s_files_kept_small() {
    let mut c = checks();
    let files: Vec<std::path::PathBuf> = std::fs::read_dir(band_dir())
        .expect("the fixtures folder")
        .map(|e| e.expect("a file of the folder").path())
        .collect();
    let size: u64 = files.iter().map(|p| p.metadata().map(|m| m.len()).unwrap_or(0)).sum();
    c.check(
        "automatic read: the band's committed look-alikes and record (fixtures\\band) hold under 600 KB (the owner's \
         core pictures, about 10 MB for the whole tracer)",
        size < 600_000,
        &size,
    );
    let named: Vec<String> = list(field(fx(), "cases"))
        .iter()
        .filter(|k| text(field(k, "dir")) == "band")
        .map(|k| text(field(k, "file")).to_owned())
        .chain(["band.json".to_owned()])
        .collect();
    let stray: Vec<String> =
        files.iter().filter_map(|p| p.file_name()?.to_str().map(String::from)).filter(|n| !named.contains(n)).collect();
    c.check("automatic read: fixtures\\band holds only the files band.json names", stray.is_empty(), &stray);
}

#[test]
fn each_local_look_alike_s_band_as_1_7_17_made_it() {
    let mut c = checks();
    let names = ["automatic read: the measurement's colour, its band and the checks of its curve with their words as \
                  1.7.17 made them, read by read, on each look-alike kept on this PC (record_auto_fixtures.py's \
                  others, and those of the Python tests of the band's rules, the steep forms of a real screen copy and \
                  the hard cases of the curve)"];
    match local() {
        None => c.skipped(NO_LOCAL, &names),
        Some(l) => {
            let cases = list(field(l, "cases"));
            let (wrong, n) = cases_diff(cases);
            let missing: Vec<&str> =
                cases.iter().filter(|k| case_picture(k).is_none()).map(|k| text(field(k, "name"))).collect();
            c.check(names[0], wrong.is_empty() && missing.is_empty(), &(n, &missing, &wrong));
        }
    }
}
