//! The commands the page calls (plan section 2), one file per part, each a thin wrapper over studio's function of
//! the same name: every command of the contract is in the one list of `handler`, which rust\studio's tests hold to
//! studio's tables and to the plan's names (a new command needs all three). Each runs off the window's thread
//! (async) and inside `guarded`: a panic becomes an internal error, never a promise that never ends (plan 2.1).
//! A command of the Studio's is one line in its part's file, whatever its arguments and answer (studio's tables give
//! the page their types):
//!
//! ```ignore
//! #[tauri::command]
//! pub async fn sw_devices(app: AppHandle, args: Stub) -> Result<Stub, CmdError> {
//!     studio(&app, "sw_devices", args).await
//! }
//! ```
//!
//! The test build's own commands (test.rs) come last in the list, in a debug build only: a release exe doesn't hold
//! them (rust\check reads the built file before it makes an installer). Each refuses unless the program is the test
//! build on a desktop of its own.

use std::panic::{AssertUnwindSafe, catch_unwind};

use studio::contract::{CmdError, Stub};
use tauri::AppHandle;

use crate::running;

mod apo;
mod backup;
mod compare;
mod devices;
mod eq;
mod files;
mod find;
mod help;
mod history;
mod listen;
mod profiles;
mod result;
mod run;
mod settings;
#[cfg(debug_assertions)]
mod test;
mod tracer;
mod wait;
mod windows;

/// A command's body run so that a panic in it becomes an internal error (its words, the details in the log: the panic
/// hook writes them) rather than a call that never answers.
pub fn guarded<T>(name: &str, body: impl FnOnce() -> Result<T, CmdError>) -> Result<T, CmdError> {
    match catch_unwind(AssertUnwindSafe(body)) {
        Ok(answer) => answer,
        Err(panic) => {
            let why = panic
                .downcast_ref::<&str>()
                .map(|s| (*s).to_owned())
                .or_else(|| panic.downcast_ref::<String>().cloned())
                .unwrap_or_else(|| "a fault of the code".to_owned());
            Err(CmdError::Internal { words: format!("{name}: {why}") })
        }
    }
}

/// A fault's words as an internal error.
pub fn internal(words: impl Into<String>) -> CmdError {
    CmdError::Internal { words: words.into() }
}

/// A command of the Studio's, from the page's JSON to its answer's, on a thread that may wait (Tauri's pool for work
/// that blocks, 512 threads at most): the short ones, the slow ones and those that write files alike, so none ever
/// holds the thread of the windows or keeps another command waiting for a free thread. Commands asked at once may end
/// in another order: a page that needs an order waits for each answer, or numbers its requests.
pub async fn studio(app: &AppHandle, name: &'static str, args: Stub) -> Result<Stub, CmdError> {
    let app = app.clone();
    apart(name, move || {
        let studio = &running::running(&app).studio;
        if studio::shell::CALLED.contains(&name) {
            studio::shell::call(studio, name, args)
        } else {
            studio::eq_windows::call(studio, name, args)
        }
    })
    .await
}

/// Any command's body on such a thread, inside `guarded`.
pub async fn apart<T: Send + 'static>(
    name: &'static str,
    body: impl FnOnce() -> Result<T, CmdError> + Send + 'static,
) -> Result<T, CmdError> {
    tauri::async_runtime::spawn_blocking(move || guarded(name, body))
        .await
        .unwrap_or_else(|e| Err(internal(format!("{name}: {e}"))))
}

/// Every command, for Tauri's invoke handler.
pub fn handler() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        eq::eq_open,
        eq::eq_state,
        eq::eq_save_settings,
        eq::eq_curves,
        eq::eq_preview,
        eq::eq_numbers,
        eq::eq_edit,
        eq::eq_example_filters,
        files::files_add,
        files::files_remove,
        files::files_move,
        files::files_use,
        files::target_save,
        files::files_old_places,
        files::files_move_old,
        run::eq_analysis,
        run::eq_auto,
        run::run_start,
        run::run_state,
        run::run_cancel,
        run::eq_read_filters,
        run::eq_read_profile,
        run::form_typed,
        run::form_left,
        run::form_step,
        result::eq_copy,
        result::eq_export,
        result::eq_open_folder,
        result::eq_use_menu,
        result::eq_use_on_device,
        result::eq_update_profile,
        result::eq_restore_profile,
        result::eq_live_undo,
        history::hist_list,
        history::hist_add,
        history::hist_remove,
        history::hist_restore,
        find::find_rows,
        find::lib_scan,
        find::lib_status,
        find::db_refresh,
        find::db_status,
        find::db_directory,
        find::db_added,
        find::db_entry,
        find::sources_view,
        compare::cmp_query,
        compare::cmp_search,
        compare::cmp_average,
        listen::listen_list,
        listen::listen_save,
        listen::audio_play,
        listen::audio_set,
        listen::audio_stop,
        listen::audio_open_file,
        listen::audio_device_eq,
        devices::sw_devices,
        devices::sw_set_active,
        devices::sw_rename_device,
        devices::sw_remove_device,
        devices::sw_restore_device,
        devices::sw_add_to_device,
        devices::sw_remove_from_device,
        devices::sw_check,
        devices::sw_compare_off,
        profiles::sw_profiles,
        profiles::sw_import_profiles,
        profiles::sw_rename_profile,
        profiles::sw_delete_profile,
        settings::app_set_notify,
        settings::app_set_autostart,
        settings::app_set_hotkey,
        settings::sw_set_matched,
        settings::files_folder_check,
        settings::files_folder_count,
        settings::files_folder_change,
        settings::files_open_folder,
        settings::features_set,
        settings::app_restart,
        apo::apo_setup_info,
        apo::apo_add,
        apo::apo_remove,
        apo::apo_open,
        backup::backup_save,
        backup::backup_read,
        backup::backup_restore,
        windows::app_state,
        windows::app_set_ui,
        windows::app_set_offline,
        windows::app_idle_ms,
        windows::open_url,
        windows::notices_take,
        windows::session_save,
        windows::session_load,
        windows::sw_compare_toggle,
        windows::win_open,
        windows::win_ready,
        windows::win_args,
        windows::win_close,
        windows::win_caption,
        windows::win_max_rect,
        windows::win_bars,
        windows::win_tell,
        help::help_open,
        help::help_hover,
        tracer::trace_load,
        tracer::trace_picture,
        tracer::trace_state,
        tracer::trace_set,
        tracer::trace_line,
        tracer::trace_tool,
        tracer::trace_auto,
        tracer::trace_curve,
        tracer::trace_edit,
        tracer::trace_detect,
        tracer::trace_read_labels,
        tracer::trace_auto_read,
        tracer::trace_add,
        tracer::trace_save_txt,
        tracer::trace_remove_image,
        tracer::trace_sample,
        tracer::trace_keep,
        tracer::trace_put_back,
        wait::wait_start,
        wait::wait_paste,
        wait::wait_cancel,
        #[cfg(debug_assertions)]
        test::wins,
        #[cfg(debug_assertions)]
        test::log,
        #[cfg(debug_assertions)]
        test::places,
        #[cfg(debug_assertions)]
        test::post_key,
        #[cfg(debug_assertions)]
        test::post_text,
        #[cfg(debug_assertions)]
        test::post_close,
        #[cfg(debug_assertions)]
        test::post_message,
        #[cfg(debug_assertions)]
        test::menus,
        #[cfg(debug_assertions)]
        test::post_key_to_menu,
        #[cfg(debug_assertions)]
        test::set_state,
        #[cfg(debug_assertions)]
        test::activate,
        #[cfg(debug_assertions)]
        test::win_resize,
        #[cfg(debug_assertions)]
        test::place,
        #[cfg(debug_assertions)]
        test::stand_in,
        #[cfg(debug_assertions)]
        test::stand_in_pointer,
        #[cfg(debug_assertions)]
        test::hit_test,
        #[cfg(debug_assertions)]
        test::show_main,
        #[cfg(debug_assertions)]
        test::quit,
        #[cfg(debug_assertions)]
        test::restart,
        #[cfg(debug_assertions)]
        test::play,
        #[cfg(debug_assertions)]
        test::stand_ins,
        #[cfg(debug_assertions)]
        test::stand_in_devices,
        #[cfg(debug_assertions)]
        test::stand_in_idle,
        #[cfg(debug_assertions)]
        test::poll_now,
        #[cfg(debug_assertions)]
        test::tray,
        #[cfg(debug_assertions)]
        test::hotkey,
        #[cfg(debug_assertions)]
        test::lists_kept,
        #[cfg(debug_assertions)]
        test::run_value,
        #[cfg(debug_assertions)]
        test::copy,
        #[cfg(debug_assertions)]
        test::wait_now,
        #[cfg(debug_assertions)]
        test::hold,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_of_the_contract_reaches_the_studio_or_the_app() {
        let mut c = testkit::checks();
        // (the commands about the windows and the person's input: rust\app's own)
        let here = ["app_idle_ms", "help_open", "help_hover"];
        let lost: Vec<&str> = studio::contract::commands()
            .map(|(_, command)| command.name)
            .filter(|n| !n.starts_with("win_") && !n.starts_with("trace_") && !here.contains(n))
            .filter(|n| {
                ![studio::shell::CALLED, studio::eq_windows::CALLED, studio::eq::CALLED].iter().any(|l| l.contains(n))
            })
            .collect();
        c.check(
            "commands: the one way to the Studio (commands::studio) knows every command of the contract but the \
             windows' own and the tracer's",
            lost.is_empty(),
            &lost,
        );
    }

    #[test]
    fn a_command_s_work_runs_on_a_thread_of_its_own() {
        let mut c = testkit::checks();
        // (block_on asks on this test's thread, as the windows' thread would hold a command that isn't apart)
        let here = std::thread::current().id();
        let there = tauri::async_runtime::block_on(async {
            let before = std::thread::current().id();
            let there = apart("eq_state", || Ok(std::thread::current().id())).await;
            (before, there)
        });
        c.check(
            "commands: the work of a command runs on another thread than the one that asks",
            there.0 == here && there.1.as_ref().is_ok_and(|t| *t != here),
            &(here, &there),
        );
    }

    #[test]
    fn a_panic_in_a_command_becomes_an_internal_error() {
        let mut c = testkit::checks();
        let answer: Result<(), CmdError> = guarded("eq_open", || panic!("the curves went missing"));
        c.check(
            "commands: a panic in a command answers an internal error with its words, not a promise that never ends",
            answer == Err(CmdError::Internal { words: "eq_open: the curves went missing".into() }),
            &answer,
        );
    }
}
