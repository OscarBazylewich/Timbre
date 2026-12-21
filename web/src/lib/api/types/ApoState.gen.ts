// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * Equalizer APO as the screens show it.
 */
export type ApoState = { found: boolean, writable: boolean, 
/**
 * config.txt includes AutoEQ Studio.
 */
linked: boolean, config: string | null, profiles: string | null, configurator: boolean, 
/**
 * Settings' card: its state line, green when linked (else with the warning symbol), and "Config folder: …".
 */
state: string, folder_line: string | null, };
