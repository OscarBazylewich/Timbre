// Rust's switcher stood in for (rust\studio's devices.rs and profiles.rs), for the tests and the pictures of Devices
// and Profiles: a few devices and profiles, the answers built from them as Rust builds them, and the event `switcher`
// after each change, as Rust tells it. What the real one does is tested in Rust, and with the page in tests\e2e.

import type { Handlers } from "../../src/lib/api/mock";
import type { CheckLine } from "../../src/lib/api/types/CheckLine.gen";
import type { DeviceCard } from "../../src/lib/api/types/DeviceCard.gen";
import type { DevicesView } from "../../src/lib/api/types/DevicesView.gen";
import type { ProfileRow } from "../../src/lib/api/types/ProfileRow.gen";
import type { What } from "../../src/lib/api/types/What.gen";
import { emit } from "@tauri-apps/api/event";

export interface Device {
  key: string;
  label: string;
  nickname?: string;
  dot: "playing" | "connected" | "away";
  /** its EQ can't play */
  blocked?: boolean;
  /** Windows doesn't list it any more */
  gone?: boolean;
  apo?: boolean;
  profiles: string[];
  on?: string;
}

export interface Profile {
  id: string;
  name: string;
  line?: string;
  missing?: boolean;
  source?: string;
}

const PLACE = { playing: "Active", connected: "Connected", away: "Not connected" };
export const NO_APO =
  "Equalizer APO isn't installed on this device, so EQ won't apply. Enable it in APO Configurator, then restart Windows.";
export const GOOD: CheckLine = {
  words: "✓ APO is using “EarPods”",
  look: "good",
  answer: "APO is using “EarPods”: device section found and EQ file loaded",
};
export const BAD: CheckLine = {
  words: "“EarPods” is selected, but APO isn't loading it",
  look: "warn",
  answer: "“EarPods” is selected, but APO isn't loading it (config.txt doesn't include AutoEQ Studio)",
};

const byName = (a: { name: string }, b: { name: string }) => a.name.localeCompare(b.name, "en", { numeric: true });

export class Stand {
  devices: Device[] = [
    { key: "Headset|EarPods", label: "Headset (EarPods)", dot: "playing", apo: true, profiles: ["p1", "p2"], on: "p1" },
    { key: "Speakers|Realtek", label: "Speakers (Realtek(R) Audio)", dot: "connected", profiles: [] },
    { key: "Headphones|Buds", label: "Headphones (Buds)", dot: "away", apo: true, profiles: ["p3"], on: "p3" },
  ];
  profiles: Profile[] = [
    { id: "p1", name: "EarPods" },
    { id: "p2", name: "Samson" },
    { id: "p3", name: "Buds" },
    { id: "p4", name: "EQ 10" },
    { id: "p5", name: "EQ 2" },
  ];
  compare: string | null = null;
  offNote: string | null = null;
  hotkey = "Ctrl+Alt+E";
  onoff = "Ctrl+Alt+Space";
  configurator = true;
  /** What Equalizer APO's check answers. */
  check: () => CheckLine | Promise<CheckLine> = () => GOOD;

  profile(id: string): Profile | undefined {
    return this.profiles.find((p) => p.id === id);
  }
  device(key: string): Device | undefined {
    return this.devices.find((d) => d.key === key);
  }
  tell(what: What, key: string | null = null): Promise<void> {
    return emit("switcher", { what, playing_changed: null, key, error: null });
  }

  #eq(d: Device): string {
    if (this.compare === d.key) return "Compare: EQ off";
    if (d.on && d.blocked) return "EQ not playing";
    return d.on ? `EQ: ${this.profile(d.on)?.name}` : "EQ off";
  }
  #name = (d: Device) => d.nickname || d.label;
  #line = (p: Profile) => p.line ?? "5 filters, pre-amp -4.1 dB";

  view(key?: string): DevicesView {
    const list = [...this.devices].sort(
      (a, b) => Number(a.dot === "away") - Number(b.dot === "away") || byName({ name: this.#name(a) }, { name: this.#name(b) }),
    );
    const rows = list.map((d) => ({
      key: d.key,
      name: this.#name(d),
      state: PLACE[d.dot],
      eq: this.#eq(d),
      dot: d.on && d.blocked && this.compare !== d.key ? "blocked" : d.dot,
      tip: `${this.#name(d)}\n${PLACE[d.dot]} · ${this.#eq(d)}${d.nickname ? `\nWindows name: ${d.label}` : ""}`,
    }));
    const d = (key === undefined ? list.find((x) => x.dot === "playing") : this.device(key)) ?? list[0];
    return { rows, chosen: d?.key ?? null, card: d ? this.#card(d) : null };
  }

  #card(d: Device): DeviceCard {
    const comparing = this.compare === d.key;
    return {
      key: d.key,
      name: this.#name(d),
      state: `${PLACE[d.dot]}${d.gone ? " (not in Windows device list)" : ""}${d.nickname ? ` · Windows name: ${d.label}` : ""}`,
      label: d.label,
      nickname: d.nickname ?? null,
      no_apo: d.apo || d.gone ? null : NO_APO,
      configurator: this.configurator,
      off: !d.on,
      off_note: d.on ? null : this.offNote,
      profiles: d.profiles.flatMap((id) => {
        const p = this.profile(id);
        if (!p) return [];
        return [{ id, name: p.name, line: this.#line(p) + (p.missing ? "  (missing from APO folder)" : ""), on: d.on === id }];
      }),
      add: this.profiles.filter((p) => !d.profiles.includes(p.id)).sort(byName).map(({ id, name }) => ({ id, name })),
      comparing,
      check: !d.gone && !comparing,
      last_line: `Switch profiles in the tray menu${this.hotkey ? ` or with ${this.hotkey} while active.` : "."}${this.onoff ? ` ${this.onoff}: EQ off/on.` : ""}`,
    };
  }

  table(): ProfileRow[] {
    return [...this.profiles].sort(byName).map((p) => {
      const used = this.devices.filter((d) => d.profiles.includes(p.id)).map(this.#name);
      const source = p.source ?? `C:\\Users\\you\\Documents\\AutoEQ Studio\\Saved EQs\\${p.name}.txt`;
      return {
        id: p.id,
        name: p.name,
        eq: this.#line(p) + (p.missing ? "  (file missing)" : ""),
        used_by: used.join(", ") || "–",
        from: source.split("\\").at(-1) ?? "",
        from_path: source,
        delete_question: `Delete “${p.name}” and its file?${used.length ? `\n\nThis also removes it from ${used.join(", ")}.` : ""}`,
      };
    });
  }

  /** What the page asks, answered; each change is told after it, before its answer, as Rust does. */
  handlers(): Handlers {
    const add = async (a: { key: string; id: string; switch_on?: boolean; at?: number; name?: string }) => {
      const d = this.device(a.key);
      if (!this.profile(a.id)) return a.name ? `Can't undo: “${a.name}” was deleted from Profiles` : null;
      if (!d) return null;
      if (!d.profiles.includes(a.id)) d.profiles.splice(a.at ?? d.profiles.length, 0, a.id);
      if (a.switch_on || (a.at === undefined && !d.on && d.profiles.length === 1)) d.on = a.id;
      await this.tell("active", a.key);
      return null;
    };
    return {
      sw_devices: ({ key }) => this.view(key),
      sw_set_active: async ({ key, profile }) => {
        const d = this.device(key);
        if (!d) return false;
        d.on = profile;
        if (this.compare === key) this.compare = null;
        await this.tell("active", key);
        return true;
      },
      sw_rename_device: async ({ key, name }) => {
        const d = this.device(key);
        if (d) d.nickname = name.trim() || undefined;
        await this.tell("devices");
        return null;
      },
      sw_remove_device: async ({ key }) => {
        const d = this.device(key);
        if (!d) return { words: null, undo: null, refused: null };
        if (d.dot !== "away") return { words: null, undo: null, refused: "Disconnect this device before removing it" };
        const order = this.devices.map((x) => x.key);
        this.devices = this.devices.filter((x) => x !== d);
        await this.tell("devices");
        const words = `Removed “${this.#name(d)}” from Devices.${d.gone ? "" : " It will reappear when reconnected."}`;
        return { words, undo: { key, rec: { ...d }, order, hidden: !d.gone }, refused: null };
      },
      sw_restore_device: async ({ undo }) => {
        const d = undo?.rec as unknown as Device;
        if (this.device(d.key)) return `Can't undo: “${this.#name(d)}” was reconnected`;
        this.devices.splice(undo?.order.indexOf(d.key) ?? 0, 0, d);
        await this.tell("devices");
        return null;
      },
      sw_add_to_device: add as Handlers["sw_add_to_device"],
      sw_remove_from_device: async ({ key, id }) => {
        const d = this.device(key);
        const at = d?.profiles.indexOf(id) ?? -1;
        if (!d || at < 0) return null;
        const name = this.profile(id)?.name ?? "";
        const undo = { key, id, switch_on: d.on === id, at, last: false, name };
        d.profiles.splice(at, 1);
        if (d.on === id) d.on = undefined;
        await this.tell("active", key);
        return { words: `Removed “${name}” from ${this.#name(d)}`, undo };
      },
      sw_check: () => this.check(),
      sw_profiles: () => this.table(),
      sw_import_profiles: async ({ paths, device }) => {
        const ids: string[] = [];
        const refused: string[] = [];
        for (const path of paths) {
          const file = path.split("\\").at(-1) ?? "";
          if (file.startsWith("bad")) refused.push(`${file}: No Equalizer APO filters, pre-amp, or GraphicEQ found`);
          else {
            ids.push(`new-${file}`);
            this.profiles.push({ id: `new-${file}`, name: file.replace(".txt", ""), source: path });
          }
        }
        await this.tell("profiles");
        if (device) for (const [i, id] of ids.entries()) await add({ key: device, id, switch_on: i === 0 });
        return { ids, refused, words: refused.length ? refused.join("\n\n") : null };
      },
      sw_rename_profile: async ({ id, name }) => {
        const p = this.profile(id);
        if (!p || !name.trim()) return false;
        p.name = name.trim();
        await this.tell("profiles");
        return true;
      },
      sw_delete_profile: async ({ id }) => {
        this.profiles = this.profiles.filter((p) => p.id !== id);
        for (const d of this.devices) {
          d.profiles = d.profiles.filter((p) => p !== id);
          if (d.on === id) d.on = undefined;
        }
        await this.tell("profiles");
        return null;
      },
    };
  }
}
