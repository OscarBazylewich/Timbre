//! Reading and writing the app's files (tests\app\test_textfile.py, ported): text in the encodings Windows programs
//! write, decimal commas and semicolons in curves, file names Windows accepts (its reserved device names too), a
//! write that fails leaving no temporary file behind, a damaged file set aside a second time kept beside the first,
//! one another program holds left as it is, and "inside a folder" never meaning a folder beside it. Each works in
//! its own folder of the session.

use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;

use base::files::{self, Kind, decode, inside, normalize_fr, safe_name};
use base::words::char_len;
use testkit::{checks, session};

fn safe(name: &str) -> String {
    safe_name(name, "file", 150, true)
}

#[test]
fn utf16_and_cp1252_decoded() {
    let mut c = checks();
    let utf16: Vec<u8> = [0xFF, 0xFE]
        .into_iter()
        .chain("20 1\n".encode_utf16().flat_map(u16::to_le_bytes))
        .collect();
    c.check(
        "files: UTF-16 and cp1252 text decoded",
        decode(&utf16) == "20 1\n" && decode(b"20\xb05") == "20\u{b0}5",
        &(decode(&utf16), decode(b"20\xb05")),
    );
}

#[test]
fn decimal_commas_and_semicolons() {
    let mut c = checks();
    let got = normalize_fr("20,5;85,3\n30,1;86\n");
    c.check(
        "files: decimal commas and semicolons read",
        got == "20.5\t85.3\n30.1\t86\n",
        &got,
    );
}

#[test]
fn windows_safe_names() {
    let mut c = checks();
    let got: Vec<String> = ["CON", "a:b*c?.txt", "...."]
        .iter()
        .map(|n| safe(n))
        .collect();
    c.check(
        "files: Windows-safe names",
        got == ["_CON", "a_b_c_.txt", "file"],
        &got,
    );
}

#[test]
fn failed_write_leaves_no_temporary_file() {
    let mut c = checks();
    // (a folder where the file should go: the write's last step, the rename, is refused; it is tried again for
    // about a second before giving up)
    let data = session().folder("data");
    let folder_as_file = data.join("a folder");
    files::make_folder(&folder_as_file).unwrap();
    let refused = files::write_atomic(&folder_as_file, b"x").is_err();
    let left: Vec<String> = std::fs::read_dir(&data)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("a folder") && n.ends_with(".tmp"))
        .collect();
    c.check(
        "files: a write that fails leaves no temporary file behind",
        refused && left.is_empty(),
        &left,
    );
}

#[test]
fn reserved_names_with_spaces() {
    let mut c = checks();
    let got: Vec<String> = ["CON .txt", "conin$", "aux  .json"]
        .iter()
        .map(|n| safe(n))
        .collect();
    c.check(
        "files: reserved names with spaces or CONIN$ are made safe",
        got == ["_CON .txt", "_conin$", "_aux  .json"],
        &got,
    );
}

const PAD: &str = "abcdefghij klmnopqrst ";

fn with_period(at: usize, length: usize) -> String {
    let s: String = PAD.repeat(20).chars().take(length).collect();
    format!("{}.{}", &s[..at], &s[at + 1..])
}

#[test]
fn long_names_with_a_period_obey_the_limit() {
    let mut c = checks();
    // (a fault: the text after the last period was kept as the "extension", so a long name with a period gave a
    // file name of 179 to 208 characters, or lost its middle)
    let names = [
        with_period(10, 100),
        with_period(40, 120),
        format!("CON.{}", &PAD.repeat(10)[..90]),
        "Sennheiser HD 600 Harman in-ear v2.1 - best fit 10 filters and more words for the length"
            .to_owned(),
    ];
    let got: Vec<(String, [String; 3])> = names
        .iter()
        .map(|n| {
            (
                n.clone(),
                [
                    safe_name(n, "EQ", 80, true),
                    safe_name(n, "EQ", 78, true),
                    safe_name(n, "EQ", 80, false),
                ],
            )
        })
        .collect();
    let starts = |r: &str, n: &str| {
        r.trim_start_matches('_')
            .chars()
            .take(60)
            .eq(n.chars().take(60))
    };
    c.check(
        "files: a long name with a period gives a file name within the limit that keeps the start of the name",
        got.iter().all(|(n, rs)| rs.iter().zip([80, 78, 80]).all(|(r, m)| char_len(r) <= m && starts(r, n))),
        &got,
    );
    c.check(
        "files: the cut name of \"CON.\" and 90 characters is not a reserved name",
        got[2].1.iter().all(|r| r.starts_with("_CON.")),
        &got[2].1,
    );
}

#[test]
fn a_cut_name_keeps_its_extension_and_ends_correctly() {
    let mut c = checks();
    let long = format!(
        "Truthear GATe (Wide Bore Tips) (L800 IEM) L1 {}",
        "x".repeat(120)
    );
    let cut = safe_name(&format!("{long}.txt"), "file", 100, true);
    c.check(
        "files: a cut file name keeps its extension and has the limit's length",
        cut.ends_with("x.txt") && char_len(&cut) == 100 && cut.starts_with("Truthear GATe"),
        &cut,
    );
    let numbered: Vec<String> = ['A', 'B']
        .iter()
        .map(|ch| safe_name(&format!("{}{ch} (2)", "W".repeat(77)), "EQ", 80, false))
        .collect();
    c.check(
        "files: a name cut in \" (2)\" does not end in \" (\", and two names that differ at character 78 stay different",
        numbered == [format!("{}A", "W".repeat(77)), format!("{}B", "W".repeat(77))],
        &numbered,
    );
    let mk = safe_name(
        &format!("HD 600 Mk.II {}", "y".repeat(100)),
        "EQ",
        80,
        false,
    );
    c.check(
        "files: keep_ext=False cuts the whole name (no \".II\" kept at the end)",
        mk == format!("HD 600 Mk.II {}", "y".repeat(100))[..80],
        &mk,
    );
    let spaces = safe_name(&format!("CON{}x", " ".repeat(200)), "file", 150, true);
    c.check(
        "files: a cut that leaves a reserved name gives a safe name",
        spaces == "_CON",
        &spaces,
    );
    // ("HD 600 Mk.II" at the start had no period near the end, so keep_ext had no effect in the check above)
    let mk2 = safe_name(
        &format!("{} HD 600 Mk.II", "y".repeat(100)),
        "EQ",
        80,
        false,
    );
    c.check(
        "files: keep_ext=False keeps no short text after a period at the end",
        mk2 == "y".repeat(80),
        &mk2,
    );
    let mk3 = safe_name(&format!("{} HD 600 Mk.II", "y".repeat(100)), "EQ", 80, true);
    c.check(
        "files: keep_ext=True keeps a short extension of letters",
        mk3.ends_with(".II") && char_len(&mk3) == 80,
        &mk3,
    );
    let ext = format!(".{}", &"ab cd ".repeat(7)[..39]); // (40 characters with spaces: not an extension)
    let wide = [
        safe_name(&format!("{}{ext}", "a".repeat(100)), "EQ", 80, true),
        safe_name(&format!("{}.abcdefgh", "a".repeat(100)), "EQ", 80, true),
    ];
    c.check(
        "files: a text after the last period with spaces, or of more than 5 characters, is not kept as an extension",
        wide == ["a".repeat(80), "a".repeat(80)],
        &wide,
    );
}

#[test]
fn a_name_of_only_brackets_or_dashes_gets_the_fallback() {
    let mut c = checks();
    // (a fault: a name of only "(" or "-" characters, longer than the limit, with ".txt", gave ".txt": no name)
    let got: Vec<String> = ["(", "-"]
        .iter()
        .map(|ch| safe_name(&format!("{}.txt", ch.repeat(200)), "EQ", 80, true))
        .collect();
    c.check(
        "files: a cut name of only \"(\" or \"-\" characters keeps its extension after the fallback name",
        got == ["EQ.txt", "EQ.txt"],
        &got,
    );
    let plain: Vec<String> = ["(", "-"]
        .iter()
        .map(|ch| safe_name(&ch.repeat(200), "EQ", 80, false))
        .collect();
    c.check(
        "files: the same with no extension gives the fallback name",
        plain == ["EQ", "EQ"],
        &plain,
    );
}

#[test]
fn short_names_are_as_before() {
    let mut c = checks();
    // (the results before the correction: names that fit are not changed)
    let names = [
        "Daily",
        "EQ 2",
        "Truthear GATe (Wide Bore Tips) (L800 IEM) L1.txt",
        "HD 600 Mk.II",
        "v2.1",
        "Speakers (Realtek(R) High Definition Audio)",
        "Average.txt",
        "a.b.c.txt",
    ];
    c.check(
        "files: names that fit the limit are as before",
        names
            .iter()
            .all(|n| safe(n) == *n && safe_name(n, "EQ", 80, false) == *n),
        &names.iter().map(|n| safe(n)).collect::<Vec<_>>(),
    );
}

#[test]
fn second_damaged_copy_kept_beside_the_first() {
    let mut c = checks();
    // (what was set aside is said once, to whoever asks first; each test takes only its own folder's)
    let folder = session().folder("data");
    let bad = folder.join("twice.json");
    for text in ["{ first", "{ second"] {
        files::write_atomic(&bad, text.as_bytes()).unwrap();
        files::read_json_kept(&bad, Kind::List).unwrap();
    }
    let said: Vec<String> = files::take_set_aside_files_under(&folder)
        .iter()
        .map(|(p, b)| files::set_aside_words(p, b))
        .collect();
    let first_bad = std::fs::read_to_string(folder.join("twice.json.bad")).unwrap_or_default();
    c.check(
        "files: a second damaged copy is kept beside the first (twice.json.2.bad), and the page is told",
        first_bad == "{ first"
            && folder.join("twice.json.2.bad").exists()
            && said.contains(&"Couldn't read twice.json. Backed up as twice.json.bad and created a new file.".to_owned())
            && said.contains(&"Couldn't read twice.json. Backed up as twice.json.2.bad and created a new file.".to_owned())
            && files::take_set_aside_files_under(&folder).is_empty(),
        &said,
    );
}

#[test]
fn a_data_file_another_program_holds_is_left_as_it_is() {
    let mut c = checks();
    // (one held with no sharing at all can't be read; one held as a running program holds its files can be read,
    // but not renamed to .bad)
    let folder = session().folder("held");
    let (alone, shared) = (folder.join("history.json"), folder.join("listen.json"));
    for p in [&alone, &shared] {
        files::write_atomic(p, b"{ damaged").unwrap();
    }
    let held = files::open_exclusive(&alone).unwrap();
    let said_alone = files::read_json_kept(&alone, Kind::List);
    drop(held);
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0x1 | 0x2) // (others may read and write it, not rename or delete it)
        .open(&shared)
        .unwrap();
    let said_shared = files::read_json_kept(&shared, Kind::Dict);
    drop(held);
    let mut left: Vec<String> = std::fs::read_dir(&folder)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    c.check(
        "files: a data file of yours that another program holds open is an error, so nothing is set aside or written \
         over",
        said_alone.is_err()
            && said_shared.is_err()
            && left == ["history.json", "listen.json"]
            && [&alone, &shared].iter().all(|p| files::read(p).ok().as_deref() == Some("{ damaged"))
            && files::take_set_aside_files_under(&folder).is_empty(),
        &(said_alone, said_shared, left),
    );
}

#[test]
fn inside_a_folder() {
    let mut c = checks();
    let top = session().folder("inside"); // (only the paths' text matters here)
    c.check(
        "files: inside a folder, not one beside it with a longer name",
        inside(&top.join("inputs").join("x"), &top.join("inputs"))
            && !inside(&top.join("inputs2").join("x"), &top.join("inputs"))
            && inside(&top.join("inputs"), &top.join("inputs")),
        &top,
    );
}

#[test]
fn inside_a_folder_written_with_a_separator_at_its_end() {
    let mut c = checks();
    let top = session().folder("inside, a separator at the end"); // (only the paths' text matters here)
    let (inputs, beside) = (top.join("inputs"), top.join("inputs2"));
    let ending = |sep: &str| PathBuf::from(format!("{}{sep}", inputs.display()));
    c.check(
        "files: a folder written with a separator at its end is the same folder (Python's abspath runs normpath \
         first): the folder itself and what is in it are inside it, a folder beside it with a longer name isn't",
        inside(&inputs, &ending("\\"))
            && inside(&inputs, &PathBuf::from(format!("{}//", inputs.display()).replace('\\', "/")))
            && inside(&inputs.join("x"), &ending("\\"))
            && inside(&ending("\\"), &ending("\\\\"))
            && !inside(&beside, &ending("\\"))
            && !inside(&beside.join("x"), &ending("/")),
        &inputs,
    );
}

#[test]
fn names_counted_as_python_counts_them() {
    let mut c = checks();
    // (Python counts code points; Rust's len() counts bytes and JavaScript counts most emoji as 2)
    let emoji = "\u{1F3A7}".repeat(80);
    let cut = safe_name(&format!("{emoji}x"), "EQ", 80, false);
    c.check(
        "words: a name of 80 emoji is 80 characters, as 1.7.17 counted it, and is cut to 80 of them",
        char_len(&emoji) == 80 && base::words::cut(&emoji, 80) == emoji && cut == emoji,
        &(char_len(&emoji), char_len(&cut)),
    );
}

#[test]
fn a_file_over_20_mb_is_refused_with_its_words() {
    let mut c = checks();
    // (a file of gigabytes chosen under "All files" was read whole on the window's thread, and the app froze)
    let folder = session().folder("20 MB");
    let (big, fits) = (folder.join("big.txt"), folder.join("fits.txt"));
    files::write_atomic(&big, &vec![b'1'; files::TEXT_LIMIT + 1]).unwrap();
    files::write_atomic(&fits, b"20,5;85,3\n").unwrap();
    let refused = files::read_limited(&big, files::TEXT_LIMIT).map(|t| t.len());
    c.check(
        "files: a file you choose that is over 20 MB is refused with its words, before it is read whole",
        refused.as_ref().is_err_and(|e| e.to_string() == "the file is larger than 20 MB, so it isn't a curve or an EQ file")
            && files::read_fr(&fits).ok().as_deref() == Some("20.5\t85.3\n"),
        &refused,
    );
}
