// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Features } from "./Features.gen";

/**
 * What a selection changed: the selection in use, and Make an EQ's settings with the values put aside or given back
 * (none when Make an EQ has never opened).
 */
export type FeaturesSet = { features: Features, settings: Record<string, unknown> | null, 
/**
 * The kept values that were put aside or given back ("eq adjust", "eq settings", "eq graph").
 */
changed: Array<string>, };
