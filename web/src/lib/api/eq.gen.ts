// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { JsonValue } from "./types/JsonValue.gen";

declare module "./maps" {
  interface Commands {
    eq_open: { args: JsonValue; answer: JsonValue };
    eq_state: { args: JsonValue; answer: JsonValue };
    eq_save_settings: { args: JsonValue; answer: JsonValue };
    eq_curves: { args: JsonValue; answer: JsonValue };
    eq_preview: { args: JsonValue; answer: JsonValue };
    eq_numbers: { args: JsonValue; answer: JsonValue };
    eq_edit: { args: JsonValue; answer: JsonValue };
    eq_example_filters: { args: JsonValue; answer: JsonValue };
  }
}

export {};
