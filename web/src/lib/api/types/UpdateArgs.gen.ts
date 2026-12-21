// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.

/**
 * The EQ shown as the page sends it for Update a profile: the profile, the EQ's filters and pre-amp, the File name
 * (the profile's new From), Make an EQ's settings and the page's name for the EQ.
 */
export type UpdateArgs = { 
/**
 * The profile's id.
 */
id: string, filters: Array<{ type: string; freq: number; gain: number; q: number; enabled?: boolean }>, preamp?: number, name: string, settings?: Record<string, unknown>, shown?: string, 
/**
 * The EQ by hand began from this profile (its From stays; none: its name says it).
 */
own?: boolean, };
