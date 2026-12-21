// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * The filters of the EQ shown, for its numbers (eq_numbers) or after an edit (eq_edit).
 */
export type NumbersArgs = { filters?: Array<{ type: string; freq: number; gain: number; q: number; enabled?: boolean }>, preamp?: number, 
/**
 * The settings now (the fit range, the sample rate); none: those of the curves shown.
 */
settings?: Record<string, unknown>, 
/**
 * eq_edit: the page's name for the EQ shown.
 */
id?: string, };
