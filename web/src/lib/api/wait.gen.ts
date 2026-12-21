// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { NoArgs } from "./types/NoArgs.gen";
import type { WaitArgs } from "./types/WaitArgs.gen";
import type { WaitNews } from "./types/WaitNews.gen";
import type { WaitStart } from "./types/WaitStart.gen";

declare module "./maps" {
  interface Commands {
    wait_start: { args: WaitArgs; answer: WaitStart };
    wait_paste: { args: NoArgs; answer: null };
    wait_cancel: { args: NoArgs; answer: null };
  }
  interface Events {
    "wait": WaitNews;
  }
}

export {};
