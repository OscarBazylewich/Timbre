// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { HelpHover } from "./types/HelpHover.gen";
import type { HelpOpen } from "./types/HelpOpen.gen";
import type { Opened } from "./types/Opened.gen";

declare module "./maps" {
  interface Commands {
    help_open: { args: HelpOpen; answer: Opened };
    help_hover: { args: HelpHover; answer: null };
  }
  interface Events {
    "help-entry": string | null;
  }
}

export {};
