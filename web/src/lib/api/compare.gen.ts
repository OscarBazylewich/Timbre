// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { JsonValue } from "./types/JsonValue.gen";

declare module "./maps" {
  interface Commands {
    cmp_query: { args: JsonValue; answer: JsonValue };
    cmp_search: { args: JsonValue; answer: JsonValue };
    cmp_average: { args: JsonValue; answer: JsonValue };
  }
}

export {};
