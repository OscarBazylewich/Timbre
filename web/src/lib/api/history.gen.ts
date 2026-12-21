// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { HistAddArgs } from "./types/HistAddArgs.gen";
import type { HistAdded } from "./types/HistAdded.gen";
import type { HistEntries } from "./types/HistEntries.gen";
import type { HistRemoveArgs } from "./types/HistRemoveArgs.gen";
import type { HistRestoreArgs } from "./types/HistRestoreArgs.gen";
import type { NoArgs } from "./types/NoArgs.gen";

declare module "./maps" {
  interface Commands {
    hist_list: { args: NoArgs; answer: HistEntries };
    hist_add: { args: HistAddArgs; answer: HistAdded };
    hist_remove: { args: HistRemoveArgs; answer: HistEntries };
    hist_restore: { args: HistRestoreArgs; answer: HistEntries };
  }
}

export {};
