//! Equalizer APO and Set up (plan 2.7's apo_*; ui\setup_dialog.py, settings_screen.py's APO buttons and
//! window.py's banner actions): what the dialog "Add AutoEQ Studio to Equalizer APO" offers, its steps, Remove
//! AutoEQ Studio from APO, and APO's folders, its Configurator and its download page opened. For W3 and W1.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use switcher::Apo;
use ts_rs::TS;
use winsys::programs::{self, Started, Target};

use crate::contract::{CmdError, Command, Event, NoArgs};
use crate::eq::{Studio, words};
use crate::shell::shell;

/// Equalizer APO's download page (paths.APO_DOWNLOAD).
pub const APO_DOWNLOAD: &str = "https://sourceforge.net/projects/equalizerapo/";

/// What the dialog "Add AutoEQ Studio to Equalizer APO" shows (SH-SU-01 to 05), read as it opens.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct SetupInfo {
    /// config.txt's lines that are on and aren't AutoEQ Studio's (the part "Lines in config.txt", with "Disable
    /// them" ticked).
    pub others: Vec<String>,
    /// The part "EQ Switcher": its note (with its line in config.txt), and its two tick boxes when they apply.
    pub eq_switcher_note: Option<String>,
    pub eq_switcher_autostart: bool,
    pub eq_switcher_running: bool,
    /// The EQ files config.txt includes (on or off) in APO's folder that aren't profiles yet: each ticked.
    pub files: Vec<SetupFile>,
    /// "The enabled EQ file becomes the active EQ for <device>" (the playing device has no profiles).
    pub playing_note: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct SetupFile {
    /// Its whole path (sent back when ticked) and its name (the list's row).
    pub path: String,
    pub name: String,
}

/// Add to APO's choices.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SetupArgs {
    /// "Disable them" (the other lines turned off): ticked unless the page says otherwise.
    #[serde(default)]
    #[ts(optional)]
    pub turn_off: Option<bool>,
    /// The ticked EQ files (paths from apo_setup_info).
    #[serde(default)]
    pub files: Vec<String>,
    /// "Disable “Start with Windows” in EQ Switcher".
    #[serde(default)]
    #[ts(optional)]
    pub eq_switcher_autostart_off: Option<bool>,
    /// "Close EQ Switcher".
    #[serde(default)]
    #[ts(optional)]
    pub eq_switcher_quit: Option<bool>,
}

/// What Add to APO left to say: the problems, together in one warning "Add AutoEQ Studio to APO" (a paragraph each),
/// none when all went well. config.txt not written is an error instead ("Couldn't update config.txt: …"): the dialog
/// stays open.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct SetupDone {
    pub problems: Vec<String>,
    pub words: Option<String>,
}

/// What apo_open opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum ApoPlace {
    /// APO's config folder (Settings, and the banner when it isn't writable).
    Config,
    /// AutoEQ Studio's profiles folder in it (Profiles' "Open the profiles folder").
    Profiles,
    /// APO's Configurator.
    Configurator,
    /// Equalizer APO's download page (the banner's "Get Equalizer APO").
    Download,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ApoOpen {
    pub what: ApoPlace,
}

impl Default for ApoOpen {
    fn default() -> ApoOpen {
        ApoOpen { what: ApoPlace::Config }
    }
}

pub const COMMANDS: &[Command] = &[
    Command::new::<NoArgs, SetupInfo>("apo_setup_info"),
    Command::new::<SetupArgs, SetupDone>("apo_add"),
    Command::new::<NoArgs, ()>("apo_remove"),
    Command::new::<ApoOpen, ()>("apo_open"),
];

pub const EVENTS: &[Event] = &[];

/// The words of APO's EQ Switcher line, by whether AutoEQ Studio has EQ Switcher's profiles (no period at the end:
/// the owner's words).
fn eq_switcher_note(has_its_profiles: bool) -> String {
    let more = if has_its_profiles {
        " (AutoEQ Studio has your EQ Switcher profiles and selections)"
    } else {
        " (AutoEQ Studio does not have the EQ Switcher profiles. Their EQ files are in the “EQ Switcher\\profiles” \
         folder of Equalizer APO. To add them, use “Import EQ files…” in Profiles)"
    };
    format!("“Include: EQ Switcher\\switcher.txt” belongs to EQ Switcher, which AutoEQ Studio replaces{more}")
}

/// The EQ files Set up offers: config.txt's (on or off, in APO's folder) that aren't a profile already.
fn offered(sw: &switcher::Switcher) -> Vec<PathBuf> {
    sw.apo().referenced_files().unwrap_or_default().into_iter().filter(|f| !sw.has_profile_like(f)).collect()
}

/// The set-up dialog's parts (SH-SU-01 to 05, SW-026 to 028), read as it opens.
pub fn apo_setup_info(s: &Studio) -> Result<SetupInfo, CmdError> {
    let part = shell(s)?;
    let autostart = winsys::autostart::eq_switcher_on(&*part.registry);
    let running = part.old_switcher.running();
    Ok(part.with_sw(s, |sw| {
        let text = sw.apo().read_config().unwrap_or_default();
        let others = Apo::others_on(&text);
        let line = others.iter().any(|l| l.contains("EQ Switcher"));
        let note = line.then(|| eq_switcher_note(sw.has_profiles_from(&s.places.eq_switcher_settings)));
        let files = offered(sw)
            .into_iter()
            .map(|f| {
                let path = f.to_string_lossy().into_owned();
                SetupFile { name: base::ntpath::basename(&path).to_owned(), path }
            })
            .collect::<Vec<_>>();
        let playing_note = match sw.playing() {
            (Some(_), Some(rec)) if !files.is_empty() && !rec.get("profiles").is_some_and(switcher::py::truthy) => {
                Some(format!("The enabled EQ file becomes the active EQ for {}", switcher::shown(Some(rec))))
            }
            _ => None,
        };
        SetupInfo {
            others,
            eq_switcher_note: note,
            eq_switcher_autostart: autostart,
            eq_switcher_running: running,
            files,
            playing_note,
        }
    }))
}

/// The files that config.txt's lines on now include (their whole paths as Windows compares them).
fn on_now(apo: &Apo, others: &[String]) -> Vec<String> {
    let config = apo.config.clone().unwrap_or_default().to_string_lossy().into_owned();
    others
        .iter()
        .filter_map(|line| {
            let rest = line.trim_start();
            let (word, file) = rest.split_once(':')?;
            word.trim().eq_ignore_ascii_case("include").then(|| {
                let file = file.trim().trim_matches('"');
                base::words::normcase(&base::ntpath::join(&config, file))
            })
        })
        .collect()
}

/// Add to APO (SH-SU-07, 08, SW-029), in 1.7.17's order: each ticked file made a profile (its refusal kept for the
/// end); config.txt written (its other lines turned off when ticked, AutoEQ Studio's line added; an error stops here
/// and is the box's words); the files that were on in config.txt onto the playing device when it has no profiles,
/// the first switched on; EQ Switcher's Start with Windows taken off and EQ Switcher asked to quit, when ticked.
pub fn apo_add(s: &Studio, a: SetupArgs) -> Result<SetupDone, CmdError> {
    let part = shell(s)?;
    let mut problems = Vec::new();
    part.with_sw(s, |sw| {
        let others = Apo::others_on(&sw.apo().read_config().unwrap_or_default());
        let on = on_now(sw.apo(), &others);
        let asked: Vec<String> = a.files.iter().map(|f| base::words::normcase(f)).collect();
        let mut added_on = Vec::new();
        // (only the files the dialog offered: the page can't make a profile of any other file this way)
        for f in offered(sw) {
            let here = base::words::normcase(&f.to_string_lossy());
            if !asked.contains(&here) {
                continue;
            }
            match sw.import_profile(&f, None) {
                Ok(id) => {
                    if on.contains(&here) {
                        added_on.push(id);
                    }
                }
                Err(e) => problems.push(format!("{}: {e}", base::ntpath::basename(&f.to_string_lossy()))),
            }
        }
        sw.add_to_apo(a.turn_off.unwrap_or(true)).map_err(|e| words(format!("Couldn't update config.txt: {e}")))?;
        let playing = match sw.playing() {
            (Some(key), Some(rec)) if !rec.get("profiles").is_some_and(switcher::py::truthy) => Some(key.to_owned()),
            _ => None,
        };
        if let Some(key) = playing {
            for (i, id) in added_on.iter().enumerate() {
                if let Err(e) = sw.add_to_device(&key, id, i == 0, None, false) {
                    base::log::say(&format!("A file of config.txt couldn't be put on the playing device: {e}"));
                }
            }
        }
        Ok::<(), CmdError>(())
    })?;
    if a.eq_switcher_autostart_off.unwrap_or(false)
        && let Err(e) = winsys::autostart::eq_switcher_off(&*part.registry)
    {
        problems.push(format!("Couldn't disable “Start with Windows” in EQ Switcher: {}", winsys::registry::words(&e)));
    }
    if a.eq_switcher_quit.unwrap_or(false) && !part.old_switcher.quit() {
        problems.push(
            "EQ Switcher is running and couldn't be closed automatically. Close it from its tray icon.".to_owned(),
        );
    }
    let words = (!problems.is_empty()).then(|| problems.join("\n\n"));
    Ok(SetupDone { problems, words })
}

/// Remove AutoEQ Studio from APO (after its question): its line out of config.txt, the lines it turned off on again;
/// profiles kept. An error is its box's words.
pub fn apo_remove(s: &Studio) -> Result<(), CmdError> {
    shell(s)?.with_sw(s, |sw| sw.remove_from_apo()).map_err(|e| words(e.to_string()))
}

/// A folder opened in File Explorer, or "Folder not found: <folder>" (the box "Open the folder").
fn open_folder(s: &Studio, folder: Option<&Path>) -> Result<(), CmdError> {
    match folder {
        Some(f) if f.is_dir() => {
            programs::open(&*s.shell, &Target::Folder(f.to_path_buf())).map_err(|e| words(e.to_string()))
        }
        Some(f) => Err(words(format!("Folder not found: {}", f.display()))),
        None => Ok(()),
    }
}

/// APO's config folder, AutoEQ Studio's profiles folder, APO's Configurator or its download page (SW-008, 009,
/// SH-PR-12, SH-BN-01 to 03): "Folder not found: …", "Couldn't open APO Configurator: …" (Windows' "allow changes?"
/// answered No says nothing), offline: "Offline: untick Offline in Settings to open websites".
pub fn apo_open(s: &Studio, a: ApoOpen) -> Result<(), CmdError> {
    let part = shell(s)?;
    let apo = part.with_sw(s, |sw| sw.apo().clone());
    match a.what {
        ApoPlace::Config => open_folder(s, apo.config.as_deref()),
        ApoPlace::Profiles => open_folder(s, apo.found().then(|| apo.profiles()).as_deref()),
        ApoPlace::Configurator => {
            let Some(exe) = apo.configurator() else { return Ok(()) };
            let program = part.exe.parent().map(Path::to_path_buf).unwrap_or_default();
            let mine = [program.as_path(), s.places.program.as_path()];
            match programs::start_configurator(&*s.shell, &exe, &mine) {
                Ok(Started::Started | Started::Declined) => Ok(()),
                Err(e) => Err(words(format!("Couldn't open APO Configurator: {e}"))),
            }
        }
        ApoPlace::Download => crate::settings::open_url(s, crate::settings::OpenUrl { url: APO_DOWNLOAD.to_owned() }),
    }
}
