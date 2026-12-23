// The main window with Rust and its screens stood in for (the screens are the next units').

import { render, waitFor } from "@testing-library/svelte";
import { emit } from "@tauri-apps/api/event";
import { tick } from "svelte";
import type { AppState } from "../../src/lib/api/types/AppState.gen";
import type { Banner } from "../../src/lib/api/types/Banner.gen";
import type { Screen } from "../../src/lib/api/types/Screen.gen";
import type { Handlers } from "../../src/lib/api/mock";
import type { screenCode } from "../../src/screens/main/screens";
import { Shell } from "../../src/screens/main/shell.svelte";
import Window from "../../src/screens/main/Window.svelte";
import StandIn from "./StandIn.svelte";

export const LOG = "C:\\Users\\you\\AppData\\Local\\AutoEQ Studio\\app.log";

/** Rust's words (rust\studio\src\settings.rs). */
export const BANNERS: Record<"download" | "folder" | "setup", Banner> = {
  download: {
    words:
      "Equalizer APO is required. Install it, select your playback devices in its Configurator, then restart Windows.",
    button: "Get Equalizer APO",
    action: "download",
    on_settings: true,
  },
  folder: {
    words:
      "Cannot write to Equalizer APO's config folder (C:\\Program Files\\EqualizerAPO\\config). Check your Windows folder permissions, then restart AutoEQ Studio.",
    button: "Open APO's config folder",
    action: "folder",
    on_settings: true,
  },
  setup: {
    words: "Equalizer APO isn't linked to AutoEQ Studio, so EQ won't apply.",
    button: "Add AutoEQ Studio to APO",
    action: "setup",
    on_settings: false,
  },
};

/** Make an EQ's own: Equalizer APO isn't on the device that plays. */
export const DEVICE_BANNER: Banner = {
  words: "Equalizer APO isn't installed on Headphones (Realtek(R) Audio), so EQ won't apply.",
  button: "Open APO's Configurator",
  action: "configurator",
  on_settings: false,
};

export const COMPARE = {
  title: "EQ off, to compare",
  words: "Headphones: same level: 4.2 dB lower, for the same loudness as the EQ. Press Ctrl+Alt+Space to turn EQ back on.",
  button: "Enable it again",
};

export function appState(o: Partial<AppState> = {}): AppState {
  return {
    page: "devices",
    version: "Version 2.0.0",
    offline: false,
    notify: true,
    hotkey: "",
    hotkey_note: "",
    onoff_hotkey: "Ctrl+Alt+Space",
    onoff_note: "",
    onoff_matched: true,
    profiles_matched: false,
    autostart: false,
    files_folder: "C:\\Users\\you\\Documents\\AutoEQ Studio",
    files_custom: false,
    features: { mode: "advanced", on: [], defaults: true, shown: [] },
    apo: {
      found: true,
      writable: true,
      linked: true,
      config: "C:\\Program Files\\EqualizerAPO\\config",
      profiles: null,
      configurator: true,
      state: "",
      folder_line: null,
    },
    banner: null,
    eq_banner: null,
    compare: null,
    ui: {} as AppState["ui"],
    documents: "",
    backup_name: "",
    import_folder: "",
    ...o,
  };
}

/** What the main window asks of Rust as it opens and shows its screens. */
export const RUST: Handlers = {
  app_state: () => appState(),
  win_args: { log: LOG },
  session_load: null,
  session_save: null,
  notices_take: [],
  app_set_ui: null,
  win_max_rect: null,
  win_bars: null,
  app_idle_ms: 0,
};

const standIn: typeof screenCode = async () => StandIn;

/** The main window drawn, its screens stood in for (or as `code` gives them). */
export async function open(o: { code?: typeof screenCode; target?: HTMLElement } = {}) {
  const shell = new Shell();
  const r = render(Window, { target: o.target, props: { shell, code: o.code ?? standIn } });
  await waitFor(() => {
    if (!r.container.querySelector(".topbar")) throw new Error("not drawn yet");
  });
  await tick();
  const c = r.container;
  const q = <T extends HTMLElement = HTMLElement>(s: string) => c.querySelector<T>(s) as T;
  return {
    c,
    q,
    shell,
    tab: (name: string) => [...c.querySelectorAll<HTMLElement>("[role='tab']")].find((t) => t.textContent?.trim() === name || t.ariaLabel === name) as HTMLElement,
    tabs: () => [...c.querySelectorAll<HTMLElement>("[role='tab']")].map((t) => t.textContent?.trim()),
    /** The screen shown now, by its area. */
    shown: () =>
      [...c.querySelectorAll<HTMLElement>(".slot")].filter((s) => !s.hidden).map((s) => s.dataset.screen as Screen),
    unmount: r.unmount,
  };
}

/** An event from Rust, and the page after it. */
export async function fromRust(name: string, payload: unknown = null): Promise<void> {
  await emit(name, payload);
  await tick();
}
