// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Autostart } from "./types/Autostart.gen";
import type { FeaturesArgs } from "./types/FeaturesArgs.gen";
import type { FeaturesSet } from "./types/FeaturesSet.gen";
import type { FolderArgs } from "./types/FolderArgs.gen";
import type { FolderChange } from "./types/FolderChange.gen";
import type { FolderChanged } from "./types/FolderChanged.gen";
import type { FolderCount } from "./types/FolderCount.gen";
import type { HotkeyNote } from "./types/HotkeyNote.gen";
import type { HotkeySet } from "./types/HotkeySet.gen";
import type { NoArgs } from "./types/NoArgs.gen";
import type { OnOff } from "./types/OnOff.gen";
import type { SetHotkey } from "./types/SetHotkey.gen";
import type { SetMatched } from "./types/SetMatched.gen";

declare module "./maps" {
  interface Commands {
    app_set_notify: { args: OnOff; answer: null };
    app_set_autostart: { args: OnOff; answer: Autostart };
    app_set_hotkey: { args: SetHotkey; answer: HotkeySet };
    sw_set_matched: { args: SetMatched; answer: null };
    files_folder_check: { args: FolderArgs; answer: string | null };
    files_folder_count: { args: FolderArgs; answer: FolderCount };
    files_folder_change: { args: FolderChange; answer: FolderChanged };
    files_open_folder: { args: NoArgs; answer: null };
    features_set: { args: FeaturesArgs; answer: FeaturesSet };
    app_restart: { args: NoArgs; answer: null };
  }
  interface Events {
    "hotkey-note": HotkeyNote;
  }
}

export {};
