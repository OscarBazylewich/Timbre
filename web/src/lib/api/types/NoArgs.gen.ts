// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * The argument of a command that takes nothing: the page sends `{}` (lib\api\call.ts). Its type is the page kit's
 * own for "no input" (maps.ts), so call("name") needs no second argument.
 */
export type NoArgs = Record<string, never>;
