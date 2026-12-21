// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Kind } from "./Kind.gen";

/**
 * A row of Your EQ app's list, for the page (eq_apps.listing): a generic entry has "spec" and no platforms.
 */
export type AppRow = { key: string, name: string, spec?: string, platforms: Array<string>, kind: Kind, layout: string, file: string | null, summary: string, note: string, source: string, approx: boolean, 
/**
 * A graphic app's sliders' range.
 */
bands_gain: [number, number] | null, bands_step: number | null, generic: boolean, };
