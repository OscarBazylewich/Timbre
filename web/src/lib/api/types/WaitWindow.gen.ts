// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { WaitEntry } from "./WaitEntry.gen";

/**
 * The wait window's words (picture_wait.PictureWait.__init__): its title, the heading with the entry's name, where
 * the entry opened, the two steps, the target's note, where it watches, the folder, and all of them for a screen
 * reader. A name or site longer than NAME_MAX is cut with "…" (whole in its tooltip); the page cuts a word wider
 * than the line too.
 */
export type WaitWindow = { entry: WaitEntry, title: string, heading: string, name_tip: string | null, intro: string, site_tip: string | null, steps: Array<string>, target_note: string | null, watches: string, 
/**
 * The Downloads folder it looks at (none: the clipboard only).
 */
folder: string | null, description: string, };
