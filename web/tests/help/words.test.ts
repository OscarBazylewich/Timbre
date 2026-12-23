// Help's words (src\lib\help\help-data.json) and the lookups made of them (src\lib\help\data.ts), against what
// 1.7.17's help_window.py made of the same words (fixtures\python-help.json) and against the checks of
// tests\ui\test_help.py, tests\eq_screen\test_help_tags.py and tests\tracer\test_trace_messages.py that read the
// words themselves (their names kept). The checks of controls on a screen are each screen's own.

import { parse, type AST } from "svelte/compiler";
import { expect, test } from "vitest";
import readmeMd from "../../../README.md?raw";
import readmeTxt from "../../../README.txt?raw";
import eqAppsText from "../../../rust/eqset/data/eq_apps.json?raw";
import { BY_ID, DATA, HELP, SECTIONS, entryFor, entryOfElement, helpKey, helpOf, type Body, type DemoWords, type GuideTable } from "../../src/lib/help/data";
import { named, OURS, PY } from "./fixture";

const flat = (body: Body) => body.flatMap((b) => (typeof b === "string" ? [b] : b));

/** What help_texts.py's WIKI held: the words of Help's pages (not the tooltip lines). */
const WIKI = { intro: DATA.intro, steps: DATA.steps, groups: DATA.terms, settings: DATA.settings, questions: DATA.questions };

/** Every string of the data, in any depth. */
function strings(v: unknown, out: string[] = []): string[] {
  if (typeof v === "string") out.push(v);
  else if (Array.isArray(v)) for (const x of v) strings(x, out);
  else if (v && typeof v === "object") for (const x of Object.values(v)) strings(x, out);
  return out;
}

const count = (text: string, part: string) => text.split(part).length - 1;

test("help: Help's words are all there, as inventory 4 counts them (GH-W01 to W07): 120 keys, 30 with a line, 83 with Related ids (118); 43 terms in 5 groups (95 links); 17 questions (31 links); 121 settings in 13 groups; 32 apps on 5 platforms; 181 entries, 19 groups, start and All settings, all different, and all 244 links open an entry", () => {
  const keys = Object.values(HELP);
  const terms = DATA.terms.flatMap((g) => g.terms);
  const settings = DATA.settings.flatMap((g) => g.items);
  const links = [...BY_ID.values()].flatMap((e) => e.see);
  const ids = ["start", "settings", ...SECTIONS.map((s) => s.id), ...BY_ID.keys()];
  expect({
    keys: [keys.length, keys.filter((h) => h.line).length, keys.filter((h) => h.see.length).length, keys.flatMap((h) => h.see).length],
    terms: [terms.length, DATA.terms.map((g) => g.terms.length), terms.flatMap((t) => t.see).length],
    questions: [DATA.questions.length, DATA.questions.flatMap((q) => q.see).length],
    settings: [settings.length, DATA.settings.length, DATA.settings.map((g) => g.items.length)],
    apps: DATA.load_eq.map((p) => [p.platform, p.apps.length]),
    ids: [BY_ID.size, SECTIONS.length, ids.length === new Set(ids).size],
    links: [links.length, links.every((s) => BY_ID.has(s))],
  }).toEqual({
    keys: [120, 30, 83, 118],
    terms: [43, [7, 8, 10, 9, 9], 95],
    questions: [17, 31],
    settings: [121, 13, [7, 15, 5, 10, 2, 16, 8, 11, 11, 2, 2, 17, 15]],
    apps: [["Windows", 8], ["macOS", 5], ["Linux", 3], ["Android", 9], ["Devices", 7]],
    ids: [181, 19, true],
    links: [244, true],
  });
});

test("help: the contents' groups, their entries and each entry's title and Related links are 1.7.17's, but for this app's own entries", () => {
  const theirs = [...BY_ID].filter(([id]) => !OURS.has(id));
  expect(theirs.length).toBe(BY_ID.size - OURS.size);
  expect(SECTIONS.map((s) => [s.title, s.id, s.entries.map((e) => e.id).filter((id) => !OURS.has(id))])).toEqual(PY.sections);
  expect(Object.fromEntries(theirs.map(([id, e]) => [id, { title: e.title, see: [...e.see] }]))).toEqual(PY.by_id);
});

test("help: Help and the Guides name a control without “…” after it; Help says where this app has it", () => {
  const { guide, ...pages } = DATA;
  expect(strings(pages).filter((s) => named(s) !== s)).toEqual([]);
  expect(strings(guide).filter((s) => /blue curve|EQ \(blue\)/.test(s))).toEqual([]);
});

test("help: the key of a control and the entry F1 opens for it are 1.7.17's, for every key and the variants a settings box asks with", () => {
  const keys = Object.keys(PY.help_key);
  expect(keys.length).toBeGreaterThan(700);
  expect(Object.fromEntries(keys.map((k) => [k, helpKey(k)]))).toEqual(PY.help_key);
  expect(Object.fromEntries(keys.map((k) => [k, entryFor(k)]))).toEqual(PY.entry_for);
});

test("help: a tagged control's tooltip line and its name for a screen reader are 1.7.17's tag() for every key", () => {
  const got = Object.fromEntries(Object.keys(PY.tags).map((k) => [k, [helpOf(k).line, helpOf(k).name]]));
  expect(got).toEqual(PY.tags);
});

test("help: its words name AutoEQ Studio's controls (an ⓘ only as the ⓘ after a label; no top bar, presets or browser of AutoEQ Local's page)", () => {
  const words = JSON.stringify(WIKI);
  // ("Match loudness" only as the names of Settings' two tick boxes: AutoEQ Local's Listen called its Same level so)
  const gone = ["(top bar)", "AutoEQ Local", "Settings › Sources", "Settings › App", "Adjust next to", '"id":"presets"'].filter((w) =>
    words.includes(w),
  );
  if (count(words, "Match loudness") !== count(words, "Match loudness when EQ is off") + count(words, "Match loudness of a device's profiles")) {
    gone.push("Match loudness");
  }
  // (an ⓘ is AutoEQ Studio's own control after a label; Help names it only so, never as the ⓘ of AutoEQ Local's page)
  if (count(words, "ⓘ") !== (words.match(/[Tt]he ⓘ after the label /g) ?? []).length) gone.push("ⓘ");
  expect(gone).toEqual([]);
});

test("help: every “See also” opens an entry, and every control tagged for F1 has a help text", () => {
  const missing = [...BY_ID.values()].flatMap((e) => e.see.filter((s) => !BY_ID.has(s)).map((s) => [e.id, s]));
  // (the keys 1.7.17's screens tagged, and every data-help key written in the page's own files so far)
  const sources = import.meta.glob<string>("../../src/**/*.svelte", { query: "?raw", import: "default", eager: true });
  const written = Object.values(sources).flatMap((s) => [...s.matchAll(/data-help="([^"{}]+)"/g)].map((m) => m[1]));
  const keys = new Set([...PY.tagged, ...written]);
  const unknown = [...keys].filter((k) => !helpKey(k) || !entryFor(k)).sort();
  expect({ missing, unknown, enough: keys.size >= 10 }).toEqual({ missing: [], unknown: [], enough: true });
});

test("help: F1 on a control opens its setting's entry (a “to” box: its “from” box's); its tooltip is the line of the setting, with no “F1 opens Help.”", () => {
  const box = document.createElement("input");
  box.setAttribute("data-help", "scoring.band_hz.1");
  const { line } = helpOf("scoring.band_hz.1");
  expect([entryOfElement(box), line, line.includes("F1 opens Help."), line.includes("\n")]).toEqual([
    "set-scoring-band-hz",
    "The error is measured only in this range",
    false,
    false,
  ]);
});

test("help: F1 on a control whose line is removed still opens its setting's entry; the control has no tooltip", () => {
  const cell = document.createElement("div");
  cell.setAttribute("data-help", "best_fit.filter_counts.1");
  const part = cell.appendChild(document.createElement("span"));
  expect([entryOfElement(part), helpOf("best_fit.filter_counts.1").line]).toEqual(["set-best-fit-filter-counts", ""]);
});

test("help: Rig tags says what Find… shows: every tag the same plain chip, its words saying how sure (“5128”, “711?”, “rig ?”, “mixed”, “5128 ⇄”), no dashed outline or blue", () => {
  const words = flat(BY_ID.get("rig-tags")?.body ?? []).join(" ");
  const odd = ["dashed", "outline", "blue"].filter((w) => words.toLowerCase().includes(w));
  const tags = ["5128", "711?", "rig ?", "mixed", "5128 ⇄"].filter((t) => !words.includes(`“${t}”`));
  expect({ odd, tags }).toEqual({ odd: [], tags: [] });
});

test("help: Frequency response says that the EQ changes the sound, not the measurement; Known rig names the three kinds of item that it hides", () => {
  const fr = flat(BY_ID.get("frequency-response")?.body ?? []).join(" ");
  const sure = flat(BY_ID.get("set-pk-f-sure")?.body ?? []).join(" ");
  expect([
    fr.includes("changes the sound of your IEM or headphone"),
    fr.includes("changes the measurement"),
    ["unknown rig", "guessed rig", "mixed rigs"].every((w) => sure.includes(w)),
  ]).toEqual([true, false, true]);
});

test("help: the sentences that a correction wrote are whole", () => {
  const texts = strings(WIKI);
  const wanted = [
    "When you click the row, the app updates the profile immediately. The message has Undo for 20 seconds " +
      "(Ctrl+Z does the same). After Undo, the profile has its previous EQ again. Undo is not possible after you " +
      "delete the profile, or after its file changes again.",
    "A calculation in progress continues when you start a manual EQ: its progress and Cancel stay in the card. " +
      "When it ends, the manual EQ stays in Your result. The calculated EQ is in “EQs that you made”.",
    "If the app cannot trace the image automatically, the tracer opens on the tab where your input is necessary.",
    "Add a database: one from the list of squig.link, or a page of the same type. A database that you added " +
      "stays in the list when disabled",
    "The app downloads an online curve when you use it or show a preview of it. Some databases do not let the " +
      "app download their files.",
    "It sorts them for your target and gives the causes (rig, consensus, bass, averaging, data). It can also " +
      "calculate the average of more than one measurement from one rig.",
    "Select it as Your EQ app. For Equalizer APO, click Use on device. For other apps, Save filters writes the file to your Saved EQs folder",
    "Add as measurement saves the curve and does not change it.",
    "Add as target saves the selected curve as a target and does not change it.",
    // (the tracer keeps its result while no curve from the picture is added, the target line too: "the curve")
    "You can paste the same image again before you add a curve from it. Then the tracer keeps the result and " +
      "your changes.",
  ];
  expect(wanted.filter((w) => !texts.some((t) => t.includes(w)))).toEqual([]);
});

// ---------------------------------------------------------------- tests\eq_screen\test_help_tags.py's words

// The keys of HELP whose line is empty on purpose: the owner removed the tooltip of their controls. This is the one
// list of them (tests\eq_screen\test_help_tags.py's NO_TOOLTIP): a key whose tooltip is removed later is added here,
// and a line that becomes empty by accident fails the check below.
const NO_TOOLTIP = new Set([
  "#opt-view", "#target-save", "#make-way", "#by-hand", "#hand-start", "#use-device", "#use-update", "#hand-paste",
  "sa", "best_fit.filter_counts", "best_fit.freq_range", "best_fit.gain_min", "best_fit.gain_max", "best_fit.q_min",
  "best_fit.q_max", "scoring.pick", "res.error", "res.preamp", "res.maxq", "res.boost", "fcounts", "export.apo",
  "export.graphic", "export.poweramp", "export.uapp", "export.soundsource", "export.voicemeeter", "export.rockbox",
  "export.convolution", "site.sample_rate", "performance.cores", "#snd-src", "#tone-from", "#snd-vol", "#snd-lm",
  "#snd-blind", "snd_list", "#pk-src", "#pk-anykind", "pk_filters", "#pw-paste", "#cmp-rig", "library.folders",
  "databases", "#tr-auto-on", "#tr-d1", "#tr-d2", "#tr-f1", "#tr-f2", "#tr-ppo", "#tr-fmin", "#tr-name",
  "#dev-check", "#dev-rename", "#dev-eq-rename", "#prof-edit", "#dev-remove", "#sliders", "slot:target",
  "slot:measurement", "target_adjust.bass_gain", "target_adjust.bass_freq", "target_adjust.bass_q",
  "target_adjust.halftilt_freq", "target_adjust.ear_gain", "target_adjust.ear_freq", "target_adjust.ear_q",
  "target_adjust.treble_gain", "target_adjust.treble_freq", "target_adjust.treble_q", "target_adjust.air_freq",
  "target_adjust.air_q", "best_fit.low_shelf", "best_fit.bands.freqs", "best_fit.bands.q", "best_fit.bands.gain_min",
  "best_fit.bands.gain_max", "x_name", "#opt-y", "#pk-f-dl", "#hist-this", "history.keep", "history.eqd_before",
  "#files-folder", "#onoff-matched", "#profiles-matched", "#tr-snap", "#tr-dashed", "#tr-shows", "#tr-target-line",
]);

test("help: the keys with an empty line are the listed ones, and each still has its entry in Help", () => {
  const empty = Object.keys(HELP).filter((k) => !HELP[k].line);
  const differ = [...new Set([...empty, ...NO_TOOLTIP])].filter((k) => empty.includes(k) !== NO_TOOLTIP.has(k)).sort();
  const without = [...NO_TOOLTIP].filter((k) => !entryFor(k));
  expect({ differ, without }).toEqual({ differ: [], without: [] });
});

// The entries that explain several controls, titled by the part of the window that holds them.
const OF_A_PART = new Set([
  "#sliders", "#hand-paste", "#by-hand", "#pk-src", "#files-folder", "#backup", "#tr-auto-on", "#live-graph",
]);

/** The controls of the page's files that have a Help key and words of their own written there: [the kind of control,
 * its key, its words (a button's own, a tick box's text, a list's or a box's name)]. */
function taggedControls(): [string, string, string][] {
  const sources = import.meta.glob<string>("../../src/**/*.svelte", { query: "?raw", import: "default", eager: true });
  const out: [string, string, string][] = [];
  const attr = (el: AST.Component | AST.RegularElement, name: string) => {
    const a = el.attributes.find((x): x is AST.Attribute => x.type === "Attribute" && x.name === name);
    const [part, more] = Array.isArray(a?.value) ? a.value : [];
    return part?.type === "Text" && !more ? part.data : undefined;
  };
  const look = (node: unknown): void => {
    if (Array.isArray(node)) node.forEach(look);
    if (!node || typeof node !== "object" || Array.isArray(node)) return;
    const el = node as AST.Component | AST.RegularElement;
    if (el.type === "Component" || el.type === "RegularElement") {
      const key = attr(el, "data-help");
      const text = el.fragment.nodes.map((n) => (n.type === "Text" ? n.data : "")).join("").trim();
      const words = text || attr(el, "text") || attr(el, "name") || attr(el, "aria-label");
      if (key && words) out.push([el.name, key, words]);
    }
    Object.values(node).forEach(look);
  };
  for (const source of Object.values(sources).filter((s) => s.includes("data-help="))) look(parse(source, { modern: true }).fragment);
  return out;
}
const TAGGED = taggedControls();

test("help: each button on Make an EQ that F1 explains has its entry in Help named as the button reads (an entry kept a symbol the button no longer had)", () => {
  // (and every other control with a Help key: the tick boxes, the lists, the boxes and the result's numbers)
  const controls = TAGGED.filter(([, key]) => !OF_A_PART.has(key));
  const titles = controls.map(([, key, words]) => [words, BY_ID.get(entryFor(key) ?? "")?.title ?? ""]);
  // (the tick box "Offline: use only the data on this PC" is Offline's)
  const same = ([words, title]: string[]) => title.startsWith(words) || words.startsWith(`${title}: `);
  const kinds = (name: string) => controls.filter(([kind]) => kind === name).length;
  expect({ wrong: titles.filter((t) => !same(t)), enough: [kinds("Button") >= 10, kinds("Check") >= 15, controls.length >= 45] }).toEqual({
    wrong: [],
    enough: [true, true, true],
  });
});

test("help: the entry of Other measurements' rig list has the name of the control (“Rig of your target”)", () => {
  const control = TAGGED.filter(([, key]) => key === "#cmp-rig");
  expect([control, BY_ID.get("set-cmp-rig")?.title]).toEqual([[["Select", "#cmp-rig", "Rig of your target"]], "Rig of your target"]);
});

test("help: Update a profile keeps the links of its entry", () => {
  expect(HELP["#use-update"]).toEqual({ line: "", see: ["set-use-device", "set-prof-edit"] });
});

test("help: Use on device has its own Help entry, which links to Update a profile, and no tooltip", () => {
  // (the button's tag is #use-device: its tooltip comes from Help's line, which is empty)
  const entry = entryFor("#use-device");
  const e = BY_ID.get(entry ?? "");
  expect([entry, helpOf("#use-device").line, e?.title, e?.see]).toEqual([
    "set-use-device",
    "",
    "Use on device (Make an EQ)",
    ["set-use-update"],
  ]);
});

/** The words of a Guide step: its text and alt text in every form, and what its demo says. */
function guideWords(v: unknown): string {
  return strings(v).join(" ");
}

/** The words a Guide step's demo shows of one kind, its own and those of the functions it uses (or of one of
 * guide_demos.py's functions, by name), as one text: the code between the words left out. */
function shownText(where: string, kind: keyof DemoWords): string {
  const plain = (v: unknown): string[] =>
    typeof v === "string"
      ? [v]
      : Array.isArray(v)
        ? v.flatMap(plain)
        : v && typeof v === "object"
          ? Object.entries(v).flatMap(([k, x]) => (k === "code" || k === "if" ? [] : plain(x)))
          : [];
  const step = [...DATA.guide.eq, ...DATA.guide.tracer].find((s) => s.title === where);
  const parts: DemoWords[] = step ? [step, ...Object.values(step.demo_words)] : [DATA.guide.demo_words[where] ?? {}];
  return parts.flatMap((p) => plain(p[kind])).join("\n");
}

test("help: the Guide's words are all here, as TS-D18 asks: besides what each demo says, its notes, the words it types, the lines it writes, its curves' names, its menus' rows, a drag's words, and a step's own buttons", () => {
  const want: [string, keyof DemoWords, string][] = [
    ["Many results?", "notes", "The list shows only the measurements on the same rig as your target, or changed for it."],
    ["Many results?", "notes", "The list shows only the measurements on that rig. Type, Source, “Known rig” and “Available to download” make the list shorter."],
    // (typed through a name the demo gives its words first: q = "harman" …, word = "crin" …)
    ["Select a target", "typed", "harman"],
    ["Many results?", "typed", "crin"],
    ["Calculate", "notes", "With the EQ: near the target"],
    ["Calculate", "lines", "In progress…"],
    ["Calculate", "lines", "Best fit (adding filters): "],
    ["Calculate", "curves", "With the EQ (demo)"],
    ["Save it, or use it on a device", "notes", "The app saves “New EQ”. (Demo: the app did not save a file.)"],
    ["Save it, or use it on a device", "notes", "It is the EQ of the device, and it is on. (Demo: the device did not change.)"],
    ["Save it, or use it on a device", "typed", "New EQ"],
    ["Save it, or use it on a device", "menus", "Other devices ▸"],
    ["Or make it manually", "notes", "(Demo: your work does not change.)"],
    ["Compare by ear", "notes", "The names show, with the version that you picked. Try again mixes them again."],
    ["Automatic or manual", "says", "Manual: Start from, then Start"],
    ["Edit on the EQ graph", "labels", " kHz · "],
    ["show_on_graph", "notes", ": on the graph"],
    ["adjust_demo", "says", "Tilt −0.5 dB/oct: more bass and less treble (around 1 kHz)"],
    ["start_trace", "lines", "Sample graph"],
  ];
  const help = DATA.guide.eq.find((s) => s.title === "Help, and the end of the Guide");
  expect({
    missing: want.filter(([where, kind, words]) => !shownText(where, kind).includes(words)),
    buttons: help?.buttons,
    adjust: (DATA.guide.named?.demos?.ADJ as GuideTable[][] | undefined)?.map((row) => row[1]),
  }).toEqual({ missing: [], buttons: ["Open Help"], adjust: ["-0.5", "4", "-1.5"] });
});

test("help: Update a profile has no short help, and the Guide does not say that all its devices use the new EQ", () => {
  const guide = guideWords(DATA.guide);
  expect([HELP["#use-update"].line, guide.includes("have it on use the new")]).toEqual(["", false]);
});

test("help: the long help of Update a profile gives each condition first, and says “immediately” only with it", () => {
  const body = DATA.settings.flatMap((g) => g.items).find((e) => e.key === "#use-update")?.body ?? [];
  const items = (body.find((p) => typeof p !== "string") ?? []) as readonly string[];
  const late = items.join(" ").split(". ").filter((s) => s.includes("immediately"));
  // (each item by the facts that were corrected, not word for word: the owner did not decide these words)
  const facts = [
    ["Equalizer APO does not use AutoEQ Studio", "no device uses the new EQ immediately", "Add AutoEQ Studio to APO"],
    ["EQ off to compare, it does not change", "When its EQ is on again", "the new EQ"],
    ["not connected", "the new EQ when you connect it"],
    ["Equalizer APO is not installed", "does not use the EQ", "Devices"],
    ["In all other conditions, a connected device uses the new EQ immediately"],
  ];
  const missing = facts.map((want, i) => want.filter((p) => !(items[i] ?? "").includes(p)));
  expect({
    count: items.length,
    missing: missing.flat(),
    late: late.filter((s) => !s.startsWith("If ") && !s.startsWith("In all other conditions, ")),
  }).toEqual({ count: facts.length, missing: [], late: [] });
});

test("help: the long help of Update a profile tells the rule of the message (a maximum of 3 names for each group)", () => {
  const body = DATA.settings.flatMap((g) => g.items).find((e) => e.key === "#use-update")?.body ?? [];
  const text = body.filter((p) => typeof p === "string").join(" ");
  expect([
    text.includes(
      "The message after the update shows each group of devices with a maximum of 3 names, and the number of other devices.",
    ),
    text.includes("first device of each group"),
  ]).toEqual([true, false]);
});

test("help: each Help text about the limits of Your EQ app names the ⓘ after the label Your EQ app, not a line below it, and no Help text says that the ⓘ tells how to load the EQ", () => {
  // (the ⓘ itself is Make an EQ's, checked with its screen: here, what Help's entries say of it)
  const entries = [...BY_ID.values()].map((e) => JSON.stringify(e));
  const words = entries.filter((w) => w.includes("after the label Your EQ app"));
  expect({
    count: words.length,
    each: words.every((w) => w.includes("The ⓘ after the label Your EQ app tells") && w.includes("its limits") && !w.includes("line below")),
    load: entries.filter((w) => w.includes("how to load the EQ")),
  }).toEqual({ count: 2, each: true, load: [] });
});

interface EqApps {
  platforms: string[];
  apps: Record<string, { name: string; platforms: string[] }>;
}

test("help: each app of the Your EQ app list has steps to load the EQ, by its name as the list shows it, in the list of its first platform (the platforms in the order of the app's list)", () => {
  const eqApps: EqApps = JSON.parse(eqAppsText);
  const listed = Object.fromEntries(DATA.load_eq.flatMap((p) => p.apps.map(([k, n]) => [k, [n, p.platform]])));
  const real = Object.fromEntries(Object.entries(eqApps.apps).map(([k, a]) => [k, [a.name, a.platforms[0]]]));
  const order = DATA.load_eq.map((p) => p.platform);
  // (each app's steps are a line of the entry: "<name>: <steps>", one sentence or more)
  const lines = flat(BY_ID.get("load-eq")?.body ?? []);
  const steps = DATA.load_eq.flatMap((p) => p.apps.map(([, n]) => lines.find((l) => l.startsWith(`${n}: `))?.slice(n.length + 2) ?? ""));
  expect({
    listed,
    count: DATA.load_eq.reduce((n, p) => n + p.apps.length, 0),
    order,
    stepsOk: steps.every((s) => s.trim() === s && s.endsWith(".") && s.length > 20),
  }).toEqual({ listed: real, count: Object.keys(real).length, order: eqApps.platforms.filter((p) => order.includes(p)), stepsOk: true });
});

test("help: the entry “Load the EQ in your EQ app” has one line for each app (its name, then its steps), the question “How do you put the EQ into your app?” opens it as its first link, and the entry refers to Saved file formats for the files", () => {
  const entry = BY_ID.get("load-eq");
  const bullets = (entry?.body ?? []).filter((b) => typeof b !== "string").flat();
  const names = DATA.load_eq.flatMap((p) => p.apps.map(([, n]) => n));
  // (each platform's paragraph, then its apps' lines in the list's order)
  const byPlatform = DATA.load_eq.map((p) => {
    const at = (entry?.body ?? []).indexOf(`${p.platform}:`);
    const list = (entry?.body ?? [])[at + 1];
    return at >= 0 && Array.isArray(list) && list.length === p.apps.length && list.every((l, i) => l.startsWith(`${p.apps[i][1]}: `));
  });
  expect({
    title: entry?.title,
    lines: bullets.length,
    eachApp: names.every((n) => bullets.filter((l) => l.startsWith(`${n}: `)).length === 1),
    byPlatform: byPlatform.every(Boolean),
    first: BY_ID.get("q-load")?.see[0],
    formats: entry?.see.includes("file-formats"),
    f1: JSON.stringify(entry).includes("F1"),
  }).toEqual({ title: "Load the EQ in your EQ app", lines: names.length, eachApp: true, byPlatform: true, first: "load-eq", formats: true, f1: false });
});

// ---------------------------------------------------------------- tests\tracer\test_trace_messages.py's Help half

test("tracer: a value you set stops being yours with a new picture, and Help and the Guide say so", () => {
  // (that a value stops being yours is rust\tracer's check "tracer: a value you set stops being yours with a new
  // picture" (tests\save.rs); here what Help and the Guide's tracer steps say of it)
  const body = DATA.settings.flatMap((g) => g.items).find((e) => e.key === "#tr-auto-on")?.body[0] as string;
  const guide = guideWords(DATA.guide.tracer);
  expect([body.includes("until you click ↺ or open a new image"), body.includes("next image"), guide.includes("until you click ↺ or open a new image")]).toEqual([
    true,
    false,
    true,
  ]);
});

// ---------------------------------------------------------------- no text names F1

test("help: no text names the F1 key (every page of Help's window, README.md, README.txt)", () => {
  // (every page's words are the data's: help-data.json's every string, the Guide's too, and the page's own words
  // in src\lib\help and src\screens\help)
  const own = import.meta.glob<string>(["../../src/lib/help/*.svelte", "../../src/screens/help/*.svelte"], {
    query: "?raw",
    import: "default",
    eager: true,
  });
  const markup = Object.entries(own).map(([f, s]) => [f, s.replace(/<script[\s\S]*?<\/script>|<style[\s\S]*?<\/style>|<!--[\s\S]*?-->/g, "")]);
  const found = [
    ...strings(DATA).filter((s) => /\bF1\b/.test(s)),
    ...markup.filter(([, s]) => /\bF1\b/.test(s)).map(([f]) => f),
    ...[
      ["README.md", readmeMd],
      ["README.txt", readmeTxt],
    ].flatMap(([name, text]) =>
      text
        .split(/\r?\n/)
        .map((l, i) => [l, i + 1] as const)
        .filter(([l]) => /\bF1\b/.test(l))
        .map(([, i]) => `${name}:${i}`),
    ),
  ];
  expect(found).toEqual([]);
});

test("readme: README.txt has the facts of the On tick box, the message of Update, a graph from a website and Remove; its lines have 120 characters at most, with LF", () => {
  const flatText = readmeTxt.split(/\s+/).join(" ");
  const facts = [
    "the On tick box under a slider disables a filter",
    "(a maximum of 3 names for each group, and the number of other devices)",
    "If Equalizer APO uses AutoEQ Studio, all other connected devices with Equalizer APO use the change immediately.",
    "A device with its EQ off to compare uses the change when its EQ is on again.",
    "For such an entry, Trace opens the website in your browser",
    "1. Maximize your browser for better accuracy, and close any popups over the graph. If this entry isn't shown, " +
      "select it from the site's list. For an entry of a target, show only the target on the graph of the website. " +
      "2. Press Win+Shift+S and drag over the graph. Or click Screenshot on the site to save it to Downloads.",
    "Site target adjustments (like tilt or bass) are captured in the screenshot.",
    "the measurement does not include that part. The text on 3 Save gives the frequencies.",
    "AutoEQ Studio keeps each device in its list after the first time, until you remove it.",
    "Remove (after Rename) removes a device that is not connected from Devices.",
    "End test shows the names again.",
  ];
  expect(facts.filter((f) => !flatText.includes(f))).toEqual([]);
  expect([count(flatText, "show only the target"), count(flatText, "click Add as target")]).toEqual([1, 1]);
  expect(readmeTxt.split("\n").filter((l) => l.length > 120 || l.endsWith("\r"))).toEqual([]);
});

test("readme: both name a control without “…” after it, and nothing of the Python app", () => {
  for (const text of [readmeMd, readmeTxt]) {
    expect(named(text)).toBe(text);
    expect(text.match(/\.venv|\bQt\b|numpy|\.bat\b|accent colou?r|Mica/g)).toBeNull();
  }
});
