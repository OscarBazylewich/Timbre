//! The try-out: the app tried on the owner's own screen before it replaces 1.7.17, beside the running 1.7.17. Only a
//! build with the feature `try-it` is one, and it is never shipped (check\src\installer.rs builds without it).
//!
//! It has the real tray icon, notifications, playback devices (read only), sound card, clipboard, internet and
//! programs (parts.rs, `Parts::to_try`). What could reach the owner's 1.7.17 stays out of it: every file it writes is in
//! `copies\` beside its exe (base::guard, `keep_files_in`), Equalizer APO's folder is a copy there, its one-copy
//! channel, mutex and AppUserModelID are the test build's, and it takes no hotkey and writes no registry.
//!
//! Its folders are worked out from its own exe, never from variables it was started with: a double-click, the app's own
//! restart and a pin on the taskbar all start the same copy. Without its copies it doesn't start.

use std::path::{Path, PathBuf};

use base::places::{Env, TEST_BUILD_MARK};

/// Whether this build is the try-out.
pub const ON: bool = cfg!(feature = "try-it");
/// The name in the tray and the taskbar, where the installed app looks the same.
pub const NAME: &str = "AutoEQ Studio 2.0 (try-out)";
/// The folder beside the exe that holds everything the try-out may write.
pub const COPIES: &str = "copies";

/// Said when the try-out isn't whole.
const NOT_WHOLE: &str = "This try-out version works only from the folder it was made in, beside its \"copies\" folder.";

/// The try-out's folders: where its variables say its files are.
fn folders(exe: &Path) -> Option<[(&'static str, PathBuf); 8]> {
    let beside = exe.parent()?;
    let copies = beside.join(COPIES);
    let studio = copies.join("studio");
    let apo = copies.join("apo");
    let whole = beside.join(TEST_BUILD_MARK).is_file()
        && studio.join("data").is_dir()
        && apo.join("config").join("config.txt").is_file();
    whole.then(|| {
        [
            ("AUTOEQSTUDIO_DATA", studio.join("data")),
            ("AUTOEQSTUDIO_ROOT", studio),
            ("AUTOEQSTUDIO_DOCUMENTS", copies.join("documents")),
            ("AUTOEQSTUDIO_APO_CONFIG", apo.join("config")),
            ("AUTOEQSTUDIO_APO_INSTALL", apo),
            ("AUTOEQSTUDIO_OLD_SETTINGS", copies.join("old").join("settings.json")),
            ("TMPDIR", copies.join("temp")),
            (COPIES, copies),
        ]
    })
}

/// The first thing a try-out does: from here on it writes in its copies only. An error says why it can't start.
pub fn begin(exe: &Path) -> Result<(), &'static str> {
    let folders = folders(exe).ok_or(NOT_WHOLE)?;
    let [.., (_, temp), (_, copies)] = &folders;
    base::guard::keep_files_in(copies);
    base::files::make_folder(temp).map_err(|_| NOT_WHOLE)
}

/// The variables that the places are worked out from: this process's, with the try-out's folders in place of any that
/// name others. The website wait looks in the real Downloads folder (it only reads there).
pub fn env(mut env: Env, exe: &Path) -> Env {
    let downloads = Path::new(&env.home()).join("Downloads");
    for (name, folder) in folders(exe).into_iter().flatten().filter(|(name, _)| *name != COPIES) {
        env.set(name, &folder.to_string_lossy());
    }
    env.set("AUTOEQSTUDIO_DOWNLOADS", &downloads.to_string_lossy());
    env
}

#[cfg(test)]
mod tests {
    use super::*;
    use base::places::{Places, Silent};

    #[test]
    fn its_files_are_in_its_copies_whatever_it_was_started_with() {
        let mut c = testkit::checks();
        let beside = testkit::session().folder("try it");
        let (exe, copies) = (beside.join("x.exe"), beside.join(COPIES));
        let write = |p: &Path| {
            base::files::make_folder(p.parent().unwrap_or(p))
                .and_then(|()| base::files::write_atomic(p, b"x"))
                .expect("a file of the try-out");
        };
        let before = folders(&exe).is_none();
        write(&beside.join(TEST_BUILD_MARK));
        write(&copies.join("studio").join("data").join("settings.json"));
        let no_apo = folders(&exe).is_none();
        write(&copies.join("apo").join("config").join("config.txt"));
        c.check(
            "try-out: without its mark, its data or its copy of Equalizer APO's folder it has no folders, and so \
             doesn't start",
            before && no_apo && folders(&exe).is_some(),
            &(before, no_apo),
        );
        let given = Env::from_pairs([
            ("USERNAME", "Owner"),
            ("USERPROFILE", r"C:\Users\Owner"),
            ("APPDATA", r"C:\Users\Owner\AppData\Roaming"),
            ("LOCALAPPDATA", r"C:\Users\Owner\AppData\Local"),
            ("TEMP", r"C:\Temp"),
            ("AUTOEQSTUDIO_DATA", r"C:\elsewhere"),
            ("AUTOEQSTUDIO_APO_CONFIG", r"C:\Program Files\EqualizerAPO\config"),
        ]);
        let p = Places::locate(&env(given, &exe), &beside, &beside, &Silent);
        let apo = p.apo_folders(&Silent).unwrap_or_default();
        let written = [
            &p.data,
            &p.settings,
            &p.log,
            &p.root,
            &p.targets,
            &p.measurements,
            &p.saved_eqs,
            &p.default_files,
            &p.cache,
            &p.downloads,
            &p.eq_data,
            &p.eq_settings,
            &p.sources,
            &p.eq_switcher_settings,
            &p.temp,
            &apo.0,
            &apo.1,
        ];
        let out: Vec<_> = written.iter().filter(|f| !f.starts_with(&copies)).collect();
        c.check("try-out: every place of the app's is in its copies", out.is_empty() && p.local.is_none(), &out);
        let id = crate::names::identity(&p, false);
        c.check(
            "try-out: its one-copy channel, mutex and app id are a test build's, never the installed app's",
            id.channel.starts_with("AutoEQStudio-Owner-test")
                && id.mutex.as_deref() == Some("AutoEQStudioRunning-test")
                && id.app_id == crate::names::TEST_APP_ID,
            &id,
        );
        c.check(
            "try-out: the website wait looks in the real Downloads folder",
            p.wait_downloads(&Silent).as_deref() == Some(Path::new(r"C:\Users\Owner\Downloads")),
            &p.wait_downloads(&Silent),
        );
    }

    #[test]
    fn no_other_build_is_one() {
        let mut c = testkit::checks();
        let root = testkit::project().join("rust");
        let read = |p: &str| std::fs::read_to_string(root.join(p)).expect("a source file");
        let (cargo, installer) = (read("app/Cargo.toml"), read("check/src/installer.rs"));
        c.check(
            "try-out: it is a feature that no other feature brings and that the installer's build doesn't name",
            cargo.contains("\ntry-it = []\n") && cargo.matches("try-it").count() == 1 && !installer.contains("try-it"),
            &(cargo.matches("try-it").count(), installer.contains("try-it")),
        );
    }
}
