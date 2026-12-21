// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { JsonValue } from "./types/JsonValue.gen";

declare module "./maps" {
  interface Commands {
    hist_list: { args: JsonValue; answer: JsonValue };
    hist_add: { args: JsonValue; answer: JsonValue };
    hist_remove: { args: JsonValue; answer: JsonValue };
    hist_restore: { args: JsonValue; answer: JsonValue };
  }
}

export {};
