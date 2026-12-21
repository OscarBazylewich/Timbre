// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Message } from "./Message.gen";
import type { WindowLabel } from "./WindowLabel.gen";

/**
 * win_tell's argument: a message for another window (plan 2.10); dropped when that window isn't open.
 */
export type WinTell = { to: WindowLabel, message: Message, };
