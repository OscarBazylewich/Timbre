// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { AddedArgs } from "./types/AddedArgs.gen";
import type { AddedNames } from "./types/AddedNames.gen";
import type { Directory } from "./types/Directory.gen";
import type { DirectoryArgs } from "./types/DirectoryArgs.gen";
import type { EntryAnswer } from "./types/EntryAnswer.gen";
import type { EntryArgs } from "./types/EntryArgs.gen";
import type { FindAnswer } from "./types/FindAnswer.gen";
import type { FindRowsArgs } from "./types/FindRowsArgs.gen";
import type { LibraryNews } from "./types/LibraryNews.gen";
import type { LibraryStatus } from "./types/LibraryStatus.gen";
import type { ListsNews } from "./types/ListsNews.gen";
import type { ListsStatus } from "./types/ListsStatus.gen";
import type { NoArgs } from "./types/NoArgs.gen";
import type { SourcesArgs } from "./types/SourcesArgs.gen";
import type { SourcesView } from "./types/SourcesView.gen";
import type { StartArgs } from "./types/StartArgs.gen";

declare module "./maps" {
  interface Commands {
    find_rows: { args: FindRowsArgs; answer: FindAnswer };
    lib_scan: { args: StartArgs; answer: LibraryStatus };
    lib_status: { args: NoArgs; answer: LibraryStatus };
    db_refresh: { args: StartArgs; answer: ListsStatus };
    db_status: { args: NoArgs; answer: ListsStatus };
    db_directory: { args: DirectoryArgs; answer: Directory };
    db_added: { args: AddedArgs; answer: AddedNames };
    db_entry: { args: EntryArgs; answer: EntryAnswer };
    sources_view: { args: SourcesArgs; answer: SourcesView };
  }
  interface Events {
    "lists": ListsNews;
    "library": LibraryNews;
  }
}

export {};
