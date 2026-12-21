// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * The `pointer-pressed` event: a mouse press in a window of the app (its page tells the others, `from` naming the
 * page), or on a title bar (Rust tells every page, with nothing): every page forgets that the keys were in use
 * (spikes\S2-webview2\DECISION.md, the focus ring).
 */
export type PointerPressed = { from: string, };
