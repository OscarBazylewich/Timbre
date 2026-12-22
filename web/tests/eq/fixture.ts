// Make an EQ in the main window with Rust stood in for: your files, and curves of today's 480 points that follow the
// files in use and the settings, as eq_curves' do.

import { fireEvent, waitFor } from "@testing-library/svelte";
import { emit } from "@tauri-apps/api/event";
import { tick } from "svelte";
import type { AppState } from "../../src/lib/api/types/AppState.gen";
import type { CurvesAnswer } from "../../src/lib/api/types/CurvesAnswer.gen";
import type { EqFilter } from "../../src/lib/api/types/EqFilter.gen";
import type { EqState } from "../../src/lib/api/types/EqState.gen";
import type { InputsRigs } from "../../src/lib/api/types/InputsRigs.gen";
import type { Message } from "../../src/lib/api/types/Message.gen";
import type { Numbers } from "../../src/lib/api/types/Numbers.gen";
import type { RigNote } from "../../src/lib/api/types/RigNote.gen";
import { called, cmdError, type Handlers } from "../../src/lib/api/mock";
import { deviceOf, stem } from "../../src/screens/eq/layout/files";
import { appState, open as openWindow, RUST } from "../main/fixture";
import { stand } from "./parts";
import WithParts from "./WithParts.svelte";

export const FEATURES = [
  ..."adjust other_meas sources trace graph_views history manual settings handles all_results compare".split(" "),
  ..."update_profile hide_names edit_profile".split(" "),
];

export const POINTS = 480;
export const F = Array.from({ length: POINTS }, (_, i) => 20 * 1000 ** (i / (POINTS - 1)));

const bump = (hz: number, at: number, height: number, width: number) =>
  height * Math.exp(-((Math.log2(hz / at) / width) ** 2));
export const TARGET = F.map((hz) => 60 + bump(hz, 2900, 10, 0.9) + bump(hz, 30, 3, 2) - bump(hz, 20000, 14, 0.8));
/** A measurement of its own for each file. */
export const measured = (file: string): number[] => {
  const n = [...file].reduce((sum, ch) => sum + ch.charCodeAt(0), 0) % 7;
  return F.map((hz, i) => TARGET[i] + bump(hz, 25, 5, 2) - bump(hz, 700, 3, 1.2) - bump(hz, 9000, 6 + n / 3, 0.4) + n / 3);
};
const average = (curves: number[][]) => F.map((_, i) => curves.reduce((sum, c) => sum + c[i], 0) / curves.length);

export const FILES: InputsRigs = {
  rigs: { "HD 600 L.txt": "711", "HD 600 R.txt": "711", "IE 900.txt": "5128" },
  targets: ["Harman 2018.txt", "Diffuse field 5128.txt", "Flat.txt"],
  active_target: "Harman 2018.txt",
  measurements: [
    { name: "IE 900.txt", included: false },
    { name: "HD 600 L.txt", included: true },
    { name: "HD 600 R.txt", included: true },
  ],
  device: "HD 600",
};
export const NOTHING_YET: InputsRigs = { rigs: {}, targets: [], active_target: "", measurements: [], device: "" };

export const RIG: RigNote = {
  names: {},
  state: "same" as RigNote["state"],
  applied: false,
  enabled: true,
  meas_rig: "711",
  meas_sure: true,
  target_rig: "711",
  target_how: "from its name",
  device: "headphone",
  unit: null,
  by_curve: null,
  models: null,
  bands: null,
  conversion: null,
  uncertainty: null,
  mismatch: null,
  via: null,
  error: null,
};

type Files = { active_target?: string; excluded?: string[] };

/** Rust's side: the settings saved and the files there, and what they give. */
export class Studio {
  settings: Record<string, unknown> = {
    files: { active_target: FILES.active_target, excluded: ["IE 900.txt"] },
    rig_convert: { enabled: true },
    scoring: { band_hz: [20, 10000] },
    target_adjust: { tilt: 0, bass_gain: 0 },
    history: { eqd_before: true, keep: "saved" },
    site: { sample_rate: 48000 },
  };
  files: InputsRigs;
  history: Record<string, unknown>[] = [];
  rig = RIG;
  notices: { imported: string | null; set_aside: string[] } = { imported: null, set_aside: [] };

  constructor(files: InputsRigs = FILES) {
    this.files = structuredClone(files);
    this.settings.files = {
      active_target: files.active_target,
      excluded: files.measurements.filter((m) => !m.included).map((m) => m.name),
    };
  }

  inputs(settings = this.settings): InputsRigs {
    const { active_target = "", excluded = [] } = (settings.files ?? {}) as Files;
    const { targets, measurements } = this.files;
    return {
      ...this.files,
      active_target: targets.includes(active_target) ? active_target : (targets[0] ?? ""),
      measurements: measurements.map(({ name }) => ({ name, included: !excluded.includes(name) })),
    };
  }

  state(): EqState {
    return {
      settings: this.settings,
      defaults: {},
      limits: {},
      limit_pairs: [],
      choices: {},
      auto_paths: {},
      modes: {},
      inputs: this.inputs(),
      layouts: [],
      eq_apps: [],
      cpu_count: 8,
      output_dir: "",
      downloads_dir: "",
      home: "C:\\Users\\you",
      library_defaults: [],
      database_sites: [],
      database_groups: [],
      rigs: {},
      rig_notes: {},
      unit_convs: {},
      formats: [],
    };
  }

  curves(settings: Record<string, unknown>, seq: number | null): CurvesAnswer {
    const { targets, active_target, measurements } = this.inputs(settings);
    if (!targets.length) throw cmdError("words", "No target selected");
    const on = measurements.filter((m) => m.included).map((m) => m.name);
    if (!on.length) throw cmdError("words", "No measurement selected");
    const channels = on.map(measured);
    const tilt = Number((settings.target_adjust as { tilt?: number } | undefined)?.tilt ?? 0);
    const shift = targets.indexOf(active_target);
    return {
      seq,
      f: F,
      meas: average(channels),
      target: TARGET.map((v, i) => v + shift + tilt * Math.log2(F[i] / 1000)),
      channels,
      channel_names: on,
      name: deviceOf(on[0]),
      target_name: stem(active_target),
      no_eq_rms: 2.23,
      band_problem: null,
      rig: this.rig,
    };
  }

  numbers(filters: readonly Pick<EqFilter, "freq" | "gain" | "q">[], settings = this.settings): Numbers {
    const eq = F.map((hz) => filters.reduce((sum, x) => sum + bump(hz, x.freq, x.gain, 1.2 / x.q), 0));
    let meas: number[] | null = null;
    try {
      meas = this.curves(settings, null).meas;
    } catch {
      // (an EQ with no curves under it)
    }
    const highest = Math.max(0, ...eq);
    return {
      f: F,
      eq,
      with_eq: meas && meas.map((v, i) => v + eq[i]),
      rms: 0.3,
      ear: 0.2,
      ear_at: 3000,
      preamp_raw: -highest,
      preamp: Math.floor(-highest * 10) / 10,
      n: filters.length,
      max_q: 1,
      max_boost: highest,
    };
  }

  /** The commands that Make an EQ calls, answered by this. */
  handlers(app: Partial<AppState> = {}): Handlers {
    const shown = app.features?.shown ?? FEATURES;
    return {
      ...RUST,
      app_state: () =>
        appState({
          page: "eq",
          ui: { graph: { view: "abs", y: "auto", channels: false, hidden: [] } } as unknown as AppState["ui"],
          features: { mode: "custom", on: [...shown], defaults: true, shown: [...shown] },
          documents: "C:\\Users\\you\\Documents",
          ...app,
        }),
      files_old_places: { offer: false, folder: "", places: [], count: 0 },
      eq_open: () => ({ state: this.state(), history: this.history, notices: this.notices }),
      eq_state: () => this.state(),
      features_set: (a) => ({
        features: { mode: "advanced", on: [], defaults: true, shown: [...shown] },
        settings: a.settings ?? this.settings,
        changed: [],
      }),
      eq_save_settings: (a) => {
        this.settings = a.settings ?? this.settings;
        return { inputs: this.inputs() };
      },
      eq_curves: (a) => this.curves(a.settings ?? this.settings, a.seq ?? null),
      eq_numbers: (a) => this.numbers(a.filters ?? [], a.settings),
      eq_edit: (a) => ({ ...this.numbers(a.filters ?? [], a.settings), live: null }),
      eq_preview: (a) => ({ name: a.name ?? "", kind: "measurement", vals: measured(a.name ?? "") }),
      hist_list: () => ({ entries: this.history }),
      lib_scan: () => ({}) as never,
      app_set_ui: null,
      win_open: "made",
      help_hover: null,
    };
  }
}

export const FILTERS: EqFilter[] = [
  { type: "LSQ", freq: 90, gain: -5, q: 0.7, enabled: true },
  { type: "PK", freq: 700, gain: 3, q: 1, enabled: true },
  { type: "PK", freq: 9000, gain: 6, q: 2.5, enabled: true },
];

/** The main window with Make an EQ in it, whole. Rust is already stood in for. */
export async function openEq(o: { target?: HTMLElement; waits?: boolean } = {}) {
  const w = await openWindow({ code: async (screen) => (screen === "eq" ? WithParts : null), target: o.target });
  if (o.waits !== false) {
    await waitFor(() => {
      if (w.shell.eq !== "ready") throw new Error(`Make an EQ is ${w.shell.eq}`);
    });
    await tick();
  }
  const box = w.c;
  return {
    ...w,
    /** The page's state. */
    get eq() {
      return stand.eq!;
    },
    guide: <T extends HTMLElement = HTMLElement>(name: string) => box.querySelector<T>(`[data-guide='${name}']`),
    words: (name: string) => box.querySelector(`[data-guide='${name}']`)?.textContent?.trim() ?? null,
    title: () => (box.querySelector(".title")?.textContent ?? "").trim().replace(/\s+/g, " "),
    /** The names over the graph: each with whether its curve shows. */
    names: () =>
      Object.fromEntries(
        [...box.querySelectorAll<HTMLElement>("[data-guide='curve-names'] .name")].map((b) => [
          b.textContent?.trim(),
          b.ariaPressed === "true",
        ]),
      ),
    name: (words: string) =>
      [...box.querySelectorAll<HTMLElement>("[data-guide='curve-names'] .name")].find((b) => b.textContent?.trim() === words)!,
    /** The curves drawn on the graph now. */
    curves: () => [...box.querySelectorAll<SVGPathElement>("[data-curve]")].map((p) => p.dataset.curve),
    path: (key: string) => box.querySelector(`[data-curve='${key}']`)?.getAttribute("d") ?? null,
    unit: () => box.querySelector("[data-guide='graph'] .unit")?.textContent,
    marks: (graph: "graph" | "eq-graph" = "graph") =>
      [...box.querySelectorAll(`[data-guide='${graph}'] .axis-y .num`)].map((s) => Number(s.textContent)),
  };
}

export async function told(message: Message): Promise<void> {
  await emit("told", { from: "find", message });
  await tick();
}

/** The commands called, by name, and what one was called with each time. */
export const names = () => called().map((c) => c.name);
export const count = (name: string) => names().filter((n) => n === name).length;
export const argsOf = (name: string) =>
  called()
    .filter((c) => c.name === name)
    .map((c) => c.args as Record<string, unknown>);

/** The box open with this title, and a button of it pressed by its words. */
export const box = (title: string) => document.querySelector<HTMLDialogElement>(`dialog[open][aria-label='${title}']`);
export const press = (dialog: Element, words: string) =>
  [...dialog.querySelectorAll("button")].find((b) => b.textContent?.trim() === words)!.click();

/** A key pressed where the focus is. */
export const key = (name: string, more: KeyboardEventInit = {}) =>
  void fireEvent.keyDown(document.activeElement ?? document.body, { key: name, ...more });

/** An answer that comes when the test gives it. */
export function held<T>() {
  let give!: (v: T) => void;
  return { answer: new Promise<T>((r) => (give = r)), give };
}

export const frame = () => new Promise<void>((r) => requestAnimationFrame(() => r()));
