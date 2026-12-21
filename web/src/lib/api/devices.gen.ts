// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { JsonValue } from "./types/JsonValue.gen";

declare module "./maps" {
  interface Commands {
    sw_devices: { args: JsonValue; answer: JsonValue };
    sw_set_active: { args: JsonValue; answer: JsonValue };
    sw_rename_device: { args: JsonValue; answer: JsonValue };
    sw_remove_device: { args: JsonValue; answer: JsonValue };
    sw_restore_device: { args: JsonValue; answer: JsonValue };
    sw_add_to_device: { args: JsonValue; answer: JsonValue };
    sw_remove_from_device: { args: JsonValue; answer: JsonValue };
    sw_check: { args: JsonValue; answer: JsonValue };
  }
  interface Events {
    "switcher": JsonValue;
  }
}

export {};
