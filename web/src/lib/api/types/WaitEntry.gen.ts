// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * The entry the wait is for, its words on one line each, and what the tracer adds it as.
 */
export type WaitEntry = { id: string, kind: string, name: string, sub: string, tag: string, site: string, site_url: string, link: string | null, site_page: boolean, 
/**
 * "target" or "measurement": Find…'s kind, else the entry's own.
 */
as: string, };
