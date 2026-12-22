// Other measurements of this model with Rust stood in for (stand.ts): the search and its answers, the cards, the
// averages, the chart's lines, the website links and Use. Ported from tests\eq_screen\test_compare_window.py and
// test_help_tags.py (names kept). How it is laid out: tests\layout\others.

import { fireEvent, render, waitFor } from "@testing-library/svelte";
import { emit } from "@tauri-apps/api/event";
import { tick } from "svelte";
import { expect, test, vi } from "vitest";
import { also, called, cmdError, conventionProblems } from "../kit";
import { entryOfElement } from "../../src/lib/help";
import { boxes } from "../../src/screens/main/boxes.svelte";
import { LISTS_NOT_READY } from "../../src/screens/others/others.svelte";
import { LINES, notLoaded, rangeOf, stepFor } from "../../src/screens/others/ranked";
import Window from "../../src/screens/others/Window.svelte";
import { rustSource } from "../find/rust";
import { settled } from "../find/stand";
import { answer, item, NOTE, on711, OthersStand } from "./stand";

const q = <T extends Element = HTMLElement>(s: string) => document.querySelector<T>(s) as T;
const all = <T extends Element = HTMLElement>(s: string) => [...document.querySelectorAll<T>(s)];
const guide = <T extends HTMLElement = HTMLElement>(name: string) => q<T>(`[data-guide="${name}"]`);
const said = (el: Element | null) => (el?.textContent ?? "").trim().replace(/\s+/g, " ");
const model = () => guide<HTMLInputElement>("others-model");
const status = () => said(guide("others-status"));
const rig = () => said(guide("others-rig").querySelector(".t.shown"));
const line = () => said(q(".message-line .words"));
const cards = () => all(".card:not(.average)");
const averages = () => all(".average");
const names = () => all("[data-guide='others-names'] .one").map(said);
const accents = () => all(".btn.accent").map(said);
const uses = () => all<HTMLButtonElement>("[data-guide^='others-use:']");
const useAverage = () => q<HTMLButtonElement>("[data-guide^='others-use-average:']");
const asks = (name: string) => called().filter((c) => c.name === name).map((c) => c.args as Record<string, unknown>);

async function open(change: Partial<OthersStand> = {}) {
  const stand = new OthersStand(change);
  also(stand.handlers());
  const page = render(Window);
  await settled();
  return { stand, ...page };
}

function held() {
  let give = () => {};
  const gate = new Promise<void>((done) => (give = done));
  return { gate, give };
}

// ---------------------------------------------------------------- the search

test("Other measurements opens with the model and the target's rig, and searches at once: the window's own first search", async () => {
  const { container } = await open({ found: () => answer([item(0), item(1)], { query: "Model 1 (fuller)", note: NOTE }) });
  expect(asks("cmp_search")).toEqual([{ query: "Model", rig: "", auto: true }]);
  // (the box takes the fuller name that Rust searched for)
  expect([model().value, status(), said(guide("others-target"))]).toEqual([
    "Model 1 (fuller)",
    "2 measurements for “Model 1 (fuller)”. Target rig: B&K 5128.",
    "Diffuse field 5128",
  ]);
  expect(rig()).toBe("Automatic: B&K 5128 (from its name)");
  await fireEvent.click(guide("others-rig"));
  await tick();
  const listed = all("[role='option']").map(said);
  expect(listed.slice(0, 2)).toEqual(["Automatic: B&K 5128 (from its name)", "Not known / ignore the rig"]);
  expect(listed.slice(2)).toEqual([...listed.slice(2)].sort((a, b) => a.localeCompare(b, "en", { numeric: true })));
  expect(conventionProblems(container)).toEqual([]);
  expect(asks("db_refresh")).toEqual([]);
});

test("which measurement: with an empty Model box the message line has no words", async () => {
  const { stand } = await open({ query: { ...new OthersStand().query, query: "", target: "", target_rig: null, how: "" } });
  expect([model().value, status(), document.activeElement === model()]).toEqual(["", "", true]);
  expect([said(guide("others-target")), rig()]).toEqual(["No target selected", "Automatic: not known"]);
  guide("others-search").focus();
  await fireEvent.click(guide("others-search"));
  expect([asks("cmp_search"), document.activeElement === model(), stand.told]).toEqual([[], true, []]);
});

test("a rig chosen searches again only once something was searched for; asked while a search runs, it runs after it", async () => {
  const { gate, give } = held();
  const stand = new OthersStand({ query: { ...new OthersStand().query, query: "" } });
  stand.held.set("cmp_search", gate);
  also(stand.handlers());
  render(Window);
  await settled();
  const choose = async (words: string) => {
    await fireEvent.click(guide("others-rig"));
    await tick();
    await fireEvent.click(all("[role='option']").find((o) => said(o) === words)!);
    await settled();
  };
  await choose("GRAS 43AG");
  expect(asks("cmp_search")).toEqual([]);
  model().focus();
  await fireEvent.input(model(), { target: { value: "gate" } });
  await fireEvent.keyDown(model(), { key: "Enter" });
  await settled();
  expect([status(), guide<HTMLButtonElement>("others-search").disabled]).toEqual([
    "Searching for “gate” and downloading measurements…",
    true,
  ]);
  await choose("B&K 4128");
  expect(asks("cmp_search")).toHaveLength(1);
  give();
  await settled();
  expect(asks("cmp_search")).toEqual([
    { query: "gate", rig: "43AG", auto: false },
    { query: "Model", rig: "4128", auto: false },
  ]);
  expect(guide<HTMLButtonElement>("others-search").disabled).toBe(false);
});

test("while the online lists load, the window says so and searches again by itself; closed meanwhile, it asks no more", async () => {
  // (the words that tell it are Rust's, to the letter)
  expect(rustSource("studio/src/eq.rs")).toContain(`LISTS_NOT_READY: &str = "${LISTS_NOT_READY}"`);
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  try {
    let ready = false;
    const { unmount } = await open({
      lists: { loading: false, count: 0 },
      offline: true,
      found: () => {
        if (!ready) throw cmdError("words", LISTS_NOT_READY);
        return answer([item(0)]);
      },
    });
    expect([asks("db_refresh").length, status()]).toEqual([1, "Loading online database index…"]);
    await vi.advanceTimersByTimeAsync(800);
    await settled();
    expect(asks("cmp_search")).toEqual(Array(2).fill({ query: "Model", rig: "", auto: true }));
    ready = true;
    await vi.advanceTimersByTimeAsync(800);
    await settled();
    expect(status()).toBe("1 measurement for “Model”. Target rig: B&K 5128.");
    ready = false;
    await fireEvent.click(guide("others-search"));
    await settled();
    unmount();
    await vi.advanceTimersByTimeAsync(5000);
    expect(asks("cmp_search")).toHaveLength(4);
  } finally {
    vi.useRealTimers();
  }
});

test("a search that fails says why; one that Rust dropped changes nothing; offline, the line says it looks locally", async () => {
  const { gate, give } = held();
  const stand = new OthersStand({ offline: true });
  stand.held.set("cmp_search", gate);
  also(stand.handlers());
  render(Window);
  await settled();
  expect(status()).toBe("Searching for “Model” locally (offline)…");
  give();
  await settled();
  const before = cards().map(said);
  stand.found = () => null;
  await fireEvent.click(guide("others-search"));
  await settled();
  expect([cards().map(said), status()]).toEqual([before, "2 measurements for “Model”. Target rig: B&K 5128."]);
  stand.found = () => {
    throw cmdError("words", "Enter a model name");
  };
  await fireEvent.click(guide("others-search"));
  await settled();
  expect([status(), cards().length]).toEqual(["Enter a model name", 2]);
  // (its rig not known: how to compare them)
  stand.found = () => answer([], { target_rig: null, target_rig_name: null });
  await fireEvent.click(guide("others-search"));
  await settled();
  expect([status(), said(q("[data-empty]"))]).toEqual([
    "Target rig unknown; select it above to compare rigs.",
    "No downloadable results for “Model”. Try a shorter name (e.g., just the model).",
  ]);
});

test("ui: Which measurement says, in its list, none of the model's measurements could be loaded, and why (not that nothing was found)", async () => {
  const errors = ["Truthear GATe (Site 0): no internet in the tests", "Truthear GATe (Site 1): no internet in the tests"];
  const note = "Couldn't download measurements. Check your internet connection.";
  await open({ found: () => answer([], { query: "Truthear GATe", errors, note }) });
  expect(said(guide("others-list").querySelector("[data-empty]"))).toBe(
    "Couldn't load measurements for “Truthear GATe”. Check “Not loaded” below for details.",
  );
  expect(said(guide("others-note"))).toBe(note);
  // (the cause that all share once, under them)
  expect(all("[data-guide='others-not-loaded'] summary, [data-guide='others-not-loaded'] p").map(said)).toEqual([
    "Not loaded (2)",
    "Truthear GATe (Site 0)",
    "Truthear GATe (Site 1)",
    "no internet in the tests",
  ]);
  const own = ["A (x): Offline. No copy of A", "B (y): Offline. No copy of B"];
  expect([notLoaded(own), notLoaded(["odd words"])]).toEqual([
    { lines: own, cause: "" },
    { lines: ["odd words"], cause: "" },
  ]);
});

// ---------------------------------------------------------------- the cards

test("ui: Which measurement to use shows each measurement's reasons, a line each", async () => {
  await open();
  expect(all(".card li").map(said)).toEqual(Array(2).fill(["Same rig as your target", "Stops at 16 kHz"]).flat());
  expect(all(".card li").map((li) => [...li.classList].filter((c) => c === "good" || c === "bad"))).toEqual(
    Array(2).fill([["good"], ["bad"]]).flat(),
  );
});

test("access: Which measurement's warning symbol (beside a note to heed) is read as “Warning” by a screen reader", async () => {
  await open({ found: () => answer([item(0)], { note: NOTE }) });
  const note = guide("others-note");
  expect([said(note.querySelector("p")), note.querySelector("[role='img']")?.getAttribute("aria-label")]).toEqual([NOTE, "Warning"]);
});

test("each measurement's card says where it is from and what it has; on the target's rig in the good colour", async () => {
  const whole = item(0, { variant: "Foam tips", also: ["Site 8", "This PC"], score: 82.4 });
  const plain = { ...on711(1), n_files: 1, channels: "", score: 1.2 };
  await open({ found: () => answer([whole, plain, item(2, { rig: null, rig_name: "unknown rig" })]) });
  expect(cards().map((c) => said(c.querySelector(".name")))).toEqual([
    "Model 1 · best for your target",
    "Model on 711",
    "Model 3",
  ]);
  const about = all(".card .about");
  expect(about.map(said)).toEqual([
    "Site 1 · B&K 5128 · 2 files (L+R) · “Foam tips” · also Site 8, This PC",
    "Site 2 · 711-type coupler (IEC 60318-4) (typical) · 1 file",
    "Site 3 · unknown rig · 2 files (L+R)",
  ]);
  expect(about.map((p) => p.classList.contains("good"))).toEqual([true, false, false]);
  expect(cards().map((c) => said(c.querySelector(".score")))).toEqual(["82 / 100", "1 / 100", "62 / 100"]);
  expect(all<HTMLElement>(".progress > span").map((s) => s.style.width)).toEqual(["82%", "3%", "62%"]);
});

test("Which measurement: the score bars have no tooltip; the average's box has the title “Average (2 available on B&K 5128)” and no gray line; its notes are each on a line of their own", async () => {
  const { stand } = await open();
  const names = "Measurement names differ: verify they're the same model before averaging";
  const texts = () => all(".average p").map((p) => p.textContent);
  expect(all(".progress").map((b) => b.ariaDescription)).toEqual([null, null]);
  expect(texts()).toEqual(["Average (2 available on B&K 5128)", names]);
  stand.found = () => answer([item(0), item(1, { dev: 2.5 })]);
  await fireEvent.click(guide("others-search"));
  await settled();
  expect(texts()).toEqual([
    "Average (2 available on B&K 5128)",
    `${names}\nUnchecked by default: Site 2 (>2 dB from others on this rig)`,
  ]);
  expect(all<HTMLInputElement>(".average input").map((i) => i.checked)).toEqual([true, false]);
  expect([said(useAverage()), useAverage().disabled]).toEqual(["Select 2 or more", true]);
});

test("restyle: Which measurement has the accent on one button only, its main action: the average's when one is offered, else the first measurement's Use (Compare plain: Enter in the model's box runs it)", async () => {
  const { stand } = await open();
  expect(accents()).toEqual(["Use the average of 2"]);
  stand.found = () => answer([item(0)]);
  const ran = asks("cmp_search").length;
  model().focus();
  await fireEvent.keyDown(model(), { key: "Enter" });
  await settled();
  expect([accents(), asks("cmp_search").length - ran, asks("cmp_search").at(-1)?.auto]).toEqual([["Use"], 1, false]);
});

test("ui: Enter in Which measurement's window presses no button of the page's own choice", async () => {
  const { stand } = await open();
  (document.activeElement as HTMLElement).blur();
  await fireEvent.keyDown(document.body, { key: "Enter" });
  await settled();
  expect([asks("cmp_search").length, stand.told]).toEqual([1, []]);
});

test("restyle: Which measurement offers no average of copies of one measurement (the same files found twice on this PC: nothing to average), the first measurement's Use its main action then; two different ones on the rig are still offered their average", async () => {
  const { stand } = await open({ found: () => answer([item(0), { ...item(1), vals: item(0).vals }]) });
  expect([averages().length, accents()]).toEqual([0, ["Use"]]);
  stand.found = () => answer([item(0), item(1)]);
  await fireEvent.click(guide("others-search"));
  await settled();
  expect([averages().length, accents()]).toEqual([1, ["Use the average of 2"]]);
});

test("averages: the target's rig first, then the rig with more; a copy starts without its tick and says of what; ticks stay until another search", async () => {
  const copy = { ...item(4), vals: item(0).vals, site: "AutoEq (GitHub)", source: "Filk" };
  const others = [5, 6, 7, 8].map((k) => ({ ...on711(k), name: "Model" }));
  const mine = [item(0, { name: "Model" }), item(1, { name: "model." }), copy];
  const { stand } = await open({ found: () => answer([...others, ...mine]) });
  expect(all(".average .name").map(said)).toEqual([
    "Average (3 available on B&K 5128)",
    "Average (4 available on 711-type coupler (IEC 60318-4))",
  ]);
  const first = averages()[0];
  expect(said(first.querySelector(".notes"))).toContain("Unchecked by default (duplicate data): Filk through AutoEq (same as Site 1)");
  const ticks = [...first.querySelectorAll<HTMLInputElement>("input")];
  expect([ticks.map((t) => t.checked), said(ticks[0].closest("label"))]).toEqual([[true, true, false], "Model · Site 1 · 2 files"]);
  await fireEvent.click(ticks[2]);
  await fireEvent.click(ticks[0]);
  expect(said(useAverage())).toBe("Use the average of 2");
  await fireEvent.click(useAverage());
  await settled();
  // (the hashes in the order of the list, the average named after the model searched for)
  expect(asks("cmp_average")).toEqual([{ keys: ["h1", "h4"], name: "Model" }]);
  expect(stand.told.map((m) => m.type)).toEqual(["FileUsed"]);
});

// ---------------------------------------------------------------- the chart

const lines = () => all<SVGPathElement>("[data-guide='others-chart'] path").map((p) => p.dataset.line);
const pointAt = (el: Element) => fireEvent.pointerEnter(el);

test("restyle: Which measurement's chart takes the graph's own colours (blue the one on top, green dashes an average, never the accent) and is drawn again when the theme changes", async () => {
  await open();
  await pointAt(averages()[0]);
  const paths = all<SVGPathElement>("[data-guide='others-chart'] path");
  // (tokens of the page: another look gives them its own colours, and nothing is drawn again)
  expect(paths.map((p) => [p.dataset.line, p.style.stroke])).toEqual([
    ["same", LINES.same.colour],
    ["top", "var(--g-with)"],
    ["average", "var(--g-c4)"],
  ]);
  expect(paths.map((p) => p.hasAttribute("stroke-dasharray"))).toEqual([false, false, true]);
});

test("chart: the best one is in front, or the one whose card the pointer is on; an average shows only while the pointer is on its box and 2 are ticked", async () => {
  await open({ found: () => answer([item(0), item(1), on711(2)]) });
  const front = () => q("[data-line='top']").getAttribute("d");
  const best = front();
  expect(lines()).toEqual(["same", "other", "top"]);
  await pointAt(cards()[2]);
  expect([lines(), front() === best]).toEqual([["same", "same", "top"], false]);
  await fireEvent.pointerLeave(cards()[2]);
  expect([lines(), front() === best]).toEqual([["same", "other", "top"], true]);
  await pointAt(averages()[0]);
  expect(lines()).toEqual(["same", "other", "top", "average"]);
  await fireEvent.click(averages()[0].querySelector("input")!);
  expect(lines()).toEqual(["same", "other", "top"]);
});

test("ui: Which measurement's names under the chart are only of the lines that its measurements give (none before a search; one measurement: only the best; an average's name only when one is offered), given again only when they change, not at each move of the pointer", async () => {
  const { gate, give } = held();
  const stand = new OthersStand({ found: () => answer([item(0)]) });
  stand.held.set("cmp_search", gate);
  also(stand.handlers());
  render(Window);
  await settled();
  const seen: Record<string, unknown> = { "no search": names() };
  give();
  await settled();
  const search = async () => {
    await fireEvent.click(guide("others-search"));
    await settled();
    return names();
  };
  seen[1] = names();
  stand.found = () => answer([item(0), item(1)]);
  seen[2] = await search();
  stand.found = () => answer([item(0), item(1), on711(2)]);
  seen[3] = await search();
  let again = 0;
  const watch = new MutationObserver((news) => (again += news.length));
  watch.observe(guide("others-names"), { childList: true, subtree: true, characterData: true, attributes: true });
  for (const i of [1, 2, 0]) {
    await pointAt(cards()[i]);
    await fireEvent.pointerLeave(cards()[i]);
  }
  await settled();
  watch.disconnect();
  seen["given again"] = again;
  // (its target's rig not known: every one in the same gray)
  stand.found = () => answer([item(0), on711(2)], { target_rig: null });
  seen["rig not known"] = await search();
  const [best, rig, other, avg] = [
    "Best for your target, or the row at the pointer",
    "The rig of your target",
    "Other rigs",
    "An average (the pointer on its box)",
  ];
  expect(seen).toEqual({
    "no search": [],
    1: [best],
    2: [best, rig, avg],
    3: [best, rig, other, avg],
    "given again": 0,
    "rig not known": [best, "The other measurements"],
  });
});

test("ui: each name's sample under Which measurement's chart has its lines' colour, alpha, width and style", async () => {
  await open({ found: () => answer([item(0), item(1), on711(2)]) });
  await pointAt(averages()[0]);
  const look = (el: SVGElement) => [el.style.stroke, el.getAttribute("stroke-width"), el.getAttribute("stroke-dasharray")].join(" ");
  const drawn = new Set(all<SVGPathElement>("[data-guide='others-chart'] path").map(look));
  const samples = all<SVGLineElement>("[data-guide='others-names'] line").map(look);
  expect([samples.length, samples.filter((s) => !drawn.has(s))]).toEqual([4, []]);
});

test("chart: its scale holds nearly all of the measurements from 30 Hz to 12 kHz, on 5 dB; its marks have room at any height", () => {
  const wild = item(0).vals.map((v, i, all) => (i > all.length - 3 ? -60 : v));
  // (the curves go from -3 to 13.3 dB there)
  expect(rangeOf(answer([item(0, { vals: wild }), item(1)]))).toEqual([-10, 20]);
  expect([210, 130, 60, 20].map((px) => stepFor([-10, 20], px))).toEqual([5, 5, 10, 40]);
  expect(rangeOf(answer([]))).toEqual([-15, 15]);
});

// ---------------------------------------------------------------- the website links

const LINK = { id: "e1", name: "Truthear Gate", site: "Hangout.Audio 5128", rig: "B&K 5128", link: "https://example.invalid/gate" };

test("Which measurement: the links line says that a click opens the website to trace a screenshot", async () => {
  const other = { id: "", name: "Old page", site: "Site 9", rig: null, link: "https://example.invalid/old" };
  await open({ found: () => answer([item(0)], { links: [LINK, other] }) });
  expect(said(guide("others-links"))).toBe(
    "No direct download (click to open and trace a screenshot): Truthear Gate (Hangout.Audio 5128, B&K 5128) · Old page (Site 9)",
  );
  await fireEvent.click(guide("others-link:e1"));
  expect(asks("wait_start")).toEqual([{ id: "e1", as: undefined, from: "others" }]);
  // (one that isn't of the lists only opens)
  await fireEvent.click(guide("others-link:1"));
  expect(asks("open_url")).toEqual([{ url: other.link }]);
});

test("Which measurement: two links with the same address (the page of the database) each open their own entry, a target as a target and a measurement as a measurement", async () => {
  await open({ found: () => answer([], { links: [LINK, { ...LINK, id: "e2", name: "JM-1" }] }) });
  await fireEvent.click(guide("others-link:e1"));
  await fireEvent.click(guide("others-link:e2"));
  // (with no `as`, Rust adds each as what its entry is: rust\app's wait_start)
  expect(asks("wait_start").map((a) => [a.id, a.as])).toEqual([["e1", undefined], ["e2", undefined]]);
});

test("Which measurement: offline, a link of a website entry opens nothing and the window's line says how to go online", async () => {
  await open({ found: () => answer([], { links: [LINK] }) });
  const words = "Offline: untick Offline in Settings to open this entry";
  also({ wait_start: () => ({ then: "line", words }) as never });
  await fireEvent.click(guide("others-link:e1"));
  await settled();
  expect(line()).toBe(words);
});

test("Which measurement: after the time limit of the wait, the window's line says so and the window stays", async () => {
  await open({ found: () => answer([], { links: [LINK] }) });
  const words = "Timed out after 10 minutes without a screenshot. Select the entry again.";
  await emit("wait", { got: "timeout", from: "find", words });
  await settled();
  expect(line()).toBe("");
  await emit("wait", { got: "timeout", from: "others", words });
  await settled();
  expect([line(), asks("win_close")]).toEqual([words, []]);
});

// ---------------------------------------------------------------- Use

test("ui: Which measurement's Use puts the top one in use", async () => {
  const { stand } = await open({ found: () => answer([item(0)]) });
  await fireEvent.click(uses()[0]);
  await waitFor(() => expect(asks("win_close")).toHaveLength(1));
  expect(asks("files_use")).toEqual([{ src: "db", id: "x0", kind: "measurement" }]);
  expect(stand.told).toMatchObject([{ type: "FileUsed", say: "", answer: { kind: "measurement", name: "x0" } }]);
});

test("which measurement: Use and the average's Use leave the list where it was while their job runs, the focus on Close, and give the focus back to the button when the job is refused (the list scrolled to the next measurement's Use)", async () => {
  for (const which of ["files_use", "cmp_average"]) {
    const { gate, give } = held();
    const stand = new OthersStand({ found: () => answer(Array.from({ length: 6 }, (_, k) => item(k))), refuses: "refused" });
    stand.held.set(which, gate);
    also(stand.handlers());
    const { unmount } = render(Window);
    await settled();
    const button = which === "files_use" ? uses()[3] : useAverage();
    button.focus();
    await fireEvent.click(button);
    await settled();
    // (its button off, and no other button takes the focus: nothing scrolls)
    const others = all(".btn").filter((b) => b !== button);
    expect([button.disabled, others.includes(document.activeElement as HTMLElement)]).toEqual([true, false]);
    if (which === "cmp_average") expect(said(button)).toBe("In progress…");
    give();
    await settled();
    expect([said(q("dialog .win-title")), said(q("dialog p"))]).toEqual([
      which === "files_use" ? "Use" : "Use the average",
      "refused",
    ]);
    await fireEvent.click(q("dialog .btn.accent"));
    await settled();
    expect([button.disabled, document.activeElement === button]).toEqual([false, true]);
    expect([said(button), stand.told]).toEqual([which === "files_use" ? "Use" : "Use the average of 6", []]);
    unmount();
  }
});

test("which measurement: a focus moved to the Model box while the job of Use or of the average's Use runs stays there when the job is refused (it went back to the button)", async () => {
  for (const which of ["files_use", "cmp_average"]) {
    const { gate, give } = held();
    const stand = new OthersStand({ refuses: "refused" });
    stand.held.set(which, gate);
    also(stand.handlers());
    const { unmount } = render(Window);
    await settled();
    const button = which === "files_use" ? uses()[0] : useAverage();
    button.focus();
    await fireEvent.click(button);
    model().focus();
    give();
    await settled();
    expect(boxes.shown?.words).toBe("refused");
    await fireEvent.click(q("dialog .btn.accent"));
    await settled();
    expect([document.activeElement === model(), button.disabled]).toEqual([true, false]);
    unmount();
  }
});

test("a website that refuses the download: said in the line, and the same Use goes on with the trace from the website", async () => {
  const { stand } = await open({ listOnly: { id: "e7", message: "Site 1 blocks direct downloads." } });
  await fireEvent.click(uses()[0]);
  await settled();
  expect([line(), asks("wait_start"), stand.told]).toEqual([
    "Site 1 blocks direct downloads.",
    [{ id: "e7", as: "measurement", from: "others" }],
    [],
  ]);
  expect(uses()[0].disabled).toBe(false);
});

test("the fold under the list says how the measurements are ranked, in 1.7.17's words", async () => {
  await open();
  expect([said(q("[data-guide='others-ranked'] summary")), all("[data-guide='others-ranked'] .lines p").map(said)]).toEqual([
    "How they're ranked",
    [
      "Rig (max 40): Matches your target's rig, or how accurately it can be compensated.",
      "Consensus (max 25): How closely it matches other measurements on the same rig.",
      "Bass (max 15): Lower bass than others may indicate a seal leak.",
      "Averaging (max 10): Multiple seatings and both channels.",
      "Data (max 10): Frequency range, point density, and stereo (L/R) channels.",
      "Unit variation, fit, and ear tips also affect results.",
    ],
  ]);
});

test("Esc closes the window; an open list takes it first", async () => {
  await open();
  await fireEvent.click(guide("others-rig"));
  await settled();
  await fireEvent.keyDown(q("[role='listbox']"), { key: "Escape" });
  await settled();
  expect(asks("win_close")).toHaveLength(0);
  await fireEvent.keyDown(document.activeElement!, { key: "Escape" });
  expect(asks("win_close")).toHaveLength(1);
});

test("help: Model says how its words are matched, Rig of your target has no line; both keep their name and their Help entry", async () => {
  await open();
  const seen = [model(), guide("others-rig")].map((el) => [el.ariaLabel, el.ariaDescription, entryOfElement(el)]);
  expect(seen).toEqual([
    ["Model", "All words must match the measurement name", "set-cmp-q"],
    ["Rig of your target", null, "set-cmp-rig"],
  ]);
});
