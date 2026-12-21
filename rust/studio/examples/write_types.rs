//! Writes the page's types from the contract's tables (studio::contract): web\src\lib\api\types\*.gen.ts and one
//! <part>.gen.ts per part, and takes away the .gen.ts files the tables no longer make. Run after a change to a table
//! or to a type the page sees (tests\contract.rs says when):
//!
//!     cargo run -p studio --example write_types
//!
//! Only files whose text changed are written (Vite reloads the page for each file written).

use std::path::{Path, PathBuf};

use base::files;
use studio::contract::{self, TYPES_FOLDER};

fn api_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..").join("web").join("src").join("lib").join("api")
}

/// The .gen.ts files in a folder.
fn gen_files(folder: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.to_string_lossy().ends_with(".gen.ts"))
        .collect()
}

fn main() {
    base::guard::start();
    let written = contract::written();
    if !written.problems.is_empty() {
        eprintln!("Nothing written: the tables have problems:");
        for p in &written.problems {
            eprintln!("  {p}");
        }
        std::process::exit(1);
    }
    let api = api_folder();
    let mut changed = 0;
    for (rel, text) in &written.files {
        let path = api.join(rel);
        if files::read(&path).ok().as_deref() == Some(text.as_str()) {
            continue;
        }
        if let Some(folder) = path.parent()
            && let Err(e) = files::make_folder(folder)
        {
            eprintln!("Couldn't make {}: {e}", folder.display());
            std::process::exit(1);
        }
        if let Err(e) = files::write_atomic(&path, text.as_bytes()) {
            eprintln!("Couldn't write {}: {e}", path.display());
            std::process::exit(1);
        }
        println!("written: {rel}");
        changed += 1;
    }
    for folder in [api.clone(), api.join(TYPES_FOLDER)] {
        for stale in gen_files(&folder) {
            let rel = stale.strip_prefix(&api).map(|r| r.to_string_lossy().replace('\\', "/")).unwrap_or_default();
            if written.files.contains_key(&rel) {
                continue;
            }
            match files::remove_file(&stale) {
                Ok(()) => {
                    println!("taken away (no table makes it now): {rel}");
                    changed += 1;
                }
                Err(e) => {
                    eprintln!("Couldn't take away {}: {e}", stale.display());
                    std::process::exit(1);
                }
            }
        }
    }
    println!("{changed} file(s) changed of {} made from the tables.", written.files.len());
}
