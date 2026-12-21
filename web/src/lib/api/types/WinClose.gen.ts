// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { WindowLabel } from "./WindowLabel.gen";

/**
 * win_close's argument: the window to close (none: the window that asks), as its Esc, Cancel or title bar's ✕ do.
 */
export type WinClose = { label?: WindowLabel, };
