// Listen's bar and Your EQs to compare on Make an EQ's page, with Rust stood in for: the lists it keeps, a player that
// tells what it was asked and plays nothing, and its rules for the tone's boxes (eqset::forms). No sound card.

import { fireEvent } from "@testing-library/svelte";
import { emit } from "@tauri-apps/api/event";
import { tick } from "svelte";
import type { AppState } from "../../src/lib/api/types/AppState.gen";
import type { AudioArgs } from "../../src/lib/api/types/AudioArgs.gen";
import type { DeviceEq } from "../../src/lib/api/types/DeviceEq.gen";
import type { EqFilter } from "../../src/lib/api/types/EqFilter.gen";
import type { EqText } from "../../src/lib/api/types/EqText.gen";
import type { FormArgs } from "../../src/lib/api/types/FormArgs.gen";
import type { Levels } from "../../src/lib/api/types/Levels.gen";
import type { ListenArgs } from "../../src/lib/api/types/ListenArgs.gen";
import type { ListenChoices } from "../../src/lib/api/types/ListenChoices.gen";
import type { Handlers } from "../../src/lib/api/mock";
import { settled } from "../../src/lib/forms/turns";
import Bar from "../../src/screens/eq/listen/Bar.svelte";
import Compare from "../../src/screens/eq/listen/Compare.svelte";
import type { MakeEq } from "../../src/screens/eq/layout/eq.svelte";
import { listenOf } from "../../src/screens/eq/listen/listen.svelte";
import { recorded, type Kept } from "../../src/screens/eq/listen/pins";
import { FEATURES, FILTERS, openEq, Studio } from "../eq/fixture";
import { giveParts } from "../eq/parts";

export { FILTERS };
export const HD600 = "HD 600";

export const pin = (key: string, name: string, more: Partial<Kept> = {}): Kept => ({
  key,
  name,
  note: "pasted",
  filters: [{ type: "PK", freq: 1000 + key.charCodeAt(0) * 10, gain: 2, q: 1, enabled: true }],
  shown: true,
  color: 0,
  ...more,
});
export const NAMES = ["Crinacle's EQ", "oratory1990", "My warm one", "From the forum", "Bright", "Less bass", "2024", "KZ", "Flat"];
/** `n` EQs to compare, each with a colour in turn. */
export const pins = (n: number): Kept[] =>
  Array.from({ length: n }, (_, i) =>
    pin(String.fromCharCode(97 + i), NAMES[i % NAMES.length], {
      color: i,
      note: ["pasted", "from Crinacle's EQ for HD 600.txt", "error 0.11 dB"][i % 3],
      filters: Array.from({ length: 1 + ((i * 3) % 10) }, (_, k) => ({
        type: "PK",
        freq: 100 * (k + 1) + i,
        gain: (k % 3) - 1 + i / 4,
        q: 1,
        enabled: true,
      })),
    }),
  );

const within = (v: number, min: number, max: number) => Math.min(max, Math.max(min, v));

export class Player {
  /** The EQs to compare kept for each IEM or headphone. */
  lists: Record<string, Kept[]>;
  max = 12;
  device: DeviceEq | null = null;
  /** What it was asked, in order: ["play", args]. */
  asked: [string, AudioArgs][] = [];
  playing = false;
  /** The sound card's highest tone. */
  top = 20000;
  /** audio_play fails with this. */
  refuses: unknown = null;
  /** Texts and files with filters, by their text or path. */
  texts: Record<string, Partial<EqText>> = {};
  #now: AudioArgs = {};

  constructor(list: readonly Kept[] = []) {
    this.lists = { [HD600]: [...list] };
  }

  levels(args: AudioArgs): Levels {
    this.#now = { ...this.#now, ...args };
    const { versions = [], tone_hz = 632 } = this.#now;
    const levels = versions.map((v) => ({ key: v.key, db: -Math.max(0, ...v.filters.map((f) => f.gain)) || 0 }));
    return { levels, tone_hz: tone_hz ?? 632, tone_top: this.top };
  }

  /** What it was asked last of one kind. */
  last(what: string): AudioArgs | undefined {
    return this.asked.findLast(([w]) => w === what)?.[1];
  }
  count = (what: string) => this.asked.filter(([w]) => w === what).length;

  save({ device, eqs }: ListenArgs) {
    this.lists[device!] = (structuredClone(eqs) as unknown as Kept[]).map((p) => ({ ...p, name: recorded(p.name) }));
    return { eqs: structuredClone(this.lists[device!]) as never };
  }

  play(args: AudioArgs): Levels {
    this.asked.push(["play", args]);
    if (this.refuses) throw this.refuses;
    this.playing = true;
    return this.levels(args);
  }

  handlers(): Handlers {
    const form = ({ path, text, settings }: FormArgs) => {
      const tone = (settings as { tone: { from: number; to: number } }).tone;
      const words = text!.trim().replace(",", ".");
      const v = words && Number.isFinite(Number(words)) ? Number(words) : null;
      const [low, high] = path === "tone.from" ? [20, tone.to] : [tone.from, 20000];
      const past = v !== null && (v < 20 || v > 20000);
      const pair = v !== null && !past && (v < low || v > high);
      const part = v !== null && !past && !Number.isInteger(v);
      return { tone, v, past, part, pair, low, high, key: path!.slice(5) as "from" | "to", empty: !words };
    };
    return {
      listen_list: ({ device }) => ({ eqs: structuredClone(this.lists[device!] ?? []) as never, max: this.max }),
      listen_save: (a) => this.save(a),
      audio_play: (args) => this.play(args),
      audio_set: (args) => {
        this.asked.push(["set", args]);
        return this.levels(args);
      },
      audio_stop: () => {
        this.asked.push(["stop", {}]);
        this.playing = false;
        return null;
      },
      audio_open_file: ({ path }) => {
        const name = path!.split("\\").at(-1)!;
        const read = !name.endsWith(".m4a");
        const words = read ? `${name} (12 s, loops)` : `Couldn't read ${name}. Use an MP3, FLAC, WAV, or OGG file.`;
        return { name, words, read, seconds: read ? 12 : 0 } as never;
      },
      audio_device_eq: () => this.device,
      sw_set_active: () => {
        this.device = null;
        return null as never;
      },
      eq_read_filters: ({ text, path }) => {
        const found = this.texts[(path ?? text)!] ?? {};
        return { filters: [], preamp: null, left_out: [], format: "", ...found } as never;
      },
      form_typed: (a) => {
        // (the rules and words of rust\eqset\src\forms.rs)
        const { v, past, part, pair, low, high, key } = form(a);
        if (v === null) return { do: "bad", words: "Enter a number" };
        if (past) return { do: "bad", words: "Allowed: 20 to 20000 Hz" };
        if (part) return { do: "bad", words: "Integers only: 20 to 20000 Hz" };
        if (pair) return { do: "bad", words: key === "from" ? `Must be at most ${high} Hz` : `Must be at least ${low} Hz` };
        return { do: "use", value: v };
      },
      form_left: (a) => {
        const { v, past, part, empty, tone, key, low, high } = form(a);
        if (empty) return { value: null, show: String(tone[key]), say: null };
        if (!past && !part) return { value: null, show: null, say: null };
        const to = Math.round(within(v!, 20, 20000));
        if (to < low || to > high) return { value: null, show: null, say: null };
        return { value: to, show: String(to), say: `Adjusted to ${to} (allowed: 20 to 20000 Hz)` };
      },
    };
  }
}

export interface Open {
  list?: readonly Kept[];
  player?: Player;
  /** the EQ shown (null: none), and what is known of it */
  filters?: readonly EqFilter[] | null;
  card?: { n: number; mode: "best_fit" | "manual"; edited: boolean; engine?: string } | null;
  choices?: Partial<ListenChoices>;
  /** the features in sight, without these */
  hidden?: readonly string[];
  app?: Partial<AppState>;
  studio?: Studio;
  target?: HTMLElement;
  parts?: Parameters<typeof giveParts>[0];
}

/** What Make an EQ's page finds: Listen's parts, and Rust's side of them. */
export function prepare(standIn: (h: Handlers) => void, o: Open = {}) {
  giveParts({
    listen: async () => ({ default: Bar }),
    compare: async () => ({ default: Compare }),
    ...o.parts,
  });
  const player = o.player ?? new Player(o.list);
  const studio = o.studio ?? new Studio();
  const shown = FEATURES.filter((f) => !o.hidden?.includes(f));
  const ui = {
    graph: { view: "abs", y: "auto", channels: false, hidden: [] },
    ...(o.choices && { listen: { src: "music", vol: -24, lm: true, tone: 0.5, tone_from: 20, tone_to: 20000, ...o.choices } }),
  };
  const features: AppState["features"] = { mode: "custom", on: shown, defaults: true, shown };
  const app = { ui: ui as unknown as AppState["ui"], features, ...o.app };
  standIn({ ...studio.handlers(app), ...player.handlers() });
  return { player, studio };
}

/** The EQ shown, once the page is whole. */
export async function given(eq: MakeEq, o: Open = {}) {
  const listen = listenOf(eq);
  if (o.filters !== null) {
    if (o.card !== null) listen.card = () => o.card ?? { n: 1, mode: "best_fit", edited: false };
    eq.showEq({ id: "run:1:0", filters: o.filters ?? FILTERS });
  }
  await listen.compared.idle();
  await tick();
  return listen;
}

export async function openListen(standIn: (h: Handlers) => void, o: Open = {}) {
  const { player, studio } = prepare(standIn, o);
  const w = await openEq({ target: o.target });
  const listen = await given(w.eq, o);

  const bar = () => w.c.querySelector<HTMLElement>(".bar")!;
  return {
    ...w,
    get eq() {
      return w.eq;
    },
    studio,
    player,
    listen,
    bar,
    /** The versions' buttons: "1  EQ off", the one heard, and one by its number. */
    texts: () => [...bar().querySelectorAll("[role='radio']")].map((b) => b.textContent!.trim().replace(/\s+/g, " ")),
    version: (n: number) => bar().querySelectorAll<HTMLElement>("[role='radio']")[n - 1],
    active: () => bar().querySelector<HTMLElement>("[aria-checked='true']")?.dataset.version,
    /** The gray line under the title, and the title's tooltip. */
    note: () => bar().querySelector(".bar-title p")?.textContent ?? null,
    about: () => bar().querySelector("h2")!.getAttribute("aria-description") ?? "",
    /** The blind test's buttons in sight. */
    blind: () => [...bar().querySelectorAll(".blind button")].map((b) => b.textContent!.trim()),
    picked: () => bar().querySelector(".said")?.textContent ?? null,
    rows: () => [...w.c.querySelectorAll<HTMLElement>("[data-guide='compare-list'] .row")],
    list: () => listen.compared.list,
    async click(guide: string) {
      const el = w.guide(guide);
      if (!el) throw new Error(`no ${guide}`);
      el.focus();
      el.click();
      await done(listen);
    },
    async type(guide: string, text: string) {
      const el = w.guide<HTMLInputElement>(guide)!;
      el.focus();
      await fireEvent.input(el, { target: { value: text } });
      await done(listen);
    },
    async slide(guide: string, value: number) {
      const el = w.guide<HTMLInputElement>(guide)!;
      await fireEvent.input(el, { target: { value: String(value) } });
      await fireEvent.change(el);
      await done(listen);
    },
    async sound(source: "music" | "pink" | "white" | "sweep" | "tone" | "file") {
      listen.sound.setSource(source);
      await done(listen);
    },
    done: () => done(listen),
  };
}
export type Page = Awaited<ReturnType<typeof openListen>>;

/** Every answer of the stand-in is in, and the page shows it. */
export async function done(listen: ReturnType<typeof listenOf>): Promise<void> {
  await settled();
  await listen.sound.idle();
  await listen.compared.idle();
  await tick();
  await tick();
}

export const state = (playing: boolean) => emit("audio-state", { playing, error: null }).then(tick);
export const marker = (hz: number | null) => emit("audio-marker", { hz }).then(tick);
export const focused = () => (document.activeElement as HTMLElement | null)?.dataset.guide ?? null;
