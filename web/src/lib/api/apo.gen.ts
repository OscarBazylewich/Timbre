// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { JsonValue } from "./types/JsonValue.gen";

declare module "./maps" {
  interface Commands {
    apo_setup_info: { args: JsonValue; answer: JsonValue };
    apo_add: { args: JsonValue; answer: JsonValue };
    apo_remove: { args: JsonValue; answer: JsonValue };
    apo_open: { args: JsonValue; answer: JsonValue };
  }
}

export {};
