// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * win_bars' argument: how high the bars over the main window's screens (the banner, the compare bar) are at the
 * window's smallest width, in the page's CSS pixels (0: none). The window's smallest height grows by it (SH-WN-01).
 */
export type WinBars = { h: number, };
