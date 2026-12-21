// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { JsonValue } from "./types/JsonValue.gen";

declare module "./maps" {
  interface Commands {
    app_set_notify: { args: JsonValue; answer: JsonValue };
    app_set_autostart: { args: JsonValue; answer: JsonValue };
    app_set_hotkey: { args: JsonValue; answer: JsonValue };
    sw_set_matched: { args: JsonValue; answer: JsonValue };
    files_folder_check: { args: JsonValue; answer: JsonValue };
    files_folder_count: { args: JsonValue; answer: JsonValue };
    files_folder_change: { args: JsonValue; answer: JsonValue };
    files_open_folder: { args: JsonValue; answer: JsonValue };
    features_set: { args: JsonValue; answer: JsonValue };
  }
  interface Events {
    "hotkey-note": JsonValue;
  }
}

export {};
