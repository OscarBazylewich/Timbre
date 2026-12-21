// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { Copied } from "./types/Copied.gen";
import type { CopyArgs } from "./types/CopyArgs.gen";
import type { ExportArgs } from "./types/ExportArgs.gen";
import type { Exported } from "./types/Exported.gen";
import type { LiveSaid } from "./types/LiveSaid.gen";
import type { LiveUndoArgs } from "./types/LiveUndoArgs.gen";
import type { LiveUndone } from "./types/LiveUndone.gen";
import type { OpenFolderArgs } from "./types/OpenFolderArgs.gen";
import type { RestoreArgs } from "./types/RestoreArgs.gen";
import type { UpdateArgs } from "./types/UpdateArgs.gen";
import type { Updated } from "./types/Updated.gen";
import type { UseArgs } from "./types/UseArgs.gen";
import type { UseMenu } from "./types/UseMenu.gen";
import type { UseMenuArgs } from "./types/UseMenuArgs.gen";
import type { UsedOn } from "./types/UsedOn.gen";

declare module "./maps" {
  interface Commands {
    eq_copy: { args: CopyArgs; answer: Copied };
    eq_export: { args: ExportArgs; answer: Exported };
    eq_open_folder: { args: OpenFolderArgs; answer: null };
    eq_use_menu: { args: UseMenuArgs; answer: UseMenu };
    eq_use_on_device: { args: UseArgs; answer: UsedOn };
    eq_update_profile: { args: UpdateArgs; answer: Updated };
    eq_restore_profile: { args: RestoreArgs; answer: string };
    eq_live_undo: { args: LiveUndoArgs; answer: LiveUndone };
  }
  interface Events {
    "live-edit": LiveSaid;
  }
}

export {};
