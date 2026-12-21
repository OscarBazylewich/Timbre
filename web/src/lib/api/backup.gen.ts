// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { JsonValue } from "./types/JsonValue.gen";

declare module "./maps" {
  interface Commands {
    backup_save: { args: JsonValue; answer: JsonValue };
    backup_read: { args: JsonValue; answer: JsonValue };
    backup_restore: { args: JsonValue; answer: JsonValue };
  }
}

export {};
