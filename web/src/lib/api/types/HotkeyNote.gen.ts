// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Hotkey } from "./Hotkey.gen";

/**
 * The `hotkey-note` event: a hotkey's note in Settings changed (a refused key, or one freed at a poll).
 */
export type HotkeyNote = { which: Hotkey, note: string, };
