// Rust stood in for behind Your result: EQ method's stand-in, a calculation with a result for each number of filters,
// numbers worked out from the filters, Saved EQs, the clipboard, History, the devices with their profiles, and Listen's
// lists. What it keeps follows the rules of rust\studio's result.rs, live.rs and history.rs as far as the page sees
// them.

import type { Handlers } from "../../src/lib/api/mock";
import type { AppState } from "../../src/lib/api/types/AppState.gen";
import type { DeviceChoice } from "../../src/lib/api/types/DeviceChoice.gen";
import type { EqFilter } from "../../src/lib/api/types/EqFilter.gen";
import type { EqState } from "../../src/lib/api/types/EqState.gen";
import type { Numbers } from "../../src/lib/api/types/Numbers.gen";
import type { RunPayload } from "../../src/lib/api/types/RunPayload.gen";
import type { UpdateRow } from "../../src/lib/api/types/UpdateRow.gen";
import type { UseMenu } from "../../src/lib/api/types/UseMenu.gen";
import { F, FILTERS } from "../eq/fixture";
import { META, MethodStudio, peak, RESULT } from "../eq-method/studio";

type Entry = Record<string, unknown> & { key: string };

const result = (id: number, filters: EqFilter[], rms: number, ear: number, more: Record<string, unknown> = {}) => ({
  id,
  filters,
  rms,
  ear,
  ear_at: 3500,
  n_filters: filters.length,
  q_max: 5,
  gain_max: 10,
  max_q: 2.5,
  max_boost: 6,
  preamp: -6,
  layout: "any",
  ...more,
});
const more = [peak(3000, 1, 2), peak(200, -1), peak(4200, -1.5, 3)];

/** Two results of 5 filters and one each of 3, 4 and 6: the app recommends one of 5, the lowest error has 6. */
export const RUN: RunPayload = {
  ...RESULT,
  results: [
    result(0, FILTERS, 0.42, 0.61),
    result(1, [...FILTERS, more[0]], 0.31, 0.33),
    result(2, [...FILTERS, more[0], more[1]], 0.24, 0.18),
    result(3, [...FILTERS, more[1], more[2]], 0.22, 0.2),
    result(4, [...FILTERS, ...more], 0.11, 0.12),
  ],
  pick: 2,
  best: 4,
  pick_case: "target",
  ear_db: 0.25,
};
/** The same for the other measurement, one result. */
export const OTHER_RUN: RunPayload = {
  ...RUN,
  device: "IE 900",
  meas_files: ["IE 900.txt"],
  results: [result(0, [peak(5000, -3)], 0.5, 0.3)],
  pick: 0,
  best: 0,
};

export const NO_MENU: UseMenu = {
  note: null,
  own: null,
  devices: [],
  other_devices: [],
  no_devices: false,
  update_on: [],
  update_others: [],
};
export const device = (key: string, name: string, place = "connected"): DeviceChoice => ({ key, name, place });
export const profile = (id: string, name: string, on: string[] = [], more: Partial<UpdateRow> = {}): UpdateRow => {
  const others = on.length - 1;
  const and = others > 0 ? ` and ${others} more device${others > 1 ? "s" : ""}` : "";
  const who = on.length ? `${on.join(" and ")} ${others ? "use" : "uses"} the new EQ immediately.` : "Not active on any device.";
  const current = "Current: 2 filters, pre-amp -3 dB.";
  return {
    id,
    name,
    text: name,
    place: on.length ? `active on ${on[0]}${and}` : "off",
    on_names: on,
    enabled: true,
    tip: `Updates this profile with this EQ. ${who} ${current}`,
    tip_cut: `Updates “${name}” with this EQ. ${who} ${current}`,
    ...more,
  };
};
/** A headset that plays, speakers, a TV that isn't connected, and three profiles. */
export const MENU: UseMenu = {
  ...NO_MENU,
  devices: [device("headset", "Headset (EarPods)", "active"), device("speakers", "Speakers (Realtek)")],
  other_devices: [device("tv", "TV (NVIDIA)", "not connected")],
  update_on: [profile("daily", "Daily", ["Headset (EarPods)"])],
  update_others: [profile("beta", "Beta"), profile("night", "Night")],
};

export class ResultStudio extends MethodStudio {
  /** The files in Saved EQs. */
  saved: string[] = [];
  notes: string[] = [];
  menu: UseMenu = MENU;
  lists: Record<string, Record<string, unknown>[]> = {};
  /** The profile that the EQ of this name is in (Use on device, Update), with what the next live write says. */
  applied: { id: string; pid: string } | null = null;
  live: string | null = null;
  /** The filters that the profile has from this page. */
  #inProfile = "";
  #undo = 0;

  constructor(...args: ConstructorParameters<typeof MethodStudio>) {
    super(...args);
    this.with({ "export.apo": true });
  }

  override state(): EqState {
    return { ...super.state(), defaults: META.defaults };
  }

  override numbers(filters: readonly EqFilter[], settings = this.settings): Numbers {
    const on = filters.filter((f) => f.enabled !== false);
    const numbers = super.numbers(on, settings);
    const { with_eq } = numbers;
    let rms: number | null = null;
    if (with_eq) {
      const { target } = this.curves(settings, null);
      const [from, to] = (settings.scoring as { band_hz: [number, number] }).band_hz;
      const off = F.flatMap((hz, i) => (hz >= from && hz <= to ? [(with_eq[i] - target[i]) ** 2] : []));
      rms = Math.sqrt(off.reduce((a, b) => a + b, 0) / off.length);
    }
    return {
      ...numbers,
      rms,
      ear: rms === null ? null : rms / 2,
      n: on.length,
      max_q: Math.max(0, ...on.map((f) => f.q)),
      max_boost: Math.max(0, ...on.map((f) => f.gain)),
    };
  }

  /** History's entry added (store::history): the same key takes the place of the one there. */
  add(entry: Record<string, unknown>) {
    const kept = { ...entry, when: 1_797_000_000 + this.history.length } as unknown as Entry;
    this.history = [kept, ...this.history.filter((e) => e.key !== kept.key)];
    return { entry: kept, keys: this.history.map((e) => String(e.key)) };
  }

  override handlersNow(app: Partial<AppState> = {}): Handlers {
    return {
      ...super.handlersNow(app),
      eq_edit: (a) => {
        const numbers = this.numbers((a.filters ?? []) as EqFilter[], a.settings);
        const mine = this.applied && a.id?.split("#")[0] === this.applied.id.split("#")[0];
        if (!mine) return { ...numbers, live: null };
        const first = this.live !== a.id;
        if (first && JSON.stringify(a.filters) === this.#inProfile) return { ...numbers, live: { say: null, undo: false } };
        this.live = a.id!;
        const say = "“Daily” updates live as you edit. Headset (EarPods) uses the new EQ immediately. Click Undo changes to restore the previous EQ.";
        return { ...numbers, live: { say: first ? say : null, undo: true } };
      },
      eq_export: (a) => {
        const file = `${a.name} - filters.txt`;
        if (this.saved.includes(file) && !a.replace) return { exists: [file] };
        this.saved = [...new Set([...this.saved, file])];
        const written = { apo: `C:\\Users\\you\\Documents\\AutoEQ Studio\\Saved EQs\\${file}` };
        return { written, preamp: a.preamp ?? 0, notes: this.notes };
      },
      eq_copy: (a) => ({
        apo: "Preamp: -5 dB",
        preamp: a.preamp ?? 0,
        history: a.entry ? this.add(a.entry) : null,
        history_error: null,
      }),
      eq_open_folder: null,
      hist_add: (a) => this.add(a.entry!),
      eq_use_menu: () => this.menu,
      eq_use_on_device: (a) => {
        this.applied = { id: a.shown!, pid: "new" };
        this.#inProfile = JSON.stringify(a.filters);
        this.live = null;
        return { words: `“${a.name}” is now active on Headset (EarPods).`, id: "new" };
      },
      eq_update_profile: (a) => {
        if (!(this.live === a.shown && this.applied?.pid === a.id)) this.live = null;
        this.applied = { id: a.shown!, pid: a.id };
        this.#inProfile = JSON.stringify(a.filters);
        return { words: "Updated “Daily”. Headset (EarPods) uses the new EQ immediately.", undo: ++this.#undo };
      },
      eq_restore_profile: "Restored previous EQ for “Daily”",
      eq_live_undo: () => {
        this.live = null;
        return { words: "Restored previous EQ for “Daily”", done: true };
      },
      listen_list: (a) => ({ eqs: this.lists[a.device!] ?? [], max: 12 }),
      listen_save: (a) => {
        this.lists[a.device!] = a.eqs!;
        return { eqs: a.eqs! };
      },
    };
  }
}
