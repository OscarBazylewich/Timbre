// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { InputsRigs } from "./InputsRigs.gen";

/**
 * A Use: the files it put in use, those it made (Undo removes only these) and the file choice before it.
 */
export type FilesUsed = { kind: "target" | "measurement", name: string, names: Array<string>, created: Array<string>, 
/**
 * The settings' "files" part before the Use.
 */
before: Record<string, unknown>, settings: Record<string, unknown>, inputs: InputsRigs, };
