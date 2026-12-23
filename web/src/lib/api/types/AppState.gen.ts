// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { ApoState } from "./ApoState.gen";
import type { Banner } from "./Banner.gen";
import type { CompareBar } from "./CompareBar.gen";
import type { Features } from "./Features.gen";
import type { UiSettings } from "./UiSettings.gen";

/**
 * Everything the shell's windows show of the app (SH-WN-02, SH-BN, SH-SE, SW-003 to 009).
 */
export type AppState = { 
/**
 * The screen shown last ("eq", "devices", "profiles", "settings").
 */
page: string, 
/**
 * "Version <v> · installed" or "· portable (<folder>)".
 */
version: string, offline: boolean, notify: boolean, hotkey: string, hotkey_note: string, onoff_hotkey: string, onoff_note: string, onoff_matched: boolean, profiles_matched: boolean, 
/**
 * Start with Windows: this copy's Run value is there (the registry is the truth).
 */
autostart: boolean, 
/**
 * Your files' folder, and whether it is the default (Documents\AutoEQ Studio) or one you chose.
 */
files_folder: string, files_custom: boolean, features: Features, apo: ApoState, 
/**
 * Devices', Profiles' and Settings' banner.
 */
banner: Banner | null, 
/**
 * Make an EQ's: only while the device that plays has an EQ on that can't play, so that who only makes files never
 * sees it.
 */
eq_banner: Banner | null, compare: CompareBar | null, ui: UiSettings, 
/**
 * The file pickers' start folders and names: Documents (backups), Save a backup's name, Import EQ files' folder.
 */
documents: string, backup_name: string, import_folder: string, };
