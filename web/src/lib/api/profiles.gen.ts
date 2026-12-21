// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { JsonValue } from "./types/JsonValue.gen";

declare module "./maps" {
  interface Commands {
    sw_profiles: { args: JsonValue; answer: JsonValue };
    sw_import_profiles: { args: JsonValue; answer: JsonValue };
    sw_rename_profile: { args: JsonValue; answer: JsonValue };
    sw_delete_profile: { args: JsonValue; answer: JsonValue };
  }
}

export {};
