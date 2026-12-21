// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { JsonValue } from "./types/JsonValue.gen";

declare module "./maps" {
  interface Commands {
    wait_start: { args: JsonValue; answer: JsonValue };
    wait_paste: { args: JsonValue; answer: JsonValue };
    wait_cancel: { args: JsonValue; answer: JsonValue };
  }
  interface Events {
    "wait": JsonValue;
  }
}

export {};
