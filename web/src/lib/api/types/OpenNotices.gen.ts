// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * What opening Make an EQ says once (EQ-OPEN-04, 09).
 */
export type OpenNotices = { 
/**
 * "Imported N files from AutoEQ Local. …" (the status line, 12 s).
 */
imported: string | null, 
/**
 * Files of yours set aside ("Couldn't read history.json. Backed up as …"): one box titled "AutoEQ Studio".
 */
set_aside: Array<string>, };
