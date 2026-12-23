// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { AddToDevice } from "./types/AddToDevice.gen";
import type { CheckArgs } from "./types/CheckArgs.gen";
import type { CheckLine } from "./types/CheckLine.gen";
import type { DeviceKey } from "./types/DeviceKey.gen";
import type { DeviceProfile } from "./types/DeviceProfile.gen";
import type { DeviceRemoved } from "./types/DeviceRemoved.gen";
import type { DevicesArgs } from "./types/DevicesArgs.gen";
import type { DevicesView } from "./types/DevicesView.gen";
import type { RenameDevice } from "./types/RenameDevice.gen";
import type { RestoreDevice } from "./types/RestoreDevice.gen";
import type { SetActive } from "./types/SetActive.gen";
import type { SwitcherChange } from "./types/SwitcherChange.gen";
import type { TakenOff } from "./types/TakenOff.gen";

declare module "./maps" {
  interface Commands {
    sw_devices: { args: DevicesArgs; answer: DevicesView };
    sw_set_active: { args: SetActive; answer: boolean };
    sw_rename_device: { args: RenameDevice; answer: null };
    sw_remove_device: { args: DeviceKey; answer: DeviceRemoved };
    sw_restore_device: { args: RestoreDevice; answer: string | null };
    sw_add_to_device: { args: AddToDevice; answer: string | null };
    sw_remove_from_device: { args: DeviceProfile; answer: TakenOff | null };
    sw_check: { args: CheckArgs; answer: CheckLine };
    sw_compare_off: { args: DeviceKey; answer: null };
  }
  interface Events {
    "switcher": SwitcherChange;
  }
}

export {};
