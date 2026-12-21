// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { DatabaseGroup } from "./DatabaseGroup.gen";
import type { FolderRow } from "./FolderRow.gen";
import type { SourcesChange } from "./SourcesChange.gen";

/**
 * Sources' table and lines, after the change asked for.
 */
export type SourcesView = { 
/**
 * The settings with the change made (as sent without one).
 */
settings: Record<string, unknown>, 
/**
 * A change refused, in a bubble at its button ("Database already added").
 */
refused: string | null, 
/**
 * The window's line after a change ("Database added. Loading list…", "Removed “<name>”").
 */
said: string | null, 
/**
 * The change that undoes this one (a removal's Undo in the window's line).
 */
undo: SourcesChange | null, folders: Array<FolderRow>, 
/**
 * Where Add a folder…'s dialog starts: the last folder of the list, %VAR% and ~ made whole, else your home.
 */
folder_start: string, 
/**
 * The empty list's words ("No folders added, so Downloads, Documents, Desktop and Music are searched").
 */
folders_empty: string, 
/**
 * The gray line of This PC's search ("Searching… 12 curve files", "212 curve files in Downloads, …").
 */
search_line: string, groups: Array<DatabaseGroup>, 
/**
 * Nothing to show: "No matches. …" or "No databases yet. …".
 */
nothing: string | null, 
/**
 * "In progress…" while the lists load, else "N on · N curves".
 */
db_line: string, };
