// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { JsonValue } from "./types/JsonValue.gen";

declare module "./maps" {
  interface Commands {
    trace_load: { args: JsonValue; answer: JsonValue };
    trace_picture: { args: JsonValue; answer: JsonValue };
    trace_state: { args: JsonValue; answer: JsonValue };
    trace_set: { args: JsonValue; answer: JsonValue };
    trace_line: { args: JsonValue; answer: JsonValue };
    trace_tool: { args: JsonValue; answer: JsonValue };
    trace_auto: { args: JsonValue; answer: JsonValue };
    trace_curve: { args: JsonValue; answer: JsonValue };
    trace_edit: { args: JsonValue; answer: JsonValue };
    trace_detect: { args: JsonValue; answer: JsonValue };
    trace_read_labels: { args: JsonValue; answer: JsonValue };
    trace_auto_read: { args: JsonValue; answer: JsonValue };
    trace_add: { args: JsonValue; answer: JsonValue };
    trace_save_txt: { args: JsonValue; answer: JsonValue };
    trace_remove_image: { args: JsonValue; answer: JsonValue };
    trace_sample: { args: JsonValue; answer: JsonValue };
    trace_keep: { args: JsonValue; answer: JsonValue };
    trace_put_back: { args: JsonValue; answer: JsonValue };
  }
}

export {};
