// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Copied } from "./types/Copied.gen";
import type { CopyArgs } from "./types/CopyArgs.gen";
import type { ExportArgs } from "./types/ExportArgs.gen";
import type { Exported } from "./types/Exported.gen";
import type { JsonValue } from "./types/JsonValue.gen";
import type { OpenFolderArgs } from "./types/OpenFolderArgs.gen";

declare module "./maps" {
  interface Commands {
    eq_copy: { args: CopyArgs; answer: Copied };
    eq_export: { args: ExportArgs; answer: Exported };
    eq_open_folder: { args: OpenFolderArgs; answer: null };
    eq_use_menu: { args: JsonValue; answer: JsonValue };
    eq_use_on_device: { args: JsonValue; answer: JsonValue };
    eq_update_profile: { args: JsonValue; answer: JsonValue };
    eq_restore_profile: { args: JsonValue; answer: JsonValue };
    eq_live_undo: { args: JsonValue; answer: JsonValue };
  }
}

export {};
