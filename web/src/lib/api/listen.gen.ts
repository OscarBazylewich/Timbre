// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { AudioArgs } from "./types/AudioArgs.gen";
import type { AudioFile } from "./types/AudioFile.gen";
import type { AudioState } from "./types/AudioState.gen";
import type { DeviceEq } from "./types/DeviceEq.gen";
import type { FileArgs } from "./types/FileArgs.gen";
import type { Levels } from "./types/Levels.gen";
import type { ListenArgs } from "./types/ListenArgs.gen";
import type { ListenList } from "./types/ListenList.gen";
import type { ListenSaved } from "./types/ListenSaved.gen";
import type { Marker } from "./types/Marker.gen";
import type { NoArgs } from "./types/NoArgs.gen";

declare module "./maps" {
  interface Commands {
    listen_list: { args: ListenArgs; answer: ListenList };
    listen_save: { args: ListenArgs; answer: ListenSaved };
    audio_play: { args: AudioArgs; answer: Levels };
    audio_set: { args: AudioArgs; answer: Levels };
    audio_stop: { args: NoArgs; answer: null };
    audio_open_file: { args: FileArgs; answer: AudioFile | null };
    audio_device_eq: { args: NoArgs; answer: DeviceEq | null };
  }
  interface Events {
    "audio-marker": Marker;
    "audio-state": AudioState;
  }
}

export {};
