// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { JsonValue } from "./types/JsonValue.gen";

declare module "./maps" {
  interface Commands {
    eq_analysis: { args: JsonValue; answer: JsonValue };
    eq_auto: { args: JsonValue; answer: JsonValue };
    run_start: { args: JsonValue; answer: JsonValue };
    run_state: { args: JsonValue; answer: JsonValue };
    run_cancel: { args: JsonValue; answer: JsonValue };
    eq_read_filters: { args: JsonValue; answer: JsonValue };
    eq_read_profile: { args: JsonValue; answer: JsonValue };
    form_typed: { args: JsonValue; answer: JsonValue };
    form_left: { args: JsonValue; answer: JsonValue };
    form_step: { args: JsonValue; answer: JsonValue };
  }
  interface Events {
    "run-progress": JsonValue;
    "run-ended": JsonValue;
  }
}

export {};
