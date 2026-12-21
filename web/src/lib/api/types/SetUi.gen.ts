// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * app_set_ui's argument: one of the window's own settings and its new value.
 */
export type SetUi = { 
/**
 * "page", "graph", "make_way", "live_graph", "live_graph_place", "picker", "listen" or "told_tray".
 */
key: string, 
/**
 * graph and listen: their keys that change (the others kept); picker: a window's filters ({"target": {…}}).
 */
value: unknown, };
