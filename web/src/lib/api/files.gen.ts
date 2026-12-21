// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { JsonValue } from "./types/JsonValue.gen";

declare module "./maps" {
  interface Commands {
    files_add: { args: JsonValue; answer: JsonValue };
    files_remove: { args: JsonValue; answer: JsonValue };
    files_move: { args: JsonValue; answer: JsonValue };
    files_use: { args: JsonValue; answer: JsonValue };
    target_save: { args: JsonValue; answer: JsonValue };
    files_old_places: { args: JsonValue; answer: JsonValue };
    files_move_old: { args: JsonValue; answer: JsonValue };
  }
}

export {};
