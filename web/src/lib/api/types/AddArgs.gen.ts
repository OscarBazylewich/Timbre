// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { NamedText } from "./NamedText.gen";

/**
 * files_add's request: one file (name and content), several as one set ("files": a traced device's channels), or
 * files of this PC by path ("paths": Add…'s From this PC…, each read within 20 MB); into "target", "measurement", or
 * by its name ("auto" or none); "source": the database entry a trace came from.
 */
export type AddArgs = { settings?: Record<string, unknown>, name?: string, content?: string, files?: Array<NamedText>, paths?: string[], kind?: "target" | "measurement" | "auto", source?: Record<string, string>, };
