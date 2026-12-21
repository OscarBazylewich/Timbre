// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * A profile on the chosen device's card.
 */
export type CardProfile = { id: string, name: string, 
/**
 * "<n> filter(s), pre-amp <dB> dB" or "GraphicEQ, pre-amp <dB> dB", + "  (missing from APO folder)".
 */
line: string, on: boolean, };
