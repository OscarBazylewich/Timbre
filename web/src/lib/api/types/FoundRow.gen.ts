// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Button } from "./Button.gen";
import type { Mark } from "./Mark.gen";
import type { Src } from "./Src.gen";
import type { Tag } from "./Tag.gen";

/**
 * A row as Find… draws it.
 */
export type FoundRow = { key: string, src: Src, 
/**
 * This PC's group or the online entry (Use and Preview send it).
 */
id: string | null, 
/**
 * A row in the app: its files (a target's one, every file of a measurement).
 */
names: Array<string>, 
/**
 * The name: the row's tooltip, as plain characters.
 */
name: string, 
/**
 * The name as it shows: "✓ " before it when in use.
 */
title: string, 
/**
 * The sub-line as it shows ("Downloading…" while its Use downloads); its tooltip is `sub_tip`.
 */
sub: string, sub_tip: string, 
/**
 * The rig tag.
 */
tag: Tag, 
/**
 * "measurement?" or "target?" on a row of the other kind (Targets and measurements); Use adds it as this
 * window's kind.
 */
other: Tag | null, mark: Mark | null, 
/**
 * Preview or Hide; none on an entry the app can't download (its room kept).
 */
preview: Button | null, 
/**
 * Every Use is off while one downloads.
 */
use_on: boolean, 
/**
 * A row in the app: its ⋯'s screen-reader name ("More actions for <name>").
 */
more: string | null, 
/**
 * A measurement in the app: whether its files are shown under it (its ⋯ says Hide files, else Show files).
 */
files_shown: boolean | null, };
