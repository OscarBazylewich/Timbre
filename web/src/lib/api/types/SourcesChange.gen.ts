// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * A change in Sources, made to the settings sent (the page keeps and saves the answer's settings).
 */
export type SourcesChange = { "do": "turn", urls: Array<string>, on: boolean, } | { "do": "add", url: string, } | { "do": "remove", url: string, } | { "do": "put_back", url: string, at: number, off: boolean, } | { "do": "add_folder", folder: string, } | { "do": "remove_folder", folder: string, } | { "do": "put_back_folder", folder: string, at: number, copies: number, };
