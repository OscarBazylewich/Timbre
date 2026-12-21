// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Hotkey } from "./Hotkey.gen";

export type SetHotkey = { which: Hotkey, 
/**
 * Qt's key text ("Ctrl+Alt+E"; "" for none).
 */
text: string, };
