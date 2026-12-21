// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { JsonValue } from "./types/JsonValue.gen";

declare module "./maps" {
  interface Commands {
    find_rows: { args: JsonValue; answer: JsonValue };
    lib_scan: { args: JsonValue; answer: JsonValue };
    lib_status: { args: JsonValue; answer: JsonValue };
    db_refresh: { args: JsonValue; answer: JsonValue };
    db_status: { args: JsonValue; answer: JsonValue };
    db_directory: { args: JsonValue; answer: JsonValue };
    db_added: { args: JsonValue; answer: JsonValue };
    db_entry: { args: JsonValue; answer: JsonValue };
    sources_view: { args: JsonValue; answer: JsonValue };
  }
  interface Events {
    "lists": JsonValue;
    "library": JsonValue;
  }
}

export {};
