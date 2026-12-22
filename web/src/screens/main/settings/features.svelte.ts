// Features (Settings › Features and its window): Simple, Advanced or your own selection of 14 features, and whether the
// hidden ones use their default values. Rust keeps the selection and puts the hidden features' values aside.

import { call } from "../../../lib/api";
import type { Features } from "../../../lib/api/types/Features.gen";
import { wordsOf, type Shell } from "../shell.svelte";
import { Pending } from "./pending.svelte";
import { savesDone } from "./saves";

export const MODES = [
  { value: "simple", text: "Simple" },
  { value: "advanced", text: "Advanced" },
  { value: "custom", text: "Custom" },
];

/** The window's three columns: each part of the app with its features, by Rust's key and today's words. */
export const COLUMNS: readonly (readonly { part: string; features: readonly (readonly [string, string])[] }[])[] = [
  [
    {
      part: "Target and Measurement",
      features: [
        ["adjust", "Adjust"],
        ["other_meas", "Other measurements of this model"],
        ["sources", "Sources (in Find)"],
        ["trace", "Trace a graph image"],
      ],
    },
    {
      part: "EQ method",
      features: [
        ["manual", "Manual"],
        ["settings", "Settings"],
      ],
    },
  ],
  [
    {
      part: "Your result",
      features: [
        ["handles", "The handles on the EQ graph"],
        ["all_results", "All results"],
        ["compare", "Keep to compare"],
        ["update_profile", "Update a profile"],
      ],
    },
  ],
  [
    {
      part: "Graph",
      features: [
        ["graph_views", "View, Y range, Channels and Files"],
        ["history", "History"],
      ],
    },
    { part: "Listen", features: [["hide_names", "Blind test"]] },
    { part: "Profiles", features: [["edit_profile", "Edit in Make an EQ"]] },
  ],
];

export const KEYS: readonly string[] = COLUMNS.flat().flatMap((p) => p.features.map(([key]) => key));

/** Make an EQ's side: the settings it shows now, which a hidden feature's values are put aside from, and what they are
 * after it. */
export interface EqSettings {
  now: () => Record<string, unknown>;
  show: (settings: Record<string, unknown>) => void;
}

let eq: EqSettings | null = null;

/** Make an EQ gives its side here once it has loaded. Returns what takes it out. */
export function eqSettings(side: EqSettings): () => void {
  eq = side;
  return () => {
    if (eq === side) eq = null;
  };
}

const pending = new Pending<Features>();

export function featuresOf(shell: Shell): Features {
  return pending.now ?? shell.app.features;
}

/** One selection for Settings' list and its window: the change shows at once and is saved. */
function change(shell: Shell, next: Features): void {
  const send = async () => {
    try {
      await savesDone();
      const { mode, on, defaults } = next;
      const done = await call("features_set", { mode, on, defaults, ...(eq ? { settings: eq.now() } : {}) });
      if (done.settings) eq?.show(done.settings);
    } catch (e) {
      shell.say(wordsOf(e));
    }
  };
  void pending.set(next, send, () => shell.refresh());
}

export function choose(shell: Shell, mode: string): void {
  const was = featuresOf(shell);
  // (a first Custom starts from what was in sight)
  const on = mode === "custom" && !was.on.length ? was.shown : was.on;
  const shown = mode === "advanced" ? [...KEYS] : mode === "custom" ? on : [];
  change(shell, { ...was, mode, on, shown });
}

/** A feature ticked or cleared, in Custom. */
export function show(shell: Shell, key: string, shows: boolean): void {
  const was = featuresOf(shell);
  if (was.mode !== "custom") return;
  const on = [...was.on.filter((k) => k !== key), ...(shows ? [key] : [])];
  change(shell, { ...was, on, shown: on });
}

export function setDefaults(shell: Shell, defaults: boolean): void {
  change(shell, { ...featuresOf(shell), defaults });
}
