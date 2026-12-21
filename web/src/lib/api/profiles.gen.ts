// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { ImportArgs } from "./types/ImportArgs.gen";
import type { Imported } from "./types/Imported.gen";
import type { NoArgs } from "./types/NoArgs.gen";
import type { ProfileId } from "./types/ProfileId.gen";
import type { ProfileRow } from "./types/ProfileRow.gen";
import type { RenameProfile } from "./types/RenameProfile.gen";

declare module "./maps" {
  interface Commands {
    sw_profiles: { args: NoArgs; answer: Array<ProfileRow> };
    sw_import_profiles: { args: ImportArgs; answer: Imported };
    sw_rename_profile: { args: RenameProfile; answer: boolean };
    sw_delete_profile: { args: ProfileId; answer: null };
  }
}

export {};
