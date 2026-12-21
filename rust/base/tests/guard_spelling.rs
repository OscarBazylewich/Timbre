//! How the guard spells a file that exists (Windows' final path, \\?\ in front): plainly whenever Windows reads the plain
//! spelling as that file, as 1.7.17's guard did through os.path.realpath. So a file or folder named like one of
//! Windows' devices (NUL.txt, CON.txt, COM1.txt, lpt1 …), or with a path past 260 characters, inside a test session
//! is judged alike before it exists and after, by every base::files function and by files::inside; and a name
//! Windows reads as a device (here "nul": its full path is \\.\nul) is refused by each of them, never let through. A
//! real file of that name, which only a path with \\?\ in front reaches, is judged by its folder too.

use std::path::Path;
use std::time::SystemTime;

use base::files::{self, RETRIES};
use base::guard;
use testkit::{checks, session};

/// Whether Windows reads this path as one of its devices (\\.\nul), not as a file in its folder: some Windows read
/// NUL.txt so too.
fn a_device(path: &Path) -> bool {
    std::path::absolute(path).map_or(true, |full| full.to_string_lossy().starts_with(r"\\.\"))
}

/// Each base::files function on `p`, in turn: before it exists, then while it does.
fn every_function(p: &Path, dir: &Path) -> Vec<(&'static str, bool)> {
    let other = dir.join("other.txt");
    let moved = dir.join("moved.txt");
    let now = SystemTime::now();
    let mut done = vec![("write", files::write_atomic(p, b"x").is_ok())];
    done.push(("times", files::set_times(p, now, now).is_ok()));
    done.push(("read-only mark", files::set_read_only(p, true).and_then(|()| files::set_read_only(p, false)).is_ok()));
    done.push(("append", files::append(p, b"y").is_ok()));
    done.push(("held open", files::open_exclusive(p).is_ok()));
    done.push((
        "copied onto",
        files::write_atomic(&other, b"z").and_then(|()| files::copy_atomic(&other, p, RETRIES)).is_ok(),
    ));
    done.push(("renamed onto", files::write_atomic(&other, b"z").and_then(|()| files::replace(&other, p)).is_ok()));
    done.push(("moved away and back", files::move_file(p, &moved).and_then(|()| files::move_file(&moved, p)).is_ok()));
    done.push(("removed", files::remove_file(p).is_ok()));
    done.push(("a folder made", files::make_folder(p).is_ok()));
    done.push(("a folder removed", files::remove_tree(p).is_ok()));
    let _ = files::remove_file(&other);
    done
}

#[test]
fn a_file_named_like_a_device() {
    let mut c = checks();
    let mut wrong = Vec::new();
    let mut devices = 0;
    for name in ["NUL.txt", "CON.txt", "aux.json", "COM1.txt", "lpt1", "NUL .txt", "nul"] {
        let dir = session().folder("device names");
        let p = dir.join(name);
        let device = a_device(&p);
        devices += usize::from(device);
        let done = every_function(&p, &dir);
        // (a file of the session: each function works; a device: each is refused before it happens)
        if done.iter().any(|(_, ok)| *ok == device) || files::inside(&p, &dir) == device {
            wrong.push((name, device, done));
        }
    }
    // (each device's refusals recorded, and taken: they were meant)
    let refused = guard::take_blocked(std::thread::current().name().unwrap_or(""));
    c.check(
        "guard: a file or folder named like a device (NUL.txt, CON.txt, aux.json, COM1.txt, lpt1, \"NUL .txt\") inside \
         the session is written, timed, marked, appended to, held, copied, renamed and moved onto, removed, made and \
         removed as a folder by every base::files function, once it exists too; a name Windows reads as a device \
         (nul) is refused by each of them, and files::inside judges both the same way",
        wrong.is_empty() && devices >= 1 && refused.len() == devices * 11,
        &(wrong, devices, refused.len()),
    );
}

#[test]
fn a_real_file_named_like_a_device() {
    let mut c = checks();
    let verbatim = |p: &Path| std::path::PathBuf::from(format!(r"\\?\{}", p.display()));
    let dir = session().folder("a real nul");
    let real = verbatim(&dir.join("nul"));
    let done = every_function(&real, &dir);
    c.check(
        "guard: a real file named nul inside the session, written through \\\\?\\, is timed, marked, appended to, held, \
         copied, renamed and moved onto and removed through it as well, once it exists",
        done.iter().all(|(_, ok)| *ok) && !real.exists(),
        &done,
    );
    // (outside the session, in the folder above it: only what makes nothing there, should the guard ever let it through)
    let above = session().root.parent().expect("the folder above the session").join("nul");
    let times = |p: &Path| files::set_times(p, SystemTime::now(), SystemTime::now()).is_ok();
    // (a file that isn't there fails anyway: the count of refusals below says that the guard refused each)
    let let_through: Vec<_> = [
        ("timed outside", times(&verbatim(&above))),
        ("marked outside", files::set_read_only(&verbatim(&above), true).is_ok()),
        ("removed outside", files::remove_file(&verbatim(&above)).is_ok()),
        ("a step up", times(&verbatim(&dir.join("..").join("..").join("..").join("nul")))),
        ("the device in the session's folder", times(&dir.join("nul"))),
    ]
    .into_iter()
    .filter(|(_, ok)| *ok)
    .collect();
    let refused = guard::take_blocked(std::thread::current().name().unwrap_or(""));
    c.check(
        "guard: a file named nul outside the session is refused through \\\\?\\ too, and so is the device nul named in a \
         session's folder",
        let_through.is_empty() && refused.len() == 5,
        &(let_through, refused),
    );
}

#[test]
fn a_file_whose_path_passes_260_characters() {
    let mut c = checks();
    let mut p = session().folder("long path");
    while p.to_string_lossy().chars().count() < 300 {
        p.push("a folder with a long name, to make the path long");
    }
    let file = p.join("curve.txt");
    let now = SystemTime::now();
    let done = [
        ("folders made", files::make_folder(&p).is_ok()),
        ("write", files::write_atomic(&file, b"x").is_ok()),
        ("times", files::set_times(&file, now, now).is_ok()),
        ("removed", files::remove_file(&file).is_ok()),
    ];
    c.check(
        "guard: a file inside the session whose path passes 260 characters is changed and removed once it exists, as \
         it was saved",
        done.iter().all(|(_, ok)| *ok),
        &done,
    );
}
