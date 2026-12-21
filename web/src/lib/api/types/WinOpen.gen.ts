// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { JsonValue } from "./JsonValue.gen";
import type { WindowLabel } from "./WindowLabel.gen";

/**
 * win_open's argument: the window, and what it starts with (Find: the kind, the previews shown, each measurement's
 * files and ticks; All results: the shown run's rows…: plan 2.10). It opens over the window that asks.
 */
export type WinOpen = { label: WindowLabel, args?: JsonValue, };
