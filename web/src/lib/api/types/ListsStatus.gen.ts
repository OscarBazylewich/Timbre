// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { SiteStatus } from "./SiteStatus.gen";

/**
 * The lists' state (Sources, Find…, Other measurements): loading or not, each database's line, the count of
 * entries, when the last refresh ended, and a number that goes up each time the entries change (Find… asks for its
 * rows again only then).
 */
export type ListsStatus = { loading: boolean, sites: Array<SiteStatus>, count: number, updated: number | null, changes: number, };
