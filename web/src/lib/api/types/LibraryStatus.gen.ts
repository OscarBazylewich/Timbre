// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * The search's state (Sources' counts, Find…'s "…" after This PC's count): searching or not, the files seen, the
 * curves found, the online-only files, the folders searched, when the last search ended (seconds since 1970), its
 * error, and the rows in the list. `app_changes` goes up when the app's folders were searched again; `changes` each
 * time the list changes (Find… asks for its rows again only then).
 */
export type LibraryStatus = { scanning: boolean, seen: number, found: number, cloud: number, folders: Array<string>, finished: number | null, error: string, count: number, app_changes: number, changes: number, };
