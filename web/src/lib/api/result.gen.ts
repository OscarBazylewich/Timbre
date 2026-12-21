// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { JsonValue } from "./types/JsonValue.gen";

declare module "./maps" {
  interface Commands {
    eq_copy: { args: JsonValue; answer: JsonValue };
    eq_export: { args: JsonValue; answer: JsonValue };
    eq_open_folder: { args: JsonValue; answer: JsonValue };
    eq_use_menu: { args: JsonValue; answer: JsonValue };
    eq_use_on_device: { args: JsonValue; answer: JsonValue };
    eq_update_profile: { args: JsonValue; answer: JsonValue };
    eq_restore_profile: { args: JsonValue; answer: JsonValue };
    eq_live_undo: { args: JsonValue; answer: JsonValue };
  }
}

export {};
