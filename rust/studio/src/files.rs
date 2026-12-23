//! Your files in Make an EQ (plan 2.5, service.py's files_add, files_remove, files_move, use and target_save; and the
//! move from older copies' places at the first opening, ui\your_files.py's offer_move): each change of your files
//! saves the settings it changes and has This PC's list follow at once (library's refresh_app: BE-FILE-15).

use std::path::{Path, PathBuf};

use base::pyjson::{Dict, Value};
use eqset::py;
use serde::{Deserialize, Serialize};
use store::Kind;
use ts_rs::TS;

use crate::contract::{CmdError, Command, Event, NoArgs};
use crate::eq::{InputsRigs, ListOnlyAnswer, SourceArgs, Studio, args, base_name, stem_of, words};

/// A file as the page sends it: its name and its text.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct NamedText {
    pub name: String,
    pub content: String,
}

/// files_add's request: one file (name and content), several as one set ("files": a traced device's channels), or
/// files of this PC by path ("paths": Add…'s From this PC…, each read within 20 MB); into "target", "measurement", or
/// by its name ("auto" or none); "source": the database entry a trace came from.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct AddArgs {
    #[serde(default)]
    #[ts(optional, type = "Record<string, unknown>")]
    pub settings: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub name: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub content: Option<Value>,
    #[serde(default)]
    #[ts(optional, as = "Option<Vec<NamedText>>")]
    pub files: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "string[]")]
    pub paths: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "\"target\" | \"measurement\" | \"auto\"")]
    pub kind: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "Record<string, string>")]
    pub source: Option<Value>,
}

/// What an add or an average answers: where the files went, their names as stored (`name`: the first; with targets
/// added by path, the last, the one in use), and the settings and lists with them in use.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct FilesAdded {
    #[ts(type = "\"target\" | \"measurement\"")]
    pub kind: Kind,
    pub name: String,
    pub names: Vec<String>,
    #[ts(type = "Record<string, unknown>")]
    pub settings: Value,
    pub inputs: InputsRigs,
    /// An add by paths: each file that couldn't be read or added, as the box titled "Add" says it (EQ-FILES-09), while
    /// the others are added. The other adds answer an error instead.
    pub said: Vec<String>,
}

/// files_remove's and files_move's request: the folder the files are in now, and their names (or one name).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct NamesArgs {
    #[serde(default)]
    #[ts(optional, type = "Record<string, unknown>")]
    pub settings: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "\"target\" | \"measurement\"")]
    pub kind: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "string[]")]
    pub names: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub name: Option<Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct FilesRemoved {
    pub inputs: InputsRigs,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct FileMoved {
    pub name: String,
    #[ts(type = "Record<string, unknown>")]
    pub settings: Value,
    pub inputs: InputsRigs,
}

/// A Use: the files it put in use, those it made (Undo removes only these) and the file choice before it.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct FilesUsed {
    #[ts(type = "\"target\" | \"measurement\"")]
    pub kind: Kind,
    pub name: String,
    pub names: Vec<String>,
    pub created: Vec<String>,
    /// The settings' "files" part before the Use.
    #[ts(type = "Record<string, unknown>")]
    pub before: Value,
    #[ts(type = "Record<string, unknown>")]
    pub settings: Value,
    pub inputs: InputsRigs,
}

/// A Use, or the entry to trace from its website.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(untagged)]
pub enum UseAnswer {
    Used(Box<FilesUsed>),
    ListOnly(ListOnlyAnswer),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct TargetSaveArgs {
    #[serde(default)]
    #[ts(optional, type = "Record<string, unknown>")]
    pub settings: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub name: Option<Value>,
}

/// The adjusted target saved and in use; "before": the settings before (Undo).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct TargetSaved {
    pub name: String,
    #[ts(type = "Record<string, unknown>")]
    pub settings: Value,
    #[ts(type = "Record<string, unknown>")]
    pub before: Value,
    pub inputs: InputsRigs,
}

/// The offer at Make an EQ's first opening: your files' folder, the older copies' folders holding files of yours, and
/// how many files they hold ("offer" false: nothing to move).
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct OldPlaces {
    pub offer: bool,
    pub folder: String,
    pub places: Vec<String>,
    pub count: usize,
}

/// The answer to the offer: "move" (into `folder` when you chose a different one), or "later" (asked again at the
/// next opening).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct MoveOldArgs {
    #[serde(default)]
    #[ts(optional, type = "\"move\" | \"later\"")]
    pub choice: Option<Value>,
    #[serde(default)]
    #[ts(optional, type = "string")]
    pub folder: Option<Value>,
}

/// What the move did (the page writes the words, lib\forms\your-files.ts): the files moved, those kept beside a
/// different file of their name, the highest copy number given, and the folder they went to.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
pub struct OldMoved {
    #[serde(flatten)]
    pub moved: backup::userfiles::Moved,
    pub folder: String,
}

pub const COMMANDS: &[Command] = &[
    Command::new::<AddArgs, FilesAdded>("files_add"),
    Command::new::<NamesArgs, FilesRemoved>("files_remove"),
    Command::new::<NamesArgs, FileMoved>("files_move"),
    Command::new::<SourceArgs, UseAnswer>("files_use"),
    Command::new::<TargetSaveArgs, TargetSaved>("target_save"),
    Command::new::<NoArgs, OldPlaces>("files_old_places"),
    Command::new::<MoveOldArgs, OldMoved>("files_move_old"),
];

pub const EVENTS: &[Event] = &[];

/// The settings' "files" part (the file choice).
fn files_part(cfg: &Value) -> Value {
    cfg.get("files").cloned().unwrap_or_default()
}

/// A database entry as the record of where files came from keeps it.
fn entry_record(e: &databases::Entry) -> Dict {
    let mut d = Dict::new();
    for (k, v) in [("site_url", &e.site_url), ("site", &e.site), ("sub", &e.sub), ("name", &e.name)] {
        d.insert(k.to_owned(), Value::from(v.as_str()));
    }
    d
}

/// The files of an add sent with their text: one file, or a set.
fn files_of(a: &AddArgs) -> Result<Vec<(String, String)>, CmdError> {
    if let Some(Value::List(many)) = &a.files
        && !many.is_empty()
    {
        let pairs: Option<Vec<(String, String)>> = many
            .iter()
            .map(|f| Some((f.get("name")?.as_str()?.to_owned(), f.get("content")?.as_str()?.to_owned())))
            .collect();
        return pairs.ok_or_else(|| words("Each file must have a name and content"));
    }
    Ok(vec![(args::text(a.name.as_ref(), "name")?, args::text(a.content.as_ref(), "content")?)])
}

/// Where an add goes: the kind asked for, or by the first file's name.
fn add_kind(a: &AddArgs, first: &str) -> Result<Kind, CmdError> {
    match a.kind.as_ref() {
        None | Some(Value::Null) => Ok(store::inputs::guess_kind(first)),
        Some(Value::Str(k)) if k.is_empty() || k == "auto" => Ok(store::inputs::guess_kind(first)),
        other => args::kind(other),
    }
}

/// Add's words for a file or a set that couldn't be added (ui\eq_page_files.py add_files): one file's name isn't
/// said twice when the reason starts with it; a set's names all come first.
fn could_not_add(batch: &[(String, String)], reason: &str) -> String {
    if let [(one, _)] = batch
        && (reason.starts_with(&format!("{one}: ")) || reason.starts_with(&format!("{one}.txt: ")))
    {
        return format!("Couldn't add {reason}");
    }
    let names: Vec<&str> = batch.iter().map(|(n, _)| n.as_str()).collect();
    format!("Couldn't add {}: {reason}", names.join(", "))
}

/// A dropped, pasted, browsed or traced file into the app (/api/files/add): a target becomes the target in use, a
/// measurement the one in use; a set gets one number for all when a name is taken. A source names the database a trace
/// came from (examined before anything is written: one of a wrong type, or of a database the app doesn't know, is
/// ignored and the add goes on); without one, a new file loses an old record of its name (BE-FILE-08, 09).
pub fn files_add(s: &Studio, a: AddArgs) -> Result<FilesAdded, CmdError> {
    let mut cfg = s.cfg_from(a.settings.as_ref())?;
    let source = store::inputs::source_of(a.source.as_ref())
        .filter(|src| src.get("site_url").and_then(Value::as_str).is_some_and(|u| s.lists.find_site(u).is_some()));
    let by_path = !matches!(&a.files, Some(Value::List(many)) if !many.is_empty());
    if by_path
        && let Some(Value::List(paths)) = &a.paths
        && !paths.is_empty()
    {
        return add_paths(s, &a, cfg, paths, source.as_ref());
    }
    let files = files_of(&a)?;
    let kind = add_kind(&a, &files[0].0)?;
    let added = s.store.inputs.add_recorded(kind, &files, source.as_ref(), &s.store.sources)?;
    s.store.inputs.use_added(&mut cfg, kind, &added.names).map_err(|e| words(e.to_string()))?;
    s.save_settings(&cfg)?;
    s.library.refresh_app();
    Ok(FilesAdded {
        kind,
        name: added.names.first().cloned().unwrap_or_default(),
        names: added.names,
        inputs: s.inputs(&cfg)?,
        settings: cfg,
        said: Vec::new(),
    })
}

/// Add…'s From this PC… (ui\eq_page_files.py add_files): the picked files read within 20 MB, a measurement's as one
/// set, targets each on its own (the last one added is in use). A file that can't be read, or a set or a target that
/// can't be added, is said, and the others are added all the same.
fn add_paths(
    s: &Studio,
    a: &AddArgs,
    mut cfg: Value,
    paths: &[Value],
    source: Option<&Dict>,
) -> Result<FilesAdded, CmdError> {
    let paths: Vec<&Path> = paths
        .iter()
        .map(|p| p.as_str().map(Path::new).ok_or_else(|| words("Missing paths")))
        .collect::<Result<_, _>>()?;
    let kind = add_kind(a, &base_name(paths[0]))?;
    let mut said = Vec::new();
    let mut read = Vec::new();
    for p in paths {
        match crate::eq::read_curve_text(p) {
            Ok(text) => read.push((base_name(p), text)),
            Err(e) => said.push(format!("Couldn't add {}: {e}", base_name(p))),
        }
    }
    let batches: Vec<&[(String, String)]> = match kind {
        _ if read.is_empty() => Vec::new(),
        Kind::Measurement => vec![&read[..]],
        Kind::Target => read.chunks(1).collect(),
    };
    let mut names = Vec::new();
    for batch in batches {
        match s.store.inputs.add_recorded(kind, batch, source, &s.store.sources) {
            Ok(added) => {
                s.store.inputs.use_added(&mut cfg, kind, &added.names).map_err(|e| words(e.to_string()))?;
                names.extend(added.names);
            }
            Err(e) => said.push(could_not_add(batch, &e.to_string())),
        }
    }
    if !names.is_empty() {
        s.save_settings(&cfg)?;
        s.library.refresh_app();
    }
    let name = match kind {
        Kind::Target => names.last(),
        Kind::Measurement => names.first(),
    };
    Ok(FilesAdded {
        kind,
        name: name.cloned().unwrap_or_default(),
        names,
        inputs: s.inputs(&cfg)?,
        settings: cfg,
        said,
    })
}

/// Files removed from the app for good, with their records (Find…'s Delete…, the Undo of an add, a Use, an average or
/// a target saved).
pub fn files_remove(s: &Studio, a: NamesArgs) -> Result<FilesRemoved, CmdError> {
    let cfg = s.cfg_from(a.settings.as_ref())?;
    let names = args::names(a.names.as_ref(), a.name.as_ref())?;
    let kind = args::kind(a.kind.as_ref())?;
    s.store.inputs.remove_recorded(kind, &names, &s.store.sources)?;
    s.save_settings(&cfg)?;
    s.library.refresh_app();
    Ok(FilesRemoved { inputs: s.inputs(&cfg)? })
}

/// A file put in the wrong box moved to the other folder ("kind": the folder it is in now): a file now a target is
/// the target in use, one now a measurement the one in use.
pub fn files_move(s: &Studio, a: NamesArgs) -> Result<FileMoved, CmdError> {
    let mut cfg = s.cfg_from(a.settings.as_ref())?;
    let kind = args::kind(a.kind.as_ref())?;
    let name = s.store.inputs.move_file(kind, &args::text(a.name.as_ref(), "name")?)?;
    s.store.inputs.use_moved(&mut cfg, kind, &name).map_err(|e| words(e.to_string()))?;
    s.save_settings(&cfg)?;
    s.library.refresh_app();
    Ok(FileMoved { name, inputs: s.inputs(&cfg)?, settings: cfg })
}

/// A row of Find… or Other measurements copied into the app and put in use (/api/use): a measurement replaces the
/// ticked ones, a target becomes the target in use (its first file only); a database entry is downloaded first and
/// recorded with its database. One the app can't download answers the entry to trace from its website.
pub fn files_use(s: &Studio, a: SourceArgs) -> Result<UseAnswer, CmdError> {
    let mut cfg = s.cfg_from(a.settings.as_ref())?;
    let as_kind = match a.as_kind.as_ref() {
        None | Some(Value::Null) => None,
        Some(Value::Str(k)) if k.is_empty() => None,
        other => Some(args::kind(other)?),
    };
    let (files, name, found_kind) = match s.source_files(&a) {
        Ok(found) => found,
        Err(Ok(lo)) => return Ok(UseAnswer::ListOnly(ListOnlyAnswer { list_only: lo })),
        Err(Err(e)) => return Err(e),
    };
    let kind = as_kind.unwrap_or(found_kind);
    let files: Vec<PathBuf> = if kind == Kind::Measurement { files } else { files.into_iter().take(1).collect() };
    let before = files_part(&cfg);
    let texts = files
        .iter()
        .map(|f| Ok((base_name(f), crate::eq::read_curve_text(f)?)))
        .collect::<Result<Vec<_>, CmdError>>()?;
    let source = match (a.src.as_ref().and_then(Value::as_str), a.id.as_ref().and_then(Value::as_str)) {
        (Some("db"), Some(id)) => Some(entry_record(&s.lists.item(id).map_err(words)?)),
        _ => None,
    };
    let added = s.store.inputs.add_recorded(kind, &texts, source.as_ref(), &s.store.sources)?;
    match kind {
        Kind::Target => s.store.inputs.use_added(&mut cfg, kind, &added.names),
        Kind::Measurement => s.store.inputs.use_only(&mut cfg, &added.names),
    }
    .map_err(|e| words(e.to_string()))?;
    s.save_settings(&cfg)?;
    s.library.refresh_app();
    Ok(UseAnswer::Used(Box::new(FilesUsed {
        kind,
        name,
        names: added.names,
        created: added.created,
        before,
        inputs: s.inputs(&cfg)?,
        settings: cfg,
    })))
}

/// The gains of Adjust the target (one not 0: something to save).
pub const ADJUST_GAINS: [&str; 6] = ["tilt", "bass_gain", "halftilt_gain", "ear_gain", "treble_gain", "air_gain"];

/// The target as adjusted saved as a target of its own and put in use, the adjustments back to 0 (they're in it now):
/// made for the target's own rig (before any rig change) and recorded with that rig as "your adjusted <target>", so it
/// is converted for a measurement as the original was (BE-FILE-14).
pub fn target_save(s: &Studio, a: TargetSaveArgs) -> Result<TargetSaved, CmdError> {
    let mut cfg = s.cfg_from(a.settings.as_ref())?;
    let name = base::words::strip(&args::text(a.name.as_ref(), "name")?).to_owned();
    if name.is_empty() {
        return Err(words("Enter a target name"));
    }
    let (target, measurements) = s.store.inputs.selected(&cfg)?;
    let adjusted =
        ADJUST_GAINS.iter().any(|k| py::get_path(&cfg, &format!("target_adjust.{k}")).is_some_and(py::truthy));
    if !adjusted {
        return Err(words("No target adjustments to save"));
    }
    let mut plain = cfg.clone();
    py::set_path(&mut plain, "rig_convert.enabled", Value::Bool(false));
    let l = crate::eq::load_curves(&s.rigs, &plain, target.clone(), measurements)?;
    let mut text = String::from("frequency,raw\n");
    for (f, v) in l.curves.f.iter().zip(&l.curves.target) {
        text.push_str(&format!("{f:.2},{v:.3}\n"));
    }
    let before = cfg.clone();
    let names = s.store.inputs.add_files(Kind::Target, &[(format!("{name}.csv"), text)])?;
    let fname = names.first().cloned().unwrap_or_default();
    let rig = s.rigs.target_rig(&base_name(&target), &s.rigs.sources()).rig;
    match rig {
        Some(rig) if !rig.is_empty() => {
            let mut rec = Dict::new();
            rec.insert("site".to_owned(), Value::from(format!("{}{}", rigs::ADJUSTED, stem_of(&target))));
            rec.insert("rig".to_owned(), Value::from(rig));
            s.store.sources.record(std::slice::from_ref(&fname), &rec);
        }
        _ => s.store.sources.forget(std::slice::from_ref(&fname)),
    }
    py::set_path(&mut cfg, "files.active_target", Value::from(fname.as_str()));
    for k in ADJUST_GAINS {
        py::set_path(&mut cfg, &format!("target_adjust.{k}"), Value::Float(0.0));
    }
    s.save_settings(&cfg)?;
    s.library.refresh_app();
    Ok(TargetSaved { name: fname, inputs: s.inputs(&cfg)?, settings: cfg, before })
}

/// files_old_places, from these older copies' folders (None: the usual ones; a test copy has none).
pub fn files_old_places_in(s: &Studio, bases: Option<&[PathBuf]>) -> OldPlaces {
    let (pairs, sources) = backup::userfiles::old_places(&s.places, bases);
    OldPlaces {
        offer: !pairs.is_empty() || !sources.is_empty(),
        folder: s.places.root.to_string_lossy().into_owned(),
        places: backup::userfiles::offered_places(&pairs, &sources),
        count: backup::userfiles::count_files(&pairs),
    }
}

/// The move offered at Make an EQ's first opening (EW-Y01, 05): what older copies left in their folders.
pub fn files_old_places(s: &Studio) -> Result<OldPlaces, CmdError> {
    Ok(files_old_places_in(s, None))
}

/// files_move_old, from these older copies' folders (None: the usual ones).
pub fn files_move_old_in(s: &Studio, a: MoveOldArgs, bases: Option<&[PathBuf]>) -> Result<OldMoved, CmdError> {
    let mut places = s.places.clone();
    let none = |folder: &Path| OldMoved {
        moved: backup::userfiles::Moved::default(),
        folder: folder.to_string_lossy().into_owned(),
    };
    if a.choice.as_ref().and_then(Value::as_str) != Some("move") {
        return Ok(none(&places.root));
    }
    if let Some(chosen) = a.folder.as_ref().and_then(Value::as_str).filter(|f| !f.is_empty()) {
        let chosen = PathBuf::from(chosen);
        if let Some(problem) = backup::userfiles::problem_with(&s.places, &chosen) {
            return Err(words(problem));
        }
        let [targets, measurements, saved_eqs] = backup::userfiles::kind_folders(&chosen);
        (places.targets, places.measurements, places.saved_eqs, places.root) =
            (targets, measurements, saved_eqs, chosen);
    }
    let (pairs, sources) = backup::userfiles::old_places(&places, bases);
    let moved = backup::userfiles::move_all(&pairs, &sources, &s.places.sources).map_err(|e| words(e.to_string()))?;
    s.library.refresh_app();
    Ok(OldMoved { moved, folder: places.root.to_string_lossy().into_owned() })
}

/// The move of your files from older copies' folders (EW-Y02 to 04): a move never replaces a file; the records of
/// where they came from are merged. Saving a different folder for your files (and the restart) is Settings' part.
pub fn files_move_old(s: &Studio, a: MoveOldArgs) -> Result<OldMoved, CmdError> {
    files_move_old_in(s, a, None)
}
