//! Equalizer APO and Set up (plan 2.7's apo_*; ui\setup_dialog.py, settings_screen.py's APO buttons and
//! window.py's banner actions): what the dialog "Add Timbre to Equalizer APO" offers, its steps, Remove
//! Timbre from APO, and APO's folders, its Configurator and its download page opened. For W3 and W1.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use switcher::{Apo, Switcher};
use ts_rs::TS;
use winsys::programs::{self, Started, Target};

use crate::contract::{CmdError, Command, Event, NoArgs};
use crate::eq::{Studio, lock, words};
use crate::shell::shell;

/// Equalizer APO's download page (paths.APO_DOWNLOAD).
pub const APO_DOWNLOAD: &str = "https://sourceforge.net/projects/equalizerapo/";

/// What the dialog "Add Timbre to Equalizer APO" shows (SH-SU-01 to 05), read as it opens.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct SetupInfo {
    /// config.txt's lines that are on and aren't Timbre's (the part "Lines in config.txt", with "Disable
    /// them" ticked).
    pub others: Vec<String>,
    /// The part "EQ Switcher": its note (with its line in config.txt), and its two tick boxes when they apply.
    pub eq_switcher_note: Option<String>,
    pub eq_switcher_autostart: bool,
    pub eq_switcher_running: bool,
    /// The EQ files config.txt includes (on or off) in APO's folder that aren't profiles yet: each ticked.
    pub files: Vec<SetupFile>,
    /// "The enabled EQ file becomes the active EQ for <device>" (the playing device has no profiles). Also with no
    /// files: the enabled one is a profile already (a try before this one made it).
    pub playing_note: Option<String>,
    /// The name of the backup of config.txt that Set up makes.
    pub backup: String,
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

/// What Add to APO left to say: the problems, together in one warning "Add Timbre to APO" (a paragraph each),
/// none when all went well. A step it can't go on without is an error instead ("Couldn't update config.txt: …", or why
/// the EQ that is on couldn't be kept): the dialog stays open, to try again.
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
    /// Timbre's profiles folder in it (Profiles' "Open the profiles folder").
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

/// The words of APO's EQ Switcher line, by whether Timbre has EQ Switcher's profiles (no period at the end:
/// the owner's words).
fn eq_switcher_note(has_its_profiles: bool) -> String {
    let more = if has_its_profiles {
        " (Timbre has your EQ Switcher profiles and selections)"
    } else {
        " (Timbre does not have the EQ Switcher profiles. Their EQ files are in the “EQ Switcher\\profiles” \
         folder of Equalizer APO. To add them, use “Import EQ files” in Profiles)"
    };
    format!("“Include: EQ Switcher\\switcher.txt” belongs to EQ Switcher, which Timbre replaces{more}")
}

/// The EQ files Set up offers: config.txt's (on or off, in APO's folder) that aren't a profile already.
fn offered(sw: &Switcher) -> Vec<PathBuf> {
    sw.apo().referenced_files().unwrap_or_default().into_iter().filter(|f| !sw.has_profile_like(f)).collect()
}

/// The EQ files the dialog offered when it last opened (none: it hasn't yet). An enabled file it didn't offer was never
/// yours to untick.
#[derive(Default)]
struct Offered(Mutex<Option<Vec<String>>>);

/// Whether no EQ is lost when the line of an enabled file that can't be a profile goes off: it has no EQ, or it is EQ
/// Switcher's own, which Timbre replaces (the dialog's note says so).
fn nothing_lost(apo: &Apo, file: &Path, why: &switcher::profiles::Error) -> bool {
    let switchers = || {
        let own = apo.config.clone().unwrap_or_default().join("EQ Switcher").join("switcher.txt");
        base::words::normcase(&own.to_string_lossy()) == base::words::normcase(&file.to_string_lossy())
    };
    match why {
        // (the words for a file without an EQ are those for an empty one)
        switcher::profiles::Error::NotAnEqFile(why) => {
            eqtext::summary("").is_err_and(|none| none.0 == why.0) || switchers()
        }
        switcher::profiles::Error::Io(_) => switchers(),
    }
}

/// Whether an enabled file's EQ would be lost with its line: the file is there, is no profile yet and can't be made one
/// (another program holds it, or a profile can't hold it: an "Include:" or "Device:" line, say, or over 2 MB).
fn cant_keep(sw: &Switcher, file: &Path) -> bool {
    file.is_file()
        && profile_like(sw, file).is_none()
        && switcher::profiles::read_eq(file).is_err_and(|why| !nothing_lost(sw.apo(), file, &why))
}

/// The set-up dialog's parts (SH-SU-01 to 05, SW-026 to 028), read as it opens. An enabled EQ file that another program
/// holds then, or that a profile can't hold, isn't among the files, and nothing says that an enabled file becomes the
/// device's EQ (1.7.17 said so as soon as any file was offered, also one that is off): Add to APO stops and says why.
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
        *lock(&s.part(|_| Offered::default()).0) = Some(files.iter().map(|f| f.path.clone()).collect());
        let on = on_now(sw.apo(), &others);
        // (an enabled file that is a profile already isn't offered, but goes onto the device all the same)
        let same = |a: &str, b: &str| base::words::normcase(a) == base::words::normcase(b);
        let becomes = |f: &String| {
            let file = Path::new(f);
            files.iter().any(|o| same(&o.path, f)) || sw.has_profile_like(file) || profile_like(sw, file).is_some()
        };
        let playing_note = match sw.playing() {
            (Some(_), Some(rec))
                if !rec.get("profiles").is_some_and(switcher::py::truthy)
                    && on.iter().any(becomes)
                    && !on.iter().any(|f| cant_keep(sw, Path::new(f))) =>
            {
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
            backup: sw.apo().names().backup.to_owned(),
        }
    }))
}

/// The files in APO's folder that config.txt's lines on now include (their whole paths, named as the lines name them).
fn on_now(apo: &Apo, others: &[String]) -> Vec<String> {
    let folder = apo.config.clone().unwrap_or_default();
    let config = folder.to_string_lossy().into_owned();
    others
        .iter()
        .filter_map(|line| {
            let rest = line.trim_start();
            let (word, file) = rest.split_once(':')?;
            word.trim().eq_ignore_ascii_case("include").then(|| {
                let file = file.trim().trim_matches('"');
                base::ntpath::join(&config, file)
            })
        })
        .filter(|file| base::files::inside(Path::new(file), &folder))
        .collect()
}

/// The profile an EQ file already is (Switcher::has_profile_like's rules): the one made from it with its bytes, else
/// one with its bytes, else the one made from it and changed since; none whose own file is gone, as it plays nothing.
fn profile_like(sw: &Switcher, file: &Path) -> Option<String> {
    let here = base::words::normcase(&switcher::py::abspath(file).to_string_lossy());
    let raw = std::fs::read(file).ok();
    let folder = sw.apo().profiles();
    let rank = |id: &String| {
        let p = sw.profile(id)?;
        let from = p.source.is_some_and(|s| base::words::normcase(&s) == here);
        let own = std::fs::read(folder.join(&p.file)).ok()?;
        let same = raw.as_ref() == Some(&own);
        match (from, same) {
            (true, true) => Some(0),
            (false, true) => Some(1),
            (true, false) => Some(2),
            (false, false) => None,
        }
    };
    sw.profiles().keys().filter_map(|id| Some((rank(id)?, id))).min_by_key(|(rank, _)| *rank).map(|(_, id)| id.clone())
}

/// An EQ file Set up looks at.
struct Candidate {
    path: PathBuf,
    ticked: bool,
    /// The dialog offered it when it opened (never opened: it could offer it now).
    offered: bool,
    /// Its line in config.txt is on.
    on: bool,
    /// config.txt names it and it reads as an EQ (so the dialog offers it while it is no profile).
    named: bool,
    /// The profile it already is.
    profile: Option<String>,
}

/// The EQ files Set up looks at: those config.txt names, then the ones ticked, or on in config.txt, that can't be read
/// as an EQ now (another program holds them, or a profile can't hold them). Each one's profile is looked up before any
/// is made.
fn candidates(sw: &Switcher, ticked: &[String], offered: Option<&[String]>, on: &[String]) -> Vec<Candidate> {
    let folder = sw.apo().config.clone().unwrap_or_default();
    let mut paths: Vec<(PathBuf, bool)> =
        sw.apo().referenced_files().unwrap_or_default().into_iter().map(|f| (f, true)).collect();
    let same = |a: &Path, b: &str| base::words::normcase(&a.to_string_lossy()) == base::words::normcase(b);
    for f in ticked.iter().chain(on) {
        if base::files::inside(Path::new(f), &folder) && !paths.iter().any(|(p, _)| same(p, f)) {
            paths.push((PathBuf::from(f), false));
        }
    }
    paths
        .into_iter()
        .map(|(path, named)| Candidate {
            ticked: ticked.iter().any(|t| same(&path, t)),
            offered: offered.map_or(named, |all| all.iter().any(|o| same(&path, o))),
            on: on.iter().any(|o| same(&path, o)),
            named,
            profile: profile_like(sw, &path),
            path,
        })
        .collect()
}

/// Add to APO (SH-SU-07, 08, SW-029): each ticked file made a profile (its refusal kept for the end), or the profile it
/// already is used (a try before this one stopped after making it); the files that are on in config.txt onto the
/// playing device when it has no profiles, the first switched on (not with "Disable them" unticked: their lines stay
/// on, and 1.7.17 then applied them twice); config.txt written (its other lines turned off when ticked, Timbre's
/// line added); EQ Switcher's Start with Windows taken off and EQ Switcher asked to quit, when ticked.
///
/// An enabled EQ file's line goes off only once what takes its place on the playing device is written (1.7.17 wrote
/// config.txt first, and a device's EQ that couldn't be saved then went off with no word). An error before that, or
/// config.txt's own, is the box's words, with config.txt and the device as they were: the dialog stays open, to try
/// again. The enabled files that the dialog didn't offer count too when their lines are turned off: one that is a
/// profile already goes onto the device, and one that another program held when the dialog opened, or that a profile
/// can't hold, counts as ticked, so while it can't be made a profile this stops and says why (1.7.17 turned its line
/// off, with nothing in its place and no word); with "Disable them" unticked it goes on.
///
/// What goes off with nothing in its place: a file you unticked, EQ Switcher's switcher.txt, and every line that isn't
/// an Include of an EQ file in APO's folder (a filter in config.txt itself, a file elsewhere), all of them among the
/// lines the dialog shows; and every line when the playing device has profiles of its own or nothing plays.
pub fn apo_add(s: &Studio, a: SetupArgs) -> Result<SetupDone, CmdError> {
    let part = shell(s)?;
    let turn_off = a.turn_off.unwrap_or(true);
    let offered = lock(&s.part(|_| Offered::default()).0).clone();
    let mut problems = part.with_sw(s, |sw| add_to_apo(sw, &a.files, offered.as_deref(), turn_off))?;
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

/// Add to APO's steps in the switcher: the files that couldn't be made profiles, each with why.
fn add_to_apo(
    sw: &mut Switcher,
    ticked: &[String],
    offered: Option<&[String]>,
    turn_off: bool,
) -> Result<Vec<String>, CmdError> {
    let config_words = |e: std::io::Error| words(format!("Couldn't update config.txt: {e}"));
    if sw.read_only() {
        // (nothing may be saved: refused here with why, before anything changes)
        return sw.add_to_apo(turn_off).map(|_| Vec::new()).map_err(config_words);
    }
    let others = Apo::others_on(&sw.apo().read_config().unwrap_or_default());
    let on = on_now(sw.apo(), &others);
    // (the playing device, when it has no profiles)
    let device = match sw.playing() {
        (Some(key), Some(rec)) if !rec.get("profiles").is_some_and(switcher::py::truthy) => Some(key.to_owned()),
        _ => None,
    };
    let (mut problems, mut now_on) = (Vec::new(), Vec::new());
    let (mut known, mut stop) = (false, false);
    for f in candidates(sw, ticked, offered, &on) {
        let goes_off = f.on && turn_off;
        // (it couldn't be read as an EQ when the dialog opened: each file offered was ticked at first)
        let missed = goes_off && !f.ticked && !f.offered && f.profile.is_none() && !sw.has_profile_like(&f.path);
        let made = match f.profile {
            Some(id) if f.ticked || goes_off => {
                known = true;
                Ok(id)
            }
            // (not ticked, as the dialog didn't offer it: its profile's own file is gone)
            None if f.named && (f.ticked || missed || goes_off && device.is_some() && sw.has_profile_like(&f.path)) => {
                sw.import_profile(&f.path, None)
            }
            // (also one whose profile has lost its own file: it plays nothing)
            None if goes_off && !f.named && !f.ticked && !f.offered && f.path.is_file() => {
                match sw.import_profile(&f.path, None) {
                    Err(why) if nothing_lost(sw.apo(), &f.path, &why) => continue,
                    made => made,
                }
            }
            // (why it can't be read; a file config.txt doesn't name is never made a profile this way)
            None if f.ticked => match switcher::profiles::read_eq(&f.path) {
                Err(e) => Err(e),
                Ok(_) => continue,
            },
            _ => continue,
        };
        match made {
            Ok(id) if f.on => now_on.push(id),
            Ok(_) => {}
            Err(e) => {
                problems.push(format!("{}: {e}", base::ntpath::basename(&f.path.to_string_lossy())));
                stop |= goes_off && device.is_some();
            }
        }
    }
    if stop {
        return Err(words(problems.join("\n\n")));
    }
    let done = (|| {
        let said = |e: std::io::Error| words(e.to_string());
        if known {
            // (a try that couldn't save left its profiles in memory only)
            sw.save().map_err(said)?;
        }
        // (their lines stay on: they play already, for every device)
        if let Some(key) = device.as_ref().filter(|_| turn_off) {
            for (i, id) in now_on.iter().enumerate() {
                sw.add_to_device(key, id, i == 0, None, false).map_err(said)?;
            }
        }
        // (a switcher.txt that can't be written is only logged by the switcher itself. Damaged settings hold it back
        // until something changes: config.txt's step below writes it then)
        if sw.apo().found() && !sw.hold() {
            sw.apo().write_switcher(&sw.sections()).map_err(said)?;
        }
        sw.add_to_apo(turn_off).map_err(config_words)
    })();
    if let (Err(_), Some(key), true) = (&done, &device, turn_off) {
        // (it had no profiles: all it has now came from here)
        for id in &now_on {
            if let Err(e) = sw.remove_from_device(key, id) {
                base::log::say(&format!("A file of config.txt couldn't be taken off the playing device again: {e}"));
            }
        }
    }
    done.map(|_| problems)
}

/// Remove Timbre from APO (after its question): its line out of config.txt, the lines it turned off on again;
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

/// APO's config folder, Timbre's profiles folder, APO's Configurator or its download page (SW-008, 009,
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
