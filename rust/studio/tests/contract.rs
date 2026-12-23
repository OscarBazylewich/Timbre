//! The contract between the page and Rust (plan section 2), checked: the page's generated types are what the tables
//! write, the app's handler list, the tables and the plan's command names are one set, every part's file is imported
//! by lib\api\index.ts, and a command's error looks to the page as lib\api\errors.ts reads it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use studio::contract::{self, CmdError, NoArgs, TYPES_FOLDER};
use testkit::checks;

/// The command names of plan sections 2.5 to 2.8 and 2.10, as the plan has them (app_motion left out: S2 decided it
/// isn't built unless the owner's check of Windows' Animation effects fails), and the commands the merged units'
/// notes added to section 2: help_hover (S6), form_typed, form_left and form_step (G4b's notes for R25 and W6),
/// win_args (G5: what a window was opened with, plan 2.10), app_restart (R26b: after Load a backup, or a new folder
/// for your files), and win_bars (W1: the main window's smallest height follows the bars over its screens).
const PLAN: &[&str] = &[
    // 2.5
    "eq_open",
    "eq_state",
    "eq_save_settings",
    "eq_curves",
    "eq_analysis",
    "eq_auto",
    "eq_preview",
    "eq_numbers",
    "eq_edit",
    "eq_live_undo",
    "eq_example_filters",
    "eq_open_folder",
    "files_add",
    "files_remove",
    "files_move",
    "files_use",
    "target_save",
    "files_old_places",
    "files_move_old",
    "run_start",
    "run_state",
    "run_cancel",
    "eq_copy",
    "eq_export",
    "eq_read_filters",
    "eq_read_profile",
    "eq_use_menu",
    "eq_use_on_device",
    "eq_update_profile",
    "eq_restore_profile",
    "hist_list",
    "hist_add",
    "hist_remove",
    "hist_restore",
    "session_save",
    "session_load",
    "notices_take",
    "features_set",
    // 2.6
    "find_rows",
    "lib_scan",
    "lib_status",
    "db_refresh",
    "db_status",
    "db_directory",
    "db_added",
    "db_entry",
    "sources_view",
    "cmp_query",
    "cmp_search",
    "cmp_average",
    "listen_list",
    "listen_save",
    "audio_play",
    "audio_set",
    "audio_stop",
    "audio_open_file",
    "audio_device_eq",
    // 2.7
    "app_state",
    "app_set_ui",
    "app_set_offline",
    "app_set_notify",
    "app_set_autostart",
    "app_set_hotkey",
    "sw_set_matched",
    "sw_devices",
    "sw_set_active",
    "sw_rename_device",
    "sw_remove_device",
    "sw_restore_device",
    "sw_add_to_device",
    "sw_remove_from_device",
    "sw_check",
    "sw_compare_toggle",
    "sw_compare_off",
    "sw_profiles",
    "sw_import_profiles",
    "sw_rename_profile",
    "sw_delete_profile",
    "apo_setup_info",
    "apo_add",
    "apo_remove",
    "apo_open",
    "files_folder_check",
    "files_folder_count",
    "files_folder_change",
    "files_open_folder",
    "backup_save",
    "backup_read",
    "backup_restore",
    "open_url",
    "win_open",
    "win_ready",
    "win_close",
    "win_caption",
    "win_max_rect",
    "help_open",
    "app_idle_ms",
    // 2.8
    "trace_load",
    "trace_picture",
    "trace_state",
    "trace_set",
    "trace_line",
    "trace_tool",
    "trace_auto",
    "trace_curve",
    "trace_edit",
    "trace_detect",
    "trace_read_labels",
    "trace_auto_read",
    "trace_add",
    "trace_save_txt",
    "trace_remove_image",
    "trace_sample",
    "trace_keep",
    "trace_put_back",
    "wait_start",
    "wait_paste",
    "wait_cancel",
    // 2.10
    "win_tell",
    // the notes' additions
    "help_hover",
    "form_typed",
    "form_left",
    "form_step",
    "win_args",
    "app_restart",
    "win_bars",
];

/// The events of plan 2.9, and pointer-pressed (S2), max-button (G5: the window over Maximize tells the page),
/// live-edit (R26b: what a live write that waited for its turn has to say), page-fault (W1: a page's fault, from
/// the page to app.log) and adjust-place (X3: where Adjust the target's window lies over Make an EQ's page).
const PLAN_EVENTS: &[&str] = &[
    "switcher",
    "offline",
    "hotkey-note",
    "run-progress",
    "run-ended",
    "lists",
    "library",
    "set-aside",
    "audio-marker",
    "audio-state",
    "wait",
    "told",
    "nav",
    "window-hiding",
    "quitting",
    "saves-done",
    "help-entry",
    "pointer-pressed",
    "max-button",
    "live-edit",
    "page-fault",
    "adjust-place",
];

fn project() -> PathBuf {
    testkit::project()
}

fn api() -> PathBuf {
    project().join("web").join("src").join("lib").join("api")
}

/// The .gen.ts files of a folder, by their path from lib\api ("/").
fn gen_files_in(folder: &Path, prefix: &str) -> Vec<String> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".gen.ts"))
        .map(|n| format!("{prefix}{n}"))
        .collect()
}

#[test]
fn the_page_s_types_are_what_the_tables_write() {
    let mut c = checks();
    let written = contract::written();
    c.check(
        "contract: the tables name each command and event once, in snake_case and kebab-case",
        written.problems.is_empty(),
        &written.problems,
    );
    let differ: Vec<&String> = written
        .files
        .iter()
        .filter(|(rel, text)| std::fs::read_to_string(api().join(rel)).ok().as_deref() != Some(text.as_str()))
        .map(|(rel, _)| rel)
        .collect();
    let mut on_disk = gen_files_in(&api(), "");
    on_disk.extend(gen_files_in(&api().join(TYPES_FOLDER), &format!("{TYPES_FOLDER}/")));
    let stale: Vec<&String> = on_disk.iter().filter(|f| !written.files.contains_key(*f)).collect();
    c.check(
        "contract: web\\src\\lib\\api's .gen.ts files are what Rust's types and tables write (else run cargo run -p \
         studio --example write_types to write the types again)",
        differ.is_empty() && stale.is_empty() && written.files.len() > 17,
        &(differ, stale),
    );
}

/// The commands in rust\app\src\commands\mod.rs's generate_handler! list: (the contract's, the test build's).
fn handler_list() -> (Vec<String>, Vec<String>) {
    let text = std::fs::read_to_string(project().join("rust").join("app").join("src").join("commands").join("mod.rs"))
        .unwrap_or_default();
    let Some(start) = text.find("generate_handler![") else { return (Vec::new(), Vec::new()) };
    // (the test build's commands are in debug builds only)
    let body = text[start + "generate_handler![".len()..].replace("#[cfg(debug_assertions)]", "");
    let body = &body[..body.find(']').unwrap_or(0)];
    let (mut contract, mut test) = (Vec::new(), Vec::new());
    for item in body.split(',').map(str::trim).filter(|i| !i.is_empty()) {
        match item.split_once("::") {
            Some(("test", name)) => test.push(name.to_owned()),
            Some((_, name)) => contract.push(name.to_owned()),
            None => contract.push(item.to_owned()),
        }
    }
    (contract, test)
}

#[test]
fn the_handler_list_the_tables_and_the_plan_name_the_same_commands() {
    let mut c = checks();
    let (handled, test) = handler_list();
    let handled: BTreeSet<&str> = handled.iter().map(String::as_str).collect();
    let tables: BTreeSet<&str> = contract::commands().map(|(_, c)| c.name).collect();
    let plan: BTreeSet<&str> = PLAN.iter().copied().collect();
    let differences = |a: &BTreeSet<&str>, b: &BTreeSet<&str>| -> (Vec<String>, Vec<String>) {
        (a.difference(b).map(|s| (*s).to_owned()).collect(), b.difference(a).map(|s| (*s).to_owned()).collect())
    };
    c.check(
        "contract: the app's generate_handler! list, studio's tables and the plan's command names are the same set (a \
         new command needs all three)",
        handled == tables && tables == plan && !plan.is_empty(),
        &(differences(&handled, &tables), differences(&tables, &plan)),
    );
    let in_contract: Vec<&String> = test.iter().filter(|t| tables.contains(t.as_str())).collect();
    c.check(
        "contract: the test build's own commands are none of the contract's",
        !test.is_empty() && in_contract.is_empty(),
        &(test.len(), in_contract),
    );
    let events: BTreeSet<&str> = contract::events().map(|(_, e)| e.name).collect();
    let plan_events: BTreeSet<&str> = PLAN_EVENTS.iter().copied().collect();
    c.check("contract: the tables' events are the plan's", events == plan_events, &differences(&events, &plan_events));
}

#[test]
fn index_ts_imports_every_part_s_map() {
    let mut c = checks();
    let text = std::fs::read_to_string(api().join("index.ts")).unwrap_or_default();
    let imported: BTreeSet<String> = text
        .lines()
        .filter_map(|l| l.trim().strip_prefix("import \"./").and_then(|r| r.strip_suffix(".gen\";")))
        .map(str::to_owned)
        .collect();
    let parts: BTreeSet<String> = contract::parts_with_files().map(|p| p.name.to_owned()).collect();
    c.check(
        "contract: lib\\api\\index.ts imports every part's generated map, and no other",
        imported == parts,
        &(imported, parts),
    );
}

#[test]
fn a_command_s_error_is_what_the_page_reads() {
    let mut c = checks();
    let as_json = |e: CmdError| serde_json::to_string(&e).unwrap_or_default();
    let words = as_json(CmdError::Words { words: "Enter a target name".into() });
    let missing = as_json(CmdError::Missing { field: "settings".into() });
    let stub = as_json(CmdError::not_built("eq_open"));
    c.check(
        "contract: a command's error reaches the page as {kind, words}, or {kind: missing, field} (lib\\api\\errors.ts)",
        words == r#"{"kind":"words","words":"Enter a target name"}"#
            && missing == r#"{"kind":"missing","field":"settings"}"#
            && stub == r#"{"kind":"internal","words":"eq_open: not built yet"}"#,
        &(words, missing, stub),
    );
    let none: Result<NoArgs, _> = serde_json::from_str("{}");
    let extra: Result<NoArgs, _> = serde_json::from_str(r#"{"x": 1}"#);
    c.check(
        "contract: a command that takes nothing reads the page's {} (and a part it doesn't know is passed over)",
        none.is_ok() && extra.is_ok(),
        &(none.is_ok(), extra.is_ok()),
    );
}
