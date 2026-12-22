// Rust stood in for behind EQ method: the settings, limits, layouts and EQ apps as Rust gives them (its own recorded
// answers), the automatic values, the boxes' rules, a calculation that a test moves on by hand, and the profiles.

import recordedText from "../../../rust/studio/tests/fixtures/service.json?raw";
import { cmdError, type Handlers } from "../../src/lib/api/mock";
import type { AppState } from "../../src/lib/api/types/AppState.gen";
import type { AutoResult } from "../../src/lib/api/types/AutoResult.gen";
import type { EqFilter } from "../../src/lib/api/types/EqFilter.gen";
import type { EqState } from "../../src/lib/api/types/EqState.gen";
import type { FormArgs } from "../../src/lib/api/types/FormArgs.gen";
import type { InputsRigs } from "../../src/lib/api/types/InputsRigs.gen";
import type { ProfileEq } from "../../src/lib/api/types/ProfileEq.gen";
import type { ProfileRow } from "../../src/lib/api/types/ProfileRow.gen";
import type { RunPayload } from "../../src/lib/api/types/RunPayload.gen";
import type { RunState } from "../../src/lib/api/types/RunState.gen";
import { read } from "../../src/screens/eq/method/paths";
import { FILES, FILTERS, Studio } from "../eq/fixture";
import { fromRust } from "../main/fixture";
import { settle } from "./settle";

const recorded = JSON.parse(recordedText) as { state: EqState; auto: AutoResult };
export const META = recorded.state;
export const AUTO = recorded.auto;
/** settings.CHOICES of the boxes with a list. */
export const CHOICES: Record<string, unknown[]> = {
  "site.sample_rate": [44100, 48000, 88200, 96000],
  "best_fit.bands.step": [0.1, 0.5, 1],
  "target_adjust.bass_q": [0.4, 0.5, 0.6, 0.707, 0.8],
  "target_adjust.ear_q": [0.4, 0.707, 1, 1.414, 2],
  "target_adjust.treble_q": [0.42, 0.5, 0.6, 0.707, 0.8],
  "target_adjust.air_q": [0.4, 0.707, 1, 1.414, 2],
};

/** Two results: 3 filters, which Best fit recommends, and 5. */
export const RESULT: RunPayload = {
  mode: "best_fit",
  results: [
    { id: 0, filters: FILTERS, preamp: -5, rms: 0.42, n_filters: 3, max_q: 2.5, max_boost: 6 },
    {
      id: 1,
      filters: [...FILTERS, { type: "PK", freq: 3000, gain: 1, q: 2 }, { type: "PK", freq: 200, gain: -1, q: 1 }],
      preamp: -5,
      rms: 0.31,
      n_filters: 5,
      max_q: 2.5,
      max_boost: 6,
    },
  ],
  device: "HD 600",
  target_name: "Harman 2018",
  meas_files: ["HD 600 L.txt", "HD 600 R.txt"],
  target_file: "Harman 2018.txt",
  pick: 0,
  best: 1,
  seconds: 1.4,
  pick_case: "target",
  ear_db: 0.25,
  settings: {},
};

export const peak = (freq: number, gain: number, q = 1, enabled = true): EqFilter => ({ type: "PK", freq, gain, q, enabled });
export const profileRow = (id: string, name: string, used_by = "–"): ProfileRow => ({
  id,
  name,
  eq: "2 filters, pre-amp -3 dB",
  used_by,
  from: "",
  from_path: "",
  delete_question: "",
});
export const profileEq = (name: string, filters: EqFilter[], left_out: string[] = []): ProfileEq => ({
  name,
  filters,
  preamp: null,
  left_out,
  format: "Equalizer APO",
});

const text = (v: unknown): string => (Array.isArray(v) ? v.join(", ") : String(v));
const steps: Record<string, number> = { "target_adjust.tilt": 0.1, "scoring.band_hz.0": 10, "performance.cores": 1 };

export class MethodStudio extends Studio {
  /** The automatic values for the files. */
  auto: Record<string, unknown> = { ...AUTO.values };
  run: RunState = { id: null, status: "idle", mode: "", done: 0, total: 0, message: "", elapsed: null, result: null };
  profiles: ProfileRow[] = [];
  profileEqs: Record<string, ProfileEq> = {};

  constructor(files: InputsRigs = FILES) {
    super(files);
    this.settings = { ...structuredClone(META.defaults), files: this.settings.files };
  }

  override state(): EqState {
    const { defaults, limits, limit_pairs, auto_paths, layouts, eq_apps } = META;
    const output_dir = "C:\\Users\\you\\Documents\\AutoEQ Studio\\Saved EQs";
    return { ...super.state(), defaults, limits, limit_pairs, auto_paths, layouts, eq_apps, choices: CHOICES, output_dir };
  }

  setting = (path: string) => read(this.settings, path);

  /** Settings as they are before the page opens. */
  with(values: Record<string, unknown>): this {
    for (const [path, value] of Object.entries(values)) {
      const keys = path.split(".");
      let at = this.settings;
      for (const k of keys.slice(0, -1)) at = at[k] as Record<string, unknown>;
      at[keys.at(-1)!] = value;
    }
    return this;
  }

  limitsOf(path: string): { min: number; max: number } | undefined {
    return META.limits[path] as { min: number; max: number } | undefined;
  }

  /** eqset::forms::typed, as far as these tests type. */
  typed({ path = "", kind, text: t = "", settings = {} }: FormArgs) {
    const parts = kind === "num" ? [t] : t.split(/[,\s]+/);
    const span = kind === "intlist" ? /^(\d+)-(\d+)$/.exec(t.trim()) : null;
    const values = span
      ? Array.from({ length: +span[2] - +span[1] + 1 }, (_, i) => +span[1] + i)
      : parts.map((p) => (p.trim() ? Number(p) : NaN));
    if (values.some(Number.isNaN)) return { do: "bad" as const, words: "Enter a number" };
    const limit = this.limitsOf(path);
    if (limit && values.some((v) => v < limit.min || v > limit.max)) {
      return { do: "bad" as const, words: `Allowed: ${limit.min} to ${limit.max}` };
    }
    const pair = META.limit_pairs.find(([, to]) => to === path);
    const from = pair && Number(read(settings, pair[0]));
    if (from !== undefined && values.some((v) => v <= from)) {
      return { do: "bad" as const, words: `Must be more than ${from}` };
    }
    return { do: "use" as const, value: kind === "num" ? values[0] : values };
  }

  handlersNow(app: Partial<AppState> = {}): Handlers {
    return {
      ...super.handlers({ import_folder: this.state().output_dir, ...app }),
      eq_analysis: () => AUTO.analysis!,
      eq_auto: (a) => {
        const auto = (a.settings?.auto ?? {}) as { enabled: boolean; manual: string[] };
        const manual = Object.values(META.auto_paths).flat().filter((p) => auto.manual.includes(p));
        const values = auto.enabled ? this.auto : {};
        return { ...AUTO, enabled: auto.enabled, values, manual, analysis: a.analysis ?? null };
      },
      form_typed: (a) => this.typed(a),
      form_left: (a) => {
        const limit = this.limitsOf(a.path!);
        const v = Number(a.text);
        if (a.kind !== "num" || !limit || !a.text || Number.isNaN(v) || (v >= limit.min && v <= limit.max)) {
          return { value: null, show: null, say: null };
        }
        const to = v < limit.min ? limit.min : limit.max;
        return { value: to, show: String(to), say: `Adjusted to ${to} (allowed: ${limit.min} to ${limit.max})` };
      },
      form_step: (a) => {
        const value = Math.round((Number(a.text) + a.n! * (steps[a.path!] ?? 0.5)) * 1e6) / 1e6;
        return { do: "use", text: text(value), value };
      },
      run_state: () => this.run,
      run_start: (a) => {
        if (this.run.status === "running") throw cmdError("busy", "Another EQ calculation is already in progress");
        this.settings = a.settings ?? this.settings;
        this.run = { ...this.run, id: (this.run.id ?? 0) + 1, status: "running", message: "In progress…", result: null };
        return { id: this.run.id! };
      },
      run_cancel: null,
      sw_profiles: () => this.profiles,
      eq_read_profile: (a) => this.profileEqs[a.id!] ?? null,
    };
  }

  // ---------------------------------------------------------------- the calculation, moved on by a test

  async progress(done: number, total: number, message: string, elapsed = 0): Promise<void> {
    Object.assign(this.run, { done, total, message, elapsed });
    await fromRust("run-progress", { id: this.run.id, done, total, message, elapsed });
  }

  async ends(status: "done" | "error" | "cancelled" = "done", more: { message?: string; result?: RunPayload } = {}) {
    const { message = "", result = RESULT } = more;
    Object.assign(this.run, { status, message, result: status === "done" ? result : null });
    await fromRust("run-ended", { id: this.run.id, status, message });
    await settle();
  }
}
