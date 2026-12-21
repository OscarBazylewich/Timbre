// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { InputsRigs } from "./InputsRigs.gen";

/**
 * What an add, a Use or an average answers: where the files went, their names as stored, and the settings and lists
 * with them in use.
 */
export type FilesAdded = { kind: "target" | "measurement", name: string, names: Array<string>, settings: Record<string, unknown>, inputs: InputsRigs, };
