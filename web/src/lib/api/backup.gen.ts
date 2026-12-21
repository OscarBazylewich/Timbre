// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { BackupPath } from "./types/BackupPath.gen";
import type { BackupRead } from "./types/BackupRead.gen";
import type { BackupRestored } from "./types/BackupRestored.gen";
import type { BackupSaved } from "./types/BackupSaved.gen";

declare module "./maps" {
  interface Commands {
    backup_save: { args: BackupPath; answer: BackupSaved };
    backup_read: { args: BackupPath; answer: BackupRead };
    backup_restore: { args: BackupPath; answer: BackupRestored };
  }
}

export {};
