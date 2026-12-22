// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { AppState } from "./types/AppState.gen";
import type { AppStateArgs } from "./types/AppStateArgs.gen";
import type { JsonValue } from "./types/JsonValue.gen";
import type { MaxButton } from "./types/MaxButton.gen";
import type { MaxRect } from "./types/MaxRect.gen";
import type { Nav } from "./types/Nav.gen";
import type { NoArgs } from "./types/NoArgs.gen";
import type { OfflineNow } from "./types/OfflineNow.gen";
import type { OnOff } from "./types/OnOff.gen";
import type { OpenUrl } from "./types/OpenUrl.gen";
import type { Opened } from "./types/Opened.gen";
import type { OverPage } from "./types/OverPage.gen";
import type { PageFault } from "./types/PageFault.gen";
import type { PointerPressed } from "./types/PointerPressed.gen";
import type { SetAside } from "./types/SetAside.gen";
import type { SetUi } from "./types/SetUi.gen";
import type { Told } from "./types/Told.gen";
import type { WinBars } from "./types/WinBars.gen";
import type { WinCaption } from "./types/WinCaption.gen";
import type { WinClose } from "./types/WinClose.gen";
import type { WinOpen } from "./types/WinOpen.gen";
import type { WinTell } from "./types/WinTell.gen";

declare module "./maps" {
  interface Commands {
    app_state: { args: AppStateArgs; answer: AppState };
    app_set_ui: { args: SetUi; answer: null };
    app_set_offline: { args: OnOff; answer: null };
    app_idle_ms: { args: NoArgs; answer: number };
    open_url: { args: OpenUrl; answer: null };
    notices_take: { args: NoArgs; answer: Array<string> };
    session_save: { args: JsonValue; answer: null };
    session_load: { args: NoArgs; answer: JsonValue | null };
    sw_compare_toggle: { args: NoArgs; answer: null };
    win_open: { args: WinOpen; answer: Opened };
    win_ready: { args: NoArgs; answer: null };
    win_args: { args: NoArgs; answer: JsonValue };
    win_close: { args: WinClose; answer: null };
    win_caption: { args: WinCaption; answer: null };
    win_max_rect: { args: MaxRect; answer: null };
    win_bars: { args: WinBars; answer: null };
    win_tell: { args: WinTell; answer: null };
  }
  interface Events {
    "offline": OfflineNow;
    "set-aside": SetAside;
    "told": Told;
    "nav": Nav;
    "window-hiding": null;
    "quitting": null;
    "saves-done": null;
    "pointer-pressed": PointerPressed | null;
    "max-button": MaxButton;
    "adjust-place": OverPage | null;
    "page-fault": PageFault;
  }
}

export {};
