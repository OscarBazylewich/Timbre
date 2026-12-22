// The demos that play on the page itself. What they show is laid over it (show.ts): no EQ of yours is edited, nothing
// is calculated, saved, played or put on a device.

import { call } from "../../../api";
import { fault } from "../../../api/faults";
import type { EqFilter } from "../../../api/types/EqFilter.gen";
import type { UseMenu } from "../../../api/types/UseMenu.gen";
import { across, eqTop } from "../../../graph/scales";
import { sortItems } from "../../../ui";
import { gainText, NEW_FILTER, rounded, typeOf } from "../../../../screens/eq/filters/values";
import { listenOf } from "../../../../screens/eq/listen/listen.svelte";
import { SOUNDS } from "../../../../screens/eq/listen/sound.svelte";
import { letter } from "../../../../screens/eq/listen/versions.svelte";
import { appChoices, appOf } from "../../../../screens/eq/method/apps";
import { sectionsOf, tagsOf } from "../../../../screens/eq/method/settings-form";
import { isNote, shows } from "../../../forms";
import { methodOf } from "../../../../screens/eq/method/way.svelte";
import { menuItems, menuWidth } from "../../../../screens/eq/result/use-menu";
import { counts } from "../../../../screens/eq/result/words";
import { runsOf } from "../../../../screens/eq/method/runs.svelte";
import { eqGraph, fill, named, type Action, type Demo, type MenuRow } from "../../index";
import type { Show } from "./show";
import { demoOf, linesOf, plain } from "./words";

export const one = (name: string) => () => named(name);
/** A tab of a row of them, by its place. */
export const tab = (name: string, i: number) => () => named(name)?.querySelectorAll<HTMLElement>("[role='tab']")[i];

// ---------------------------------------------------------------- 1 · Select

/** The target as made for its own rig, and changed for the measurement's. */
export function rigDemo(show: Show) {
  const title = "Measured on a different rig?";
  const [off, on] = linesOf(title, "rig_demo");
  const [name] = demoOf(title, "rig_demo").curves ?? [];
  return async (demo: Demo): Promise<void> => {
    const { eq } = show;
    const now = eq.curves;
    const convert = { ...(eq.setting("rig_convert") as object), enabled: false };
    // (seq 0, before the page's own first request, 1: Rust answers and goes on counting the EQ's error on the page's
    // curves, as with an answer that came late: ShownNow in rust\studio\src\eq.rs)
    const made = now && (await call("eq_curves", { settings: { ...eq.settings, rig_convert: convert }, seq: 0 }));
    if (!now || made?.target.length !== now.target.length) return demo.wait(400);
    const graph = eqGraph(eq);
    await demo.keepGraph(graph, one("rig-change"));
    const curve = demo.curve(graph, { vals: now.target, name: plain(name), colour: "var(--g-tgt)", width: 2.6, dash: "5 3" });
    demo.say(off);
    await demo.morph(curve, now.target, made.target, 1200);
    await demo.wait(1300);
    demo.say(on);
    await demo.morph(curve, made.target, now.target, 1200);
    await demo.wait(900);
  };
}

// ---------------------------------------------------------------- 2 · Settings

export function wayDemo(show: Show) {
  const { says } = demoOf("Automatic or manual", "way_demo");
  return async (demo: Demo): Promise<void> => {
    for (const [i, way] of (["hand", "auto"] as const).entries()) {
      demo.say(plain(says[0], { say: i }));
      await demo.click(tab("make-way", way === "auto" ? 0 : 1));
      show.stage(demo, { way });
      const last = one(way === "auto" ? "calculate" : "hand-start");
      demo.light(one(way === "auto" ? "settings-to-try" : "hand-source"), last);
      // (it can be under the panel's end)
      await demo.moveTo(last);
      await demo.wait(900);
    }
  };
}

/** The apps drawn down to one that isn't yours, its limits behind the ⓘ, and an “Other” entry. */
export function appDemo(show: Show) {
  const [names, limits, about, other, bands] = linesOf("Your EQ app", "app_demo");
  return async (demo: Demo): Promise<void> => {
    const { eq } = show;
    const choices = appChoices(eq.state.eq_apps);
    const at = (key: string | undefined) => choices.findIndex((c) => c.key === key);
    const mine = appOf(eq.state, eq.settings)?.key;
    const first = (keys: string[]) => keys.find((k) => k !== mine && at(k) >= 0);
    const [list, note] = [one("eq-app"), one("eq-app-about")];
    const words = choices.map((c) => c.words);
    const app = first(["poweramp", "wavelet", "apo", "peace"]);
    if (app) {
      demo.say(names);
      await demo.choose(list, words, at(mine), at(app));
      show.stage(demo, { app });
    }
    demo.light(note);
    await demo.at(note, { hold: 1700, say: limits });
    await demo.at(note, { hold: 1700, say: about });
    const graphic = first(["other_graphic_10", "other_graphic_15"]);
    if (!graphic) return;
    demo.say(other);
    await demo.choose(list, words, at(app ?? mine), at(graphic));
    show.stage(demo, { app: graphic });
    await demo.at(note, { hold: 1500, say: bands });
  };
}

/** The first number or list that the automatic settings fill and that shows (not the fit range). */
export function firstBox(show: Show): string | undefined {
  const { state: meta, settings } = show.eq;
  const form = { meta, settings, auto: null, hand: false };
  const tags = tagsOf(form);
  const boxes = sectionsOf(form)
    .flatMap((s) => s.rows)
    .flatMap((r) => (isNote(r) || !shows(r) ? [] : r.boxes))
    .filter(({ path, kind }) => /^(num|intlist|numlist)$/.test(kind) && !path.startsWith("scoring") && named(`box:${path}`));
  return (boxes.find(({ path }) => path in tags) ?? boxes[0])?.path;
}

export function valueDemo(show: Show) {
  const title = "Custom values";
  const [type, custom] = linesOf(title, "your_value_demo");
  const [key] = demoOf(title, "your_value_demo").keys ?? [];
  return async (demo: Demo): Promise<void> => {
    const path = firstBox(show);
    const box = path ? (named(`box:${path}`) as HTMLInputElement | null) : null;
    if (!path || !box) return demo.wait(300);
    demo.say(type);
    const now = box.value.trim() === "" ? NaN : Number(box.value);
    const next = Number.isNaN(now) ? "1-8" : String(now >= 10 ? Math.trunc(now * 1.5) : Math.trunc(now) + 2);
    await demo.type(box, next, { keep: true, hold: 300 });
    await demo.key(plain(key), 700);
    show.stage(demo, { custom: path });
    await demo.at(one(`box-tag:${path}`), { hold: 1400, say: custom });
  };
}

// ---------------------------------------------------------------- 3 · Calculate and check

export function runDemo(show: Show) {
  const title = "Calculate";
  const { lines = [], notes = [] } = demoOf(title, "run_demo");
  const [cancel, bar, graph] = linesOf(title, "run_demo");
  return async (demo: Demo): Promise<void> => {
    const { eq } = show;
    show.stage(demo, { job: { running: true, done: 0, total: 100, line: plain(lines[0]) } });
    demo.light(one("cancel"), one("progress"), one("progress-line"));
    await demo.wait(300);
    await demo.at(one("cancel"), { hold: 900, say: cancel });
    demo.say(bar);
    const n = eq.onPage.shown?.filters.length || (await show.example())?.eq.shown.filters.length || 6;
    await demo.tween(1800, (p) => {
      const line = plain(lines[1], { "max(1, round(n * p))": Math.max(1, Math.round(n * p)), n, "max(1, round(p * 4))": Math.max(1, Math.round(p * 4)) });
      show.now({ job: { running: true, done: Math.floor(p * 100), total: 100, line } });
    });
    if (!eq.curves) return;
    demo.say(graph);
    await demo.keepGraph(eqGraph(eq), one("calculate"));
    if (await show.withEq(demo)) await demo.note(plain(notes[0]), one("graph"), { hold: 1500, place: "inside" });
  };
}

export function manualDemo(show: Show) {
  const title = "Or make it manually";
  const [sources, pasted, file, empty, filter, result, close] = linesOf(title, "manual_demo");
  const notes = demoOf(title, "manual_demo").notes ?? [];
  return async (demo: Demo): Promise<void> => {
    const { eq } = show;
    const method = methodOf(eq);
    const choices = method?.sources ?? [];
    const words = choices.map((c) => c.words);
    const at = (key: string) => choices.findIndex((c) => c.key === key);
    let now = eq.onPage.shown && method ? method.seen.source : (method?.seen.source ?? "empty");
    const choose = async (source: string) => {
      await demo.choose(one("hand-source"), words, at(now), at(source));
      show.stage(demo, { source });
      now = source;
    };
    // (the card keeps its height, and the markers their places)
    show.stage(demo, { pasting: method?.seen.pasting ?? false });
    demo.say(sources);
    await choose("paste");
    await demo.at(one("hand-source-about"), { hold: 1700, say: pasted });
    await choose("file");
    await demo.at(one("hand-start"), { hold: 1500, say: file });
    await choose("empty");
    demo.say(empty);
    await demo.click(one("hand-add"));
    show.manual(demo);
    show.begin(demo)([NEW_FILTER]);
    await demo.at(one("filter-slider:1"), { hold: 1500, say: filter });
    await demo.at(one("result-title"), { x: 0.1, hold: 1500, say: result });
    await demo.at(one("hand-close"), { hold: 1500, say: close });
    await demo.note(plain(notes[1]), one("hand-close"), { hold: 1200 });
  };
}

export function graphDemo(show: Show) {
  const [line] = linesOf("Check it on the graph", "graph_demo");
  return async (demo: Demo): Promise<void> => {
    demo.say(line);
    await show.withEq(demo);
    await demo.wait(700);
  };
}

/** The values at a place on the graph, as the mouse there shows them. */
export const pointAt = (show: Show, part: number) => (demo: Demo) => {
  const [graph, plot] = [named("graph")!.getBoundingClientRect(), named("graph")!.querySelector(".plot")!.getBoundingClientRect()];
  const x = (graph.left + graph.width * part - plot.left) / plot.width;
  show.stage(demo, { hz: 20 * 1000 ** Math.min(1, Math.max(0, x)) });
  demo.light(one("graph-values"));
};

/** View or Y range drawn to a choice, and the graph so. */
export const viewDemo = (show: Show, box: string, views: { view?: string; y?: string }, items: readonly string[], to: number) =>
  async (demo: Demo): Promise<void> => {
    const now = named(box)?.textContent ? items.indexOf(shownWords(box)) : -1;
    await demo.choose(one(box), items, now, to);
    show.views(demo, views);
    demo.light(one("graph"));
    await demo.wait(1500);
  };
const shownWords = (box: string) => (named(box)?.querySelector(".t.shown") ?? named(box))?.textContent?.trim() ?? "";

export function countDemo(show: Show) {
  const [line] = linesOf("Your result", "result_demo");
  return async (demo: Demo): Promise<void> => {
    demo.say(line);
    const { run, result } = show.eq.guided?.run ?? runsOf(show.eq);
    const box = one("filter-count");
    if (!run || !result || !box()) return demo.wait(900);
    const choices = counts(run, result.id);
    const now = choices.findIndex((c) => c.key === String(result.id));
    if (choices.length < 2) return demo.at(box, { hold: 900 });
    await demo.choose(box, choices.map((c) => c.words), now, now > 0 ? now - 1 : 1);
  };
}

export function editDemo(show: Show) {
  const [gain, copy, hides, sliders, knobs] = linesOf("Edit the filters", "edit_demo");
  return async (demo: Demo): Promise<void> => {
    const [filter, ...rest] = show.eq.onPage.shown?.filters ?? [];
    if (!filter) return demo.wait(300);
    demo.say(gain);
    const put = show.begin(demo);
    const next = rounded(filter.gain + (filter.gain > 0 ? -2 : 2), 1);
    await demo.type(one("filter-gain:1"), gainText(next), { keep: true, hold: 200 });
    put([{ ...filter, gain: next }, ...rest]);
    const card = one("live-graph");
    // (it comes a frame after the page moved)
    await demo.wait(200);
    if (card()) {
      demo.light(card);
      demo.keepClear(card);
      await demo.at(card, { y: 0.4, hold: 1600, say: copy });
      await demo.at(one("live-graph-hide"), { hold: 1200, say: hides });
    } else await demo.wait(1200);
    demo.say(sliders);
    demo.light(one("filters-editor"));
    await demo.wait(1500);
    await demo.at(one("filter-freq-knob:1"), { hold: 1600, say: knobs });
  };
}

/** The first handle dragged: 0.3 decades up and 3 dB nearer to 0 dB (a small gain: 3 dB more). */
export function dragActions(show: Show): Action[] {
  const title = "Edit on the EQ graph";
  const [handles, drag, follows, wheel, add] = linesOf(title, "drag_actions");
  const { eq } = show;
  const graph = named("eq-graph");
  const plot = graph?.querySelector<HTMLElement>(".plot");
  const filters = eq.onPage.shown?.filters ?? [];
  const [filter, ...rest] = filters;
  if (!filter || !graph || !plot || !named("eq-graph")?.querySelector("[data-handle='1']")) return [{ at: one("eq-graph"), say: handles }];

  const up = typeOf(filter) === "PK" ? 1 : 2;
  const top = eqTop(eq.onPage.numbers?.eq ?? [], eq.tops);
  const from = { hz: filter.freq, db: filter.gain / up };
  const hz = Math.max(filter.freq, Math.min(filter.freq * 10 ** 0.3, 16000));
  const db = Math.max(-0.8 * top, Math.min(0.8 * top, from.db + (from.db < 1 ? 3 : -3)));
  const [whole, inner] = [graph.getBoundingClientRect(), plot.getBoundingClientRect()];
  const place = (p: { hz: number; db: number }) =>
    [
      (inner.left - whole.left + across(p.hz) * inner.width) / whole.width,
      (inner.top - whole.top + ((top - p.db) / (2 * top)) * inner.height) / whole.height,
    ] as const;

  let put: ((filters: readonly EqFilter[]) => void) | null = null;
  const at = (part: number): EqFilter => {
    const freq = from.hz * (hz / from.hz) ** part;
    return { ...filter, freq: rounded(freq, freq >= 100 ? 0 : 1), gain: rounded((from.db + (db - from.db) * part) * up, 1) };
  };
  const [label] = demoOf(title, "drag_actions").labels ?? [];
  return [
    {
      // (the scales stay while a handle is held)
      run: (demo) => {
        demo.undo(() => {
          put = null;
          eq.letGo();
        });
        put = show.begin(demo);
        eq.hold();
      },
    },
    {
      drag: one("eq-graph"),
      from: place(from),
      to: place({ hz, db }),
      ms: 1300,
      say: drag,
      set: (part) => put?.([at(part), ...rest]),
      label: (part) => {
        const f = at(part);
        return fill(label, { 'f["freq"] >= 1000': f.freq >= 1000, "f['freq'] / 1000": f.freq / 1000, "f['freq']": f.freq, "f['gain']": f.gain });
      },
    },
    { run: () => eq.letGo() },
    { at: one("filters-editor"), y: 0.15, say: follows },
    { at: one("eq-graph"), x: 0.9, y: 0.2, say: wheel },
    { at: one("eq-graph"), x: 0.12, y: 0.8, say: add },
  ];
}

const HEADPHONES: UseMenu["devices"] = [{ key: "", name: "Headphones", place: "active" }];

export function saveDemo(show: Show) {
  const title = "Save it, or use it on a device";
  const words = demoOf(title, "save_demo");
  const [type, files, saves, , update, device] = linesOf(title, "save_demo");
  const [saved, used] = (words.notes ?? []).map((n) => plain(n));

  /** The rows of the real menu, the devices first. */
  async function rows(): Promise<{ items: (MenuRow | null)[]; update: number }> {
    let menu: UseMenu | null = null;
    try {
      menu = await call("eq_use_menu", { left_out: [] });
    } catch (e) {
      fault("The Guide couldn't read Use on device's menu", e);
    }
    const devices = menu && !menu.note && menu.devices.length ? menu.devices.slice(0, 5) : HEADPHONES;
    const { width, done } = menuWidth();
    const drawn = menuItems(
      { note: null, own: null, devices, other_devices: menu?.other_devices ?? [], no_devices: false, update_on: [], update_others: [] },
      width,
      { use: () => {}, update: () => {} },
    );
    done();
    const items: (MenuRow | null)[] = drawn.map((it) => ("text" in it ? { text: it.text, end: "end" in it ? it.end : undefined, more: "items" in it && !!it.items } : null));
    if (!show.eq.shows("update_profile")) return { items, update: -1 };
    return { items: [...items, null, { text: "Update a profile", more: true }], update: items.length + 1 };
  }

  return async (demo: Demo): Promise<void> => {
    const [name, save, use] = [one("file-name"), one("save-filters"), one("use-on-device")];
    demo.say(type);
    await demo.type(name, plain(words.typed![0]), { keep: true, hold: 300 });
    await demo.at(save, { hold: 1100, say: files });
    demo.say(saves);
    await demo.click(save);
    await demo.note(saved, save, { hold: 1500 });
    demo.say(plain(words.says[3], { up: show.eq.shows("update_profile") }));
    await demo.click(use);
    const { items, update: at } = await rows();
    // (only its button lit, and the typed name gone: the card's only room can be over File name)
    demo.lightOnly(use);
    demo.untype(name);
    const menu = demo.menu(use, items);
    await demo.wait(500);
    if (at >= 0) {
      demo.say(update);
      await demo.row(menu, at, { hold: 900 });
    }
    demo.say(device);
    await demo.row(menu, 0, { click: true });
    demo.close(menu);
    await demo.note(used, use, { hold: 1500 });
  };
}

export function listenDemo(show: Show) {
  const [sounds, play, volume, version] = linesOf("Listen", "listen_demo");
  return async (demo: Demo): Promise<void> => {
    const { sound, versions } = listenOf(show.eq);
    const items = sortItems(SOUNDS);
    const at = (value: string) => items.findIndex((s) => s.value === value);
    demo.say(sounds);
    await demo.choose(one("listen-sound"), items.map((s) => s.text), at(sound.source), at("pink"));
    demo.say(play);
    await demo.click(one("listen-play"));
    show.stage(demo, { playing: true });
    await demo.wait(500);
    await demo.at(one("listen-volume"), { x: 0.3, hold: 900, say: volume });
    const [first, second] = versions.row;
    if (!second) return;
    demo.say(version);
    const { order, revealed, said } = versions.seen;
    for (const { key } of [second, first]) {
      await demo.click(one(`listen-version:${key}`));
      show.stage(demo, { versions: { order, revealed, said, active: key } });
      await demo.wait(600);
    }
  };
}

export function earDemo(show: Show) {
  const title = "Compare by ear";
  const [level, blind, best] = linesOf(title, "compare_ear_demo");
  const [note] = demoOf(title, "compare_ear_demo").notes ?? [];
  return async (demo: Demo): Promise<void> => {
    await demo.at(one("listen-same-level"), { hold: 900, say: level });
    const { versions } = listenOf(show.eq);
    const keys = versions.all.map((v) => v.key);
    if (keys.length < 2 || versions.order || !named("listen-blind")) return demo.wait(300);
    demo.say(blind);
    await demo.click(one("listen-blind"));
    // (the last first: an order that isn't the one before, and the same in each demo)
    const order = keys.toReversed();
    const [active] = order;
    show.stage(demo, { versions: { order, revealed: false, said: "", active } });
    await demo.wait(1100);
    demo.say(best);
    await demo.click(one("listen-blind-best"));
    const said = `You picked ${letter(0)} = ${versions.all.find((v) => v.key === active)!.label}`;
    show.stage(demo, { versions: { order, revealed: true, said, active } });
    await demo.wait(600);
    await demo.note(plain(note), () => named("listen")?.querySelector(".said"), { hold: 1600, place: "over" });
  };
}
