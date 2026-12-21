// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { AddArgs } from "./types/AddArgs.gen";
import type { FileMoved } from "./types/FileMoved.gen";
import type { FilesAdded } from "./types/FilesAdded.gen";
import type { FilesRemoved } from "./types/FilesRemoved.gen";
import type { MoveOldArgs } from "./types/MoveOldArgs.gen";
import type { NamesArgs } from "./types/NamesArgs.gen";
import type { NoArgs } from "./types/NoArgs.gen";
import type { OldMoved } from "./types/OldMoved.gen";
import type { OldPlaces } from "./types/OldPlaces.gen";
import type { SourceArgs } from "./types/SourceArgs.gen";
import type { TargetSaveArgs } from "./types/TargetSaveArgs.gen";
import type { TargetSaved } from "./types/TargetSaved.gen";
import type { UseAnswer } from "./types/UseAnswer.gen";

declare module "./maps" {
  interface Commands {
    files_add: { args: AddArgs; answer: FilesAdded };
    files_remove: { args: NamesArgs; answer: FilesRemoved };
    files_move: { args: NamesArgs; answer: FileMoved };
    files_use: { args: SourceArgs; answer: UseAnswer };
    target_save: { args: TargetSaveArgs; answer: TargetSaved };
    files_old_places: { args: NoArgs; answer: OldPlaces };
    files_move_old: { args: MoveOldArgs; answer: OldMoved };
  }
}

export {};
