// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { WaitWindow } from "./WaitWindow.gen";

/**
 * wait_start's answer: the wait window to open, or the open one to bring to the front, or why none starts: words for
 * the asking window's line, or for a bubble near it ("do this first").
 */
export type WaitStart = { "then": "started", window: WaitWindow, } | { "then": "already" } | { "then": "line", words: string, } | { "then": "bubble", words: string, };
