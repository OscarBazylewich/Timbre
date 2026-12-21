// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * What a command answers when it fails (plan 2.3). The page throws it as a StudioError (lib\api\errors.ts) and shows
 * `words` where 1.7.17 shows them.
 */
export type CmdError = { "kind": "words", words: string, } | { "kind": "offline", words: string, } | { "kind": "busy", words: string, } | { "kind": "missing", field: string, } | { "kind": "internal", words: string, };
