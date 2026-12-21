// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { JsonValue } from "./types/JsonValue.gen";
import type { MaxButton } from "./types/MaxButton.gen";
import type { MaxRect } from "./types/MaxRect.gen";
import type { NoArgs } from "./types/NoArgs.gen";
import type { Opened } from "./types/Opened.gen";
import type { PointerPressed } from "./types/PointerPressed.gen";
import type { Told } from "./types/Told.gen";
import type { WinCaption } from "./types/WinCaption.gen";
import type { WinClose } from "./types/WinClose.gen";
import type { WinOpen } from "./types/WinOpen.gen";
import type { WinTell } from "./types/WinTell.gen";

declare module "./maps" {
  interface Commands {
    app_state: { args: JsonValue; answer: JsonValue };
    app_set_ui: { args: JsonValue; answer: JsonValue };
    app_set_offline: { args: JsonValue; answer: JsonValue };
    app_idle_ms: { args: NoArgs; answer: number };
    open_url: { args: JsonValue; answer: JsonValue };
    notices_take: { args: JsonValue; answer: JsonValue };
    session_save: { args: JsonValue; answer: JsonValue };
    session_load: { args: JsonValue; answer: JsonValue };
    sw_compare_toggle: { args: JsonValue; answer: JsonValue };
    win_open: { args: WinOpen; answer: Opened };
    win_ready: { args: NoArgs; answer: null };
    win_args: { args: NoArgs; answer: JsonValue };
    win_close: { args: WinClose; answer: null };
    win_caption: { args: WinCaption; answer: null };
    win_max_rect: { args: MaxRect; answer: null };
    win_tell: { args: WinTell; answer: null };
  }
  interface Events {
    "offline": JsonValue;
    "set-aside": JsonValue;
    "told": Told;
    "nav": JsonValue;
    "window-hiding": null;
    "pointer-pressed": PointerPressed | null;
    "max-button": MaxButton;
  }
}

export {};
