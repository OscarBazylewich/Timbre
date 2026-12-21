// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * One database of squig.link's list, as Sources' "Add a database" lists it.
 */
export type DirectoryItem = { name: string, 
/**
 * squig.link's word for what it measures: "IEMs", "5128", "Headphones", "Earbuds" (or another).
 */
type: string, 
/**
 * Its group in Sources: "iem", "5128", "hp", "earbuds", else "added".
 */
group: string, url: string, };
