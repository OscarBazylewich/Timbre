// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { InputsRigs } from "./InputsRigs.gen";

/**
 * What an add or an average answers: where the files went, their names as stored (`name`: the first; with targets
 * added by path, the last, the one in use), and the settings and lists with them in use.
 */
export type FilesAdded = { kind: "target" | "measurement", name: string, names: Array<string>, settings: Record<string, unknown>, inputs: InputsRigs, 
/**
 * An add by paths: each file that couldn't be read or added, as the box titled "Add" says it (EQ-FILES-09), while
 * the others are added. The other adds answer an error instead.
 */
said: Array<string>, };
