// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { ApoOpen } from "./types/ApoOpen.gen";
import type { NoArgs } from "./types/NoArgs.gen";
import type { SetupArgs } from "./types/SetupArgs.gen";
import type { SetupDone } from "./types/SetupDone.gen";
import type { SetupInfo } from "./types/SetupInfo.gen";

declare module "./maps" {
  interface Commands {
    apo_setup_info: { args: NoArgs; answer: SetupInfo };
    apo_add: { args: SetupArgs; answer: SetupDone };
    apo_remove: { args: NoArgs; answer: null };
    apo_open: { args: ApoOpen; answer: null };
  }
}

export {};
