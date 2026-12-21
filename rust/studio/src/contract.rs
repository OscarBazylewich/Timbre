//! The contract between the page and Rust (plan section 2): each command's argument and answer, each event's payload,
//! the error a command answers with, and the TypeScript the page reads them from.
//!
//! Each part's module has a table of its commands (`COMMANDS`) and its events (`EVENTS`); `PARTS` lists the parts.
//! From the tables come, in web\src\lib\api:
//! - types\<Name>.gen.ts: each Rust type the page sees (ts-rs's declaration of it, with its imports);
//! - <part>.gen.ts: the part's commands and events added to the page's maps (maps.ts) by `declare module "./maps"`,
//!   so call() and on() know each name's types and svelte-check finds a page that uses one wrongly.
//!
//! `cargo run -p studio --example write_types` writes them; tests\contract.rs fails while a file on disk differs
//! from what the tables would write (the tests' write guard keeps tests from writing into the project).

use std::any::TypeId;
use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde::{Deserialize, Serialize};
use ts_rs::{Config, TS, TypeVisitor};

/// A command's argument or answer whose part isn't built yet: any JSON (the part's unit gives it its type).
pub type Stub = serde_json::Value;

/// What a command answers when it fails (plan 2.3). The page throws it as a StudioError (lib\api\errors.ts) and shows
/// `words` where 1.7.17 shows them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CmdError {
    /// The app's own message ("Enter a target name", "Couldn't add …").
    Words { words: String },
    /// "<what>: Offline. Untick Offline in Settings to download."
    Offline { words: String },
    /// "Another EQ calculation is already in progress"
    Busy { words: String },
    /// A part of the request the page left out (a mistake of the page's: logged).
    Missing { field: String },
    /// A fault of the code: its words (the details go to the log).
    Internal { words: String },
}

impl CmdError {
    /// A command whose part isn't built yet (every stub's answer).
    pub fn not_built(command: &str) -> CmdError {
        CmdError::Internal { words: format!("{command}: not built yet") }
    }
}

impl std::fmt::Display for CmdError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CmdError::Words { words }
            | CmdError::Offline { words }
            | CmdError::Busy { words }
            | CmdError::Internal { words } => f.write_str(words),
            CmdError::Missing { field } => write!(f, "Missing {field}"),
        }
    }
}

/// The argument of a command that takes nothing: the page sends `{}` (lib\api\call.ts). Its type is the page kit's
/// own for "no input" (maps.ts), so call("name") needs no second argument.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct NoArgs {}

/// A Rust type as the page sees it: its TypeScript name, and the types it brings with it.
#[derive(Clone, Copy)]
pub struct Ty {
    name: fn(&Config) -> String,
    collect: fn(&mut Types),
    named: fn(&mut Named),
}

impl Ty {
    pub const fn of<T: TS + 'static + ?Sized>() -> Ty {
        Ty { name: <T as TS>::name, collect: collect::<T>, named: named::<T> }
    }

    pub fn name(&self) -> String {
        (self.name)(&config())
    }
}

/// A command of the contract (plan 2.5 to 2.8 and 2.10): its name, its one argument (sent as `args`) and its answer.
#[derive(Clone, Copy)]
pub struct Command {
    pub name: &'static str,
    pub args: Ty,
    pub answer: Ty,
}

impl Command {
    pub const fn new<A: TS + 'static, R: TS + 'static>(name: &'static str) -> Command {
        Command { name, args: Ty::of::<A>(), answer: Ty::of::<R>() }
    }

    /// A command whose part isn't built yet: any argument, any answer (rust\app's stub answers "not built yet").
    pub const fn stub(name: &'static str) -> Command {
        Command::new::<Stub, Stub>(name)
    }
}

/// An event from Rust to the page (plan 2.9), or between the pages: its name and what it carries.
#[derive(Clone, Copy)]
pub struct Event {
    pub name: &'static str,
    pub payload: Ty,
}

impl Event {
    pub const fn new<P: TS + 'static>(name: &'static str) -> Event {
        Event { name, payload: Ty::of::<P>() }
    }

    /// An event whose part isn't built yet: any payload.
    pub const fn stub(name: &'static str) -> Event {
        Event::new::<Stub>(name)
    }
}

/// A part of the app with its own commands and events: one <part>.gen.ts for the page, one commands\<part>.rs in
/// rust\app.
pub struct Part {
    pub name: &'static str,
    pub commands: &'static [Command],
    pub events: &'static [Event],
}

pub const PARTS: &[Part] = &[
    Part { name: "eq", commands: crate::eq::COMMANDS, events: crate::eq::EVENTS },
    Part { name: "files", commands: crate::files::COMMANDS, events: crate::files::EVENTS },
    Part { name: "run", commands: crate::run::COMMANDS, events: crate::run::EVENTS },
    Part { name: "result", commands: crate::result::COMMANDS, events: crate::result::EVENTS },
    Part { name: "history", commands: crate::history::COMMANDS, events: crate::history::EVENTS },
    Part { name: "find", commands: crate::find::COMMANDS, events: crate::find::EVENTS },
    Part { name: "compare", commands: crate::compare::COMMANDS, events: crate::compare::EVENTS },
    Part { name: "listen", commands: crate::listen::COMMANDS, events: crate::listen::EVENTS },
    Part { name: "devices", commands: crate::devices::COMMANDS, events: crate::devices::EVENTS },
    Part { name: "profiles", commands: crate::profiles::COMMANDS, events: crate::profiles::EVENTS },
    Part { name: "settings", commands: crate::settings::COMMANDS, events: crate::settings::EVENTS },
    Part { name: "apo", commands: crate::apo::COMMANDS, events: crate::apo::EVENTS },
    Part { name: "backup", commands: crate::backup::COMMANDS, events: crate::backup::EVENTS },
    Part { name: "windows", commands: crate::windows::COMMANDS, events: crate::windows::EVENTS },
    Part { name: "help", commands: crate::help::COMMANDS, events: crate::help::EVENTS },
    Part { name: "tracer", commands: crate::tracer::COMMANDS, events: crate::tracer::EVENTS },
    Part { name: "wait", commands: crate::wait::COMMANDS, events: crate::wait::EVENTS },
];

/// Every command of every part.
pub fn commands() -> impl Iterator<Item = (&'static Part, &'static Command)> {
    PARTS.iter().flat_map(|p| p.commands.iter().map(move |c| (p, c)))
}

/// Every event of every part.
pub fn events() -> impl Iterator<Item = (&'static Part, &'static Event)> {
    PARTS.iter().flat_map(|p| p.events.iter().map(move |e| (p, e)))
}

/// ts-rs's settings for the page: 64-bit numbers as plain numbers (serde_json sends them so; ts-rs's own default,
/// bigint, would make the page's types lie).
fn config() -> Config {
    Config::new().with_large_int("number")
}

/// The first line of every file written from the tables.
pub const HEADER: &str =
    "// Made from Rust's types by `cargo run -p studio --example write_types` (rust\\studio): don't edit.\n";

/// One TypeScript type of its own file.
struct TypeFile {
    decl: String,
    docs: Option<String>,
    imports: BTreeSet<String>,
    rust: &'static str,
}

/// The types a table brings with it, each once, by its TypeScript name.
pub struct Types {
    cfg: Config,
    seen: HashSet<TypeId>,
    found: BTreeMap<String, TypeFile>,
    clashes: Vec<String>,
}

impl TypeVisitor for Types {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        if T::output_path().is_none() || !self.seen.insert(TypeId::of::<T>()) {
            return;
        }
        let ident = T::ident(&self.cfg);
        let imports = T::dependencies(&self.cfg).into_iter().map(|d| d.ts_name).filter(|n| *n != ident).collect();
        let file = TypeFile { decl: T::decl(&self.cfg), docs: T::docs(), imports, rust: std::any::type_name::<T>() };
        match self.found.get(&ident) {
            // (one generic type used with two arguments: the same declaration)
            Some(had) if had.decl == file.decl => {}
            Some(had) => {
                self.clashes.push(format!("two types named {ident} for the page: {} and {}", had.rust, file.rust))
            }
            None => {
                self.found.insert(ident, file);
            }
        }
        T::visit_dependencies(self);
    }
}

fn collect<T: TS + 'static + ?Sized>(types: &mut Types) {
    types.visit::<T>();
    T::visit_generics(types);
}

/// The types a name mentions itself (`Foo<Bar> | null`: Foo and Bar): what a part's file imports for it.
pub struct Named {
    cfg: Config,
    names: BTreeSet<String>,
}

impl TypeVisitor for Named {
    fn visit<T: TS + 'static + ?Sized>(&mut self) {
        if T::output_path().is_some() {
            self.names.insert(T::ident(&self.cfg));
        }
    }
}

fn named<T: TS + 'static + ?Sized>(n: &mut Named) {
    n.visit::<T>();
    T::visit_generics(n);
}

/// What the tables write, and anything wrong with them.
pub struct Written {
    /// Each file by its path from web\src\lib\api, with "/" ("types/CmdError.gen.ts", "eq.gen.ts").
    pub files: BTreeMap<String, String>,
    pub problems: Vec<String>,
}

/// The folder of the type files, from web\src\lib\api.
pub const TYPES_FOLDER: &str = "types";

/// The parts that have a file for the page (any command or event).
pub fn parts_with_files() -> impl Iterator<Item = &'static Part> {
    PARTS.iter().filter(|p| !p.commands.is_empty() || !p.events.is_empty())
}

/// The page's file of a part: "<part>.gen.ts".
pub fn part_file(part: &str) -> String {
    format!("{part}.gen.ts")
}

/// Everything the tables write for the page (`write_types` writes it; tests\contract.rs compares it).
pub fn written() -> Written {
    let cfg = config();
    let mut types = Types { cfg: config(), seen: HashSet::new(), found: BTreeMap::new(), clashes: Vec::new() };
    // (the error every command can answer with, though no table names it)
    collect::<CmdError>(&mut types);
    let mut files = BTreeMap::new();
    for part in parts_with_files() {
        let mut named = Named { cfg: config(), names: BTreeSet::new() };
        let mut out = String::new();
        let mut body = String::from("declare module \"./maps\" {\n");
        if !part.commands.is_empty() {
            body.push_str("  interface Commands {\n");
            for c in part.commands {
                (c.args.collect)(&mut types);
                (c.answer.collect)(&mut types);
                (c.args.named)(&mut named);
                (c.answer.named)(&mut named);
                body.push_str(&format!(
                    "    {}: {{ args: {}; answer: {} }};\n",
                    c.name,
                    (c.args.name)(&cfg),
                    (c.answer.name)(&cfg)
                ));
            }
            body.push_str("  }\n");
        }
        if !part.events.is_empty() {
            body.push_str("  interface Events {\n");
            for e in part.events {
                (e.payload.collect)(&mut types);
                (e.payload.named)(&mut named);
                body.push_str(&format!("    \"{}\": {};\n", e.name, (e.payload.name)(&cfg)));
            }
            body.push_str("  }\n");
        }
        body.push_str("}\n\nexport {};\n");
        out.push_str(HEADER);
        for name in &named.names {
            out.push_str(&format!("import type {{ {name} }} from \"./{TYPES_FOLDER}/{name}.gen\";\n"));
        }
        out.push('\n');
        out.push_str(&body);
        files.insert(part_file(part.name), out);
    }
    for (ident, t) in &types.found {
        let mut out = String::from(HEADER);
        for import in &t.imports {
            out.push_str(&format!("import type {{ {import} }} from \"./{import}.gen\";\n"));
        }
        out.push('\n');
        if let Some(docs) = &t.docs {
            out.push_str(docs);
        }
        out.push_str(&format!("export {}\n", t.decl));
        files.insert(format!("{TYPES_FOLDER}/{ident}.gen.ts"), out);
    }
    let mut problems = types.clashes;
    problems.extend(table_problems());
    Written { files, problems }
}

/// What's wrong with the tables' names: a command named twice, or not in snake_case; an event named twice, or not in
/// kebab-case (plan: "commands are Tauri commands in snake_case; events are kebab-case").
pub fn table_problems() -> Vec<String> {
    let mut problems = Vec::new();
    let mut seen = BTreeMap::new();
    for (part, c) in commands() {
        if let Some(other) = seen.insert(c.name, part.name) {
            problems.push(format!("the command {} is in two parts: {other} and {}", c.name, part.name));
        }
        if !word_chain(c.name, '_') {
            problems.push(format!("the command {} isn't in snake_case", c.name));
        }
    }
    let mut seen = BTreeMap::new();
    for (part, e) in events() {
        if let Some(other) = seen.insert(e.name, part.name) {
            problems.push(format!("the event {} is in two parts: {other} and {}", e.name, part.name));
        }
        if !word_chain(e.name, '-') {
            problems.push(format!("the event {} isn't in kebab-case", e.name));
        }
    }
    problems
}

/// Lower-case words of letters and digits joined by `joint`, starting with a letter.
fn word_chain(name: &str, joint: char) -> bool {
    name.starts_with(|c: char| c.is_ascii_lowercase())
        && name.split(joint).all(|w| !w.is_empty() && w.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_checked() {
        assert!(word_chain("eq_open", '_') && word_chain("run-progress", '-') && word_chain("trace_auto_read", '_'));
        for bad in ["EqOpen", "eq-open", "_eq", "eq__open", "eq_", "1eq", ""] {
            assert!(!word_chain(bad, '_'), "{bad}");
        }
        assert!(!word_chain("run_progress", '-') && !word_chain("Run-progress", '-'));
    }
}
