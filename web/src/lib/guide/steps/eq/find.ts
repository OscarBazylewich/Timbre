// Find in the demos: the real window (screens\find\Window.svelte) in the Guide's frame, with a list of the Guide's own.
// It searches nothing and downloads nothing: your files of the model, then entries as the online databases have them.

import { flushSync } from "svelte";
import type { Choices } from "../../../api/types/Choices.gen";
import type { FindAnswer } from "../../../api/types/FindAnswer.gen";
import type { Filters } from "../../../api/types/Filters.gen";
import type { FoundRow } from "../../../api/types/FoundRow.gen";
import type { UnitConv } from "../../../api/types/UnitConv.gen";
import type { Line } from "../../../api/types/Line.gen";
import type { Values } from "../../../graph/scales";
import type { MakeEq } from "../../../../screens/eq/layout/eq.svelte";
import { deviceInUse, stem } from "../../../../screens/eq/layout/files";
import { Finder, type Kind } from "../../../../screens/find/find.svelte";
import Window from "../../../../screens/find/Window.svelte";
import { fill, named, type Demo, type ShownWindow } from "../../index";
import type { Show } from "./show";
import { demoOf, linesOf } from "./words";

const MODEL = "Truthear Gate";
const letters = (text: string) => text.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");

/** The model of your measurement: the first two words of its name. */
export function modelOf(eq: MakeEq): string {
  const name = (eq.curves?.name ?? "").replace(/\s*\([^)]*\)/g, " ").replace(/[_-]/g, " ");
  const words = name.split(/\s+/).filter(Boolean).slice(0, 2).join(" ");
  return words.length >= 3 ? words : MODEL;
}

interface Entry {
  row: FoundRow;
  rig: string;
  /** the rigs whose targets its database changes it for (⇄) */
  changed: readonly string[];
}

const NO_CHOICE = (words: string): Choices => ({ choices: [{ value: "", words }], chosen: 0 });
const count = (n: number) => `${n}`;

/** The window's state with these entries: what it is asked, it answers itself. */
class ShownFinder extends Finder {
  readonly #entries: readonly Entry[];
  readonly #rigs: Readonly<Record<string, string>>;
  readonly #targetRig: string;

  constructor(eq: MakeEq, kind: Kind, entries: readonly Entry[]) {
    super(() => {});
    this.kind = kind;
    this.features = eq.shell.app.features.shown;
    this.#entries = entries;
    this.#rigs = eq.state.rigs;
    this.#targetRig = kind === "measurement" ? (eq.curves?.rig.target_rig ?? "") : "";
    void this.ask();
  }

  get targetRig(): string {
    return this.#targetRig;
  }
  override setFilters(change: Partial<Filters>): void {
    this.filters = { ...this.filters, ...change };
    void this.ask();
  }
  override ask(): Promise<void> {
    this.answer = this.#answer();
    return Promise.resolve();
  }
  override use(): Promise<void> {
    return Promise.resolve();
  }

  #answer(): FindAnswer {
    const words = this.words.toLowerCase().split(/\s+/).filter(Boolean);
    const { rig } = this.filters;
    const fits = (e: Entry) => e.rig === this.#targetRig || e.changed.includes(this.#targetRig);
    const found = this.#entries.filter(({ row }) => words.every((w) => `${row.name} ${row.sub}`.toLowerCase().includes(w)));
    const kept = found.filter((e) => !rig || (rig === "fits" ? fits(e) : e.rig === rig));
    const of = (src: string) => kept.filter((e) => e.row.src === src);
    const part = (title: string, some: Entry[]): Line[] =>
      some.length
        ? [{ line: "heading", words: `${title}  ·  ${some.length}` }, ...some.map(({ row }): Line => ({ line: "row", row }))]
        : [];
    const rigs = [...new Set(found.map((e) => e.rig).filter(Boolean))];
    const choices = [
      { value: "", words: "All rigs" },
      ...(this.#targetRig
        ? [{ value: "fits", words: `Same rig as your target: ${this.#rigs[this.#targetRig]}, or changed for it (${found.filter(fits).length})` }]
        : []),
      ...rigs.map((r) => ({ value: r, words: `${this.#rigs[r]} (${found.filter((e) => e.rig === r).length})` })),
    ];
    const lines = [...part("In the app", of("app")), ...part("Online databases", of("db"))];
    return {
      lines: lines.length ? lines : [{ line: "note", words: "No results" }],
      tabs: [
        { tab: "all", count: count(kept.length), words: "All" },
        { tab: "app", count: count(of("app").length), words: "In the app" },
        { tab: "pc", count: "0", words: "This PC" },
        { tab: "db", count: count(of("db").length), words: "Online databases" },
      ],
      rig: { choices, chosen: Math.max(0, choices.findIndex((c) => c.value === rig)) },
      form: NO_CHOICE(this.kind === "target" ? "Made for all types" : "All types"),
      site: NO_CHOICE("All sources"),
      sure: false,
      dl: false,
      clear: rig !== "",
      status: "",
    };
  }
}

const PREVIEW = { words: "Preview", tip: "Show as a dotted line on the graph without selecting it" };

function own(eq: MakeEq, kind: Kind, name: string, names: string[], now: boolean): Entry {
  const { rigs } = eq.inputs;
  const guess = (rigs[names[0]] ?? "").endsWith("?");
  const rig = (rigs[names[0]] ?? "").replace("?", "");
  const known = eq.state.rigs[rig];
  const files = `${names.length} file${names.length === 1 ? "" : "s"}${now ? " · all selected" : ""}`;
  const sub = kind === "measurement" ? files : now ? "your target" : "saved";
  const [measured, unknown] = kind === "measurement" ? ["Measured on", "Measurement"] : ["Made for", "Target"];
  return {
    rig,
    changed: [],
    row: {
      key: `app:${name}`, src: "app", id: null, names, name, title: `${now ? "✓ " : ""}${name}`, sub, sub_tip: sub,
      tag: known ? { words: `${rig}${guess ? "?" : ""}`, tip: `${measured}: ${known}${guess ? ", likely" : ""}` } : { words: "rig ?", tip: `${unknown} rig unknown` },
      other: null, mark: null, preview: PREVIEW, use_on: true, more: `More actions for ${name}`,
      files_shown: kind === "measurement" ? false : null,
    },
  };
}

const without = (rig: string) => rig.split(" (")[0];
const place = (v: number) => v.toFixed(1);

function online(eq: MakeEq, kind: Kind, n: number, name: string, about: string, site: string, rig: string): Entry {
  // (the changes that a database makes itself for other rigs' targets, as Rust knows them)
  const convs: Readonly<Record<string, UnitConv[] | undefined>> = eq.state.unit_convs;
  const units = (kind === "measurement" && (convs[site] ?? convs[`${site}|${about}`])) || [];
  const names: Readonly<Record<string, string>> = eq.state.rigs;
  const change = units
    .map((u) => `Database rig compensation for ${without(names[u.from] ?? u.from)} targets: ~${place(u.error)} dB error vs. ` +
      `${place(u.before)} dB without (1–10 kHz, ${u.models} models)`)
    .join(" · ");
  const sub = `${about} · ${site}`;
  const how = `${kind === "measurement" ? "Measured on" : "Made for"}: ${names[rig] ?? rig}`;
  return {
    rig,
    changed: units.map((u) => u.from),
    row: {
      key: `db:guide${n}`, src: "db", id: null, names: [], name, title: name, sub, sub_tip: sub,
      tag: { words: change ? `${rig} ⇄` : rig, tip: change ? `${how}\n${change}` : how },
      other: null, mark: { mark: "download", tip: "Downloads when you click Use or Preview" }, preview: PREVIEW,
      use_on: true, more: null, files_shown: null,
    },
  };
}

/** The entries of a demo's list. The online ones are made up, in the databases' own way of writing. */
function entriesOf(eq: MakeEq, kind: Kind): Entry[] {
  const { inputs } = eq;
  if (kind === "target") {
    const mine = inputs.targets.map((n) => own(eq, kind, stem(n), [n], n === inputs.active_target));
    return [
      ...mine,
      online(eq, kind, 1, "Harman in-ear 2019", "in-ear", "AutoEq (GitHub)", "711"),
      online(eq, kind, 2, "Harman over-ear 2018", "over-ear", "AutoEq (GitHub)", "43AG"),
      online(eq, kind, 3, "Harman in-ear 2017", "in-ear", "AutoEq (GitHub)", "711"),
    ];
  }
  const now = deviceInUse(eq.devices)?.name;
  const mine = eq.devices.map((d) => own(eq, kind, d.name, d.files.map((f) => f.name), d.name === now));
  const model = modelOf(eq);
  const brand = model.split(" ")[0];
  const on = (n: number, about: string, site: string, rig: string) => online(eq, kind, n, model, about, site, rig);
  if (eq.curves?.rig.device === "headphone") {
    return [
      ...mine,
      on(1, "rtings · over-ear", "AutoEq (GitHub)", "5128"),
      on(2, brand, "Hangout.Audio headphones (Crinacle)", "43AG"),
      on(3, brand, "Earphones Archive headphones (5128)", "5128"),
    ];
  }
  return [
    ...mine,
    on(1, "Super Review · in-ear", "AutoEq (GitHub)", "711"),
    on(2, brand, "Super* Review IEMs", "711"),
    on(3, brand, "Hangout.Audio IEMs (Crinacle, 5128)", "5128"),
    on(4, brand, "Hangout.Audio IEMs (Crinacle, 711)", "711"),
  ];
}

const height = (most: number) => Math.min(most, Math.round(window.innerHeight * 0.75));

function open(show: Show, demo: Demo, kind: Kind): { finder: ShownFinder; win: ShownWindow } {
  const finder = new ShownFinder(show.eq, kind, entriesOf(show.eq, kind));
  const win = demo.window(Window, { shown: finder }, {
    title: `Find a ${kind}`,
    width: 760,
    height: height(560),
    near: () => named(`${kind}-find`),
  });
  return { finder, win };
}

async function type(demo: Demo, { finder, win }: ReturnType<typeof open>, words: string): Promise<void> {
  await demo.wait(300);
  const box = () => win.named("find-search");
  await demo.type(box, words, { keep: true, hold: 250 });
  finder.words = words;
  void finder.ask();
  flushSync();
  demo.untype(box);
  await demo.wait(500);
}

const useOf = (win: ShownWindow, row: FoundRow) => () => win.named(`find-use:${encodeURIComponent(row.key)}`);
const lineOf = (win: ShownWindow, row: FoundRow) => () => useOf(win, row)()?.closest<HTMLElement>(".f-row") ?? null;

/** A row pointed at and its Use clicked: the window closes and the list shows its name. The curve of a file of yours
 * is read; null for an online one, which would be downloaded. */
async function use(show: Show, demo: Demo, kind: Kind, shown: ReturnType<typeof open>, wanted: (row: FoundRow) => boolean) {
  const { finder, win } = shown;
  const rows = finder.rows.filter(wanted);
  const row = rows.find((r) => r.src === "app") ?? rows[0] ?? finder.rows[0];
  if (!row) {
    demo.close(win);
    return null;
  }
  finder.choose(row.key);
  flushSync();
  await demo.moveTo(() => lineOf(win, row)()?.querySelector(".f-name"), { x: 0.2 });
  await demo.wait(450);
  await demo.click(useOf(win, row), { hold: 250 });
  demo.close(win);
  const list = () => named(`${kind}-list`);
  demo.stageWords(list, row.name);
  demo.lightOnly(list);
  await demo.at(list);
  if (row.src !== "app") return null;
  const vals: Values | null = show.eq.curves && (await show.file(kind, row.names, row.name));
  return { name: row.name, vals };
}

/** "Select a target": Find for a target, one searched and chosen, its curve on the graph. */
export function findTarget(show: Show) {
  const title = "Select a target";
  const [typing, using] = linesOf(title, "find_target_demo");
  return async (demo: Demo): Promise<void> => {
    const { inputs } = show.eq;
    const shown = open(show, demo, "target");
    demo.say(typing);
    const mine = inputs.targets.filter((n) => n !== inputs.active_target);
    const harman = !mine.length || mine.some((n) => n.toLowerCase().includes("harman"));
    const words = harman ? "harman" : stem(mine[0]).replaceAll("_", " ").split(/\s+/).filter(Boolean).slice(0, 2).join(" ");
    await type(demo, shown, words.toLowerCase());
    demo.say(using);
    const now = letters(stem(inputs.active_target));
    const got = await use(show, demo, "target", shown, ({ name }) => !/\ball\b/i.test(name) && letters(name) !== now);
    if (got) await show.curve(demo, "target", got.vals, got.name, () => named("target-list"));
  };
}

/** "Select your IEM or headphone": the same for a measurement of your model. */
export function findMeasurement(show: Show) {
  const [typing, using] = linesOf("Select your IEM or headphone", "find_meas_demo");
  return async (demo: Demo): Promise<void> => {
    const model = modelOf(show.eq);
    const shown = open(show, demo, "measurement");
    demo.say(typing);
    await type(demo, shown, model.toLowerCase());
    demo.say(using);
    const got = await use(show, demo, "measurement", shown, ({ name }) => letters(name).startsWith(letters(model)));
    const meas = show.eq.curves?.meas ?? null;
    await show.curve(demo, "meas", got?.vals ?? meas, got?.name ?? model, () => named("measurement-list"));
  };
}

/** "Many results?": the tags of the rows, one rig only, a source by its name, and Sources. */
export function manyResults(show: Show) {
  const title = "Many results?";
  const words = demoOf(title, "many_results_demo");
  const [tag, change, only, sources, button] = linesOf(title, "many_results_demo");
  return async (demo: Demo): Promise<void> => {
    const { eq } = show;
    const shown = open(show, demo, "measurement");
    const { finder, win } = shown;
    await type(demo, shown, modelOf(eq).toLowerCase());
    const chip = (row: FoundRow | undefined) => () => (row && lineOf(win, row)()?.querySelector<HTMLElement>(".chip")) ?? null;
    const known = finder.rows.find((r) => r.tag.words !== "rig ?");
    if (known) {
      demo.say(tag);
      await demo.moveTo(chip(known));
      demo.ring(chip(known));
      await demo.note(known.tag.tip, chip(known), { hold: 2600 });
      demo.ring(null);
    }
    const changed = finder.rows.find((r) => r.tag.words.includes("⇄"));
    if (changed) {
      demo.say(change);
      await demo.moveTo(chip(changed));
      await demo.note(changed.tag.tip.split("\n").at(-1)!, chip(changed), { hold: 3000 });
    }
    demo.say(only);
    const rig = () => win.named("find-rig");
    await demo.click(rig, { x: 0.3 });
    finder.setFilters({ rig: finder.targetRig ? "fits" : "711" });
    flushSync();
    await demo.note(fill(words.notes![0], { tr: finder.targetRig }), rig, { hold: 2600 });

    const names = eq.state.database_sites.map((s) => s.name);
    const crin = names.some((n) => n.toLowerCase().includes("crin"));
    const search = fill(words.typed![0], {
      'any("crin" in n.lower() for n in names)': crin,
      names: names.length > 0,
      "names[-1][:4].lower()": (names.at(-1) ?? "").slice(0, 4).toLowerCase(),
    });
    const found = names.filter((n) => search && n.toLowerCase().includes(search)).slice(0, 6);
    if (found.length) {
      demo.say(sources);
      const site = () => win.named("find-source");
      await demo.click(site, { x: 0.3, hold: 0 });
      const list = demo.list(site, found, { long: true, search });
      list.mark(0);
      await demo.wait(2200);
      demo.close(list);
    }
    if (win.named("find-sources")) await demo.at(() => win.named("find-sources"), { hold: 1500, say: button });
  };
}
