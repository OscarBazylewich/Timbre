// Settings in the main window with Rust stood in for as rust\studio\src\settings.rs, apo.rs and backup.rs answer: what
// a command saves shows in the next app_state.

import type { Component } from "svelte";
import type { AppState } from "../../src/lib/api/types/AppState.gen";
import type { Features } from "../../src/lib/api/types/Features.gen";
import type { FeaturesArgs } from "../../src/lib/api/types/FeaturesArgs.gen";
import type { SetupInfo } from "../../src/lib/api/types/SetupInfo.gen";
import type { Handlers } from "../../src/lib/api/mock";
import type { ScreenProps } from "../../src/screens/main/screens";
import { KEYS } from "../../src/screens/main/settings/features.svelte";
import Settings from "../../src/screens/main/settings/Screen.svelte";
import { RUST, appState, open } from "../main/fixture";
import StandIn from "../main/StandIn.svelte";

export const CONFIG = "C:\\Program Files\\EqualizerAPO\\config";
export const FILES = "C:\\Users\\you\\Documents\\Timbre";
export const DOCUMENTS = "C:\\Users\\you\\Documents";

export const apoState = (how: "linked" | "not" | "none"): AppState["apo"] => ({
  found: how !== "none",
  writable: true,
  linked: how === "linked",
  config: how === "none" ? null : CONFIG,
  profiles: null,
  configurator: how !== "none",
  state:
    how === "linked"
      ? "✓ Linked to Equalizer APO"
      : how === "not"
        ? "Not linked to Equalizer APO"
        : "Equalizer APO isn't installed, or its config folder couldn't be found",
  folder_line: how === "none" ? null : `Config folder: ${CONFIG}`,
});

export const REFUSED = (key: string) =>
  `Windows rejected ${key}. Another app or hotkey may already use it. Try a different combination.`;

export const SETUP: SetupInfo = {
  others: [],
  eq_switcher_note: null,
  eq_switcher_autostart: false,
  eq_switcher_running: false,
  files: [],
  playing_note: null,
  backup: "config.txt.timbre-backup",
};

/** Each part of Set up, as an owner of EQ Switcher and of EQ files sees it. */
export const SETUP_FULL: SetupInfo = {
  others: ["Preamp: -6 dB", "Include: my eq.txt", "Include: EQ Switcher\\switcher.txt", "Device: Speakers", "Filter 1: ON PK Fc 100 Hz Gain 3 dB Q 1.41"],
  eq_switcher_note:
    "“Include: EQ Switcher\\switcher.txt” belongs to EQ Switcher, which Timbre replaces (Timbre does " +
    "not have the EQ Switcher profiles. Their EQ files are in the “EQ Switcher\\profiles” folder of Equalizer APO. " +
    "To add them, use “Import EQ files” in Profiles)",
  eq_switcher_autostart: true,
  eq_switcher_running: true,
  files: ["my eq.txt", "Truthear GATE.txt", "old test.txt", "Sennheiser HD 600 (Harman over-ear 2018).txt", "Loudspeakers, desk.txt"].map(
    (name) => ({ name, path: `${CONFIG}\\${name}` }),
  ),
  playing_note: "The enabled EQ file becomes the active EQ for Headphones (FiiO KA17)",
  backup: "config.txt.timbre-backup",
};

/** The app as Rust keeps it, in the hands of a test. */
export class Rust {
  state: AppState;
  setup: SetupInfo = SETUP;
  /** Hotkeys Windows refuses. */
  refused: readonly string[] = [];
  /** A value of a hidden feature (Make an EQ's "settings"), 5 of yours and 0 by default, and the one put aside. */
  mine = 5;
  aside: number | null = null;

  constructor(o: Partial<AppState> = {}) {
    this.state = appState({
      page: "settings",
      version: "Version 2.0.0 · portable (C:\\Timbre)",
      hotkey: "Ctrl+Alt+E",
      apo: apoState("linked"),
      features: { mode: "advanced", on: [], defaults: true, shown: [...KEYS] },
      files_folder: FILES,
      documents: DOCUMENTS,
      backup_name: "Timbre backup 2026-12-21.zip",
      ...o,
    });
  }

  put(o: Partial<AppState>): null {
    this.state = { ...this.state, ...o };
    return null;
  }

  #features(a: FeaturesArgs): Features {
    const was = this.state.features;
    const mode = a.mode ?? was.mode;
    const on = a.on ?? (mode === "custom" && !was.on.length ? was.shown : was.on);
    const shown = mode === "advanced" ? [...KEYS] : mode === "custom" ? on : [];
    return { mode, on, defaults: a.defaults ?? was.defaults, shown };
  }

  readonly handlers: Handlers = {
    ...RUST,
    app_state: () => this.state,
    app_set_notify: ({ on }) => this.put({ notify: on }),
    app_set_offline: ({ on }) => this.put({ offline: on }),
    app_set_autostart: ({ on }) => {
      this.put({ autostart: on });
      return { on, error: null };
    },
    app_set_hotkey: ({ which, text }) => {
      const no = this.refused.includes(text);
      const [key, note] = which === "next" ? (["hotkey", "hotkey_note"] as const) : (["onoff_hotkey", "onoff_note"] as const);
      this.put({ ...(no ? {} : { [key]: text }), [note]: no ? REFUSED(text) : "" });
      return { key: this.state[key], note: this.state[note] };
    },
    sw_set_matched: ({ which, on }) => this.put(which === "onoff" ? { onoff_matched: on } : { profiles_matched: on }),
    features_set: (a) => {
      const features = this.#features(a);
      this.put({ features });
      const hidden = features.defaults && !features.shown.includes("settings");
      if (a.settings) this.mine = a.settings.mine as number;
      if (hidden && this.aside === null) [this.aside, this.mine] = [this.mine, 0];
      if (!hidden && this.aside !== null) [this.aside, this.mine] = [null, this.aside];
      return { features, settings: { mine: this.mine }, changed: [] };
    },
    apo_setup_info: () => this.setup,
    apo_add: () => {
      this.put({ apo: apoState("linked"), banner: null });
      return { problems: [], words: null };
    },
    apo_remove: () => this.put({ apo: apoState("not") }),
    apo_open: null,
    files_open_folder: null,
  };
}

const code = async (screen: string): Promise<Component<ScreenProps>> => (screen === "settings" ? Settings : StandIn);

/** The main window with Settings in it (the other screens stood in for). */
export async function settings(target?: HTMLElement) {
  const w = await open({ code, target });
  const ctl = <T extends HTMLElement = HTMLButtonElement>(name: string) =>
    document.querySelector<T>(`[data-guide="${name}"]`) as T;
  return {
    ...w,
    ctl,
    box: (name: string) => ctl<HTMLInputElement>(name),
    /** The dialog shown on top. */
    dialog: () => [...document.querySelectorAll<HTMLDialogElement>("dialog[open]")].at(-1),
  };
}
