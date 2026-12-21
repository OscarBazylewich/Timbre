// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { AverageArgs } from "./types/AverageArgs.gen";
import type { CmpAnswer } from "./types/CmpAnswer.gen";
import type { CmpQuery } from "./types/CmpQuery.gen";
import type { FilesUsed } from "./types/FilesUsed.gen";
import type { SearchArgs } from "./types/SearchArgs.gen";
import type { WithSettings } from "./types/WithSettings.gen";

declare module "./maps" {
  interface Commands {
    cmp_query: { args: WithSettings; answer: CmpQuery };
    cmp_search: { args: SearchArgs; answer: CmpAnswer | null };
    cmp_average: { args: AverageArgs; answer: FilesUsed };
  }
}

export {};
