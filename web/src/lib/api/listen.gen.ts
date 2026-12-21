// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { JsonValue } from "./types/JsonValue.gen";

declare module "./maps" {
  interface Commands {
    listen_list: { args: JsonValue; answer: JsonValue };
    listen_save: { args: JsonValue; answer: JsonValue };
    audio_play: { args: JsonValue; answer: JsonValue };
    audio_set: { args: JsonValue; answer: JsonValue };
    audio_stop: { args: JsonValue; answer: JsonValue };
    audio_open_file: { args: JsonValue; answer: JsonValue };
    audio_device_eq: { args: JsonValue; answer: JsonValue };
  }
  interface Events {
    "audio-marker": JsonValue;
    "audio-state": JsonValue;
  }
}

export {};
