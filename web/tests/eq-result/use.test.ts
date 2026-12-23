// Use on device with its menu, Update a profile, and an EQ followed live on a device (test_update_a_profile.py's checks
// of the menu, names kept). What the rows say, the writes and their Undo are Rust's (rust\studio\src\live.rs and
// use_menu.rs, with test_use_on_device.py's, test_update_a_profile.py's and test_live_edit.py's checks).

import { beforeEach, expect, test, vi } from "vitest";
import { editingOf } from "../../src/screens/eq/filters/editing.svelte";
import Filters from "../../src/screens/eq/filters/Filters.svelte";
import { menuItems, type Actions } from "../../src/screens/eq/result/use-menu";
import { inSight } from "../eq-method/sight";
import { also, cmdError } from "../kit";
import { fromRust } from "../main/fixture";
import { argsOf, box, count, device, FEATURES, held, line, louder, MENU, NO_MENU, openResult, peak, profile, ResultStudio, RUN, settle, undo } from "./fixture";
import { timeLimit } from "../kit/time";

beforeEach(() => {
  inSight();
  // (a text measured for a menu's row is 7 px a letter)
  const elsewhere = document.body.getBoundingClientRect();
  vi.spyOn(Element.prototype, "getBoundingClientRect").mockImplementation(function (this: HTMLElement) {
    const measured = this.style?.visibility === "hidden";
    return measured ? new DOMRect(0, 0, 7 * this.textContent!.length, 16) : elsewhere;
  });
});

const rows = () =>
  [...document.querySelectorAll("[role='menu']")].map((m) =>
    [...m.querySelectorAll(":scope > [role='menuitem'], :scope > [role='separator'], :scope > * > [role='menuitem']")].map((r) =>
      r.getAttribute("role") === "separator" ? "---" : (r.textContent ?? "").trim().replace(/\s+/g, " "),
    ),
  );
const filtersPart = { filters: async () => ({ default: Filters as never }) };

test("Use on device's menu, as it opens: the devices, the others in their own submenu, then Update a profile; a click on the button again closes it", async () => {
  const w = await openResult();
  await w.pick();
  expect(argsOf("eq_use_menu")).toEqual([{ shown: "run:1:2", left_out: [] }]);
  expect(w.guide("use-on-device")!.ariaExpanded).toBe("true");
  const [top] = rows();
  expect(top.filter((r) => r !== "---")).toEqual(["Headset (EarPods) active", "Speakers (Realtek) connected", "Other devices", "Update a profile"]);
  w.menuRow("Update a profile")!.click();
  await settle();
  expect(rows().at(-1)!.filter((r) => r !== "---")).toEqual([
    "Daily on Headset (EarPods)",
    "Beta off",
    "Night off",
  ]);
  w.guide("use-on-device")!.click();
  await settle();
  expect([document.querySelector("[role='menu']"), w.guide("use-on-device")!.ariaExpanded]).toEqual([null, "false"]);
});

test("update a profile: a screen reader reads an update row's profile name and where it is on", async () => {
  const w = await openResult();
  await w.pick("Update a profile");
  const row = w.menuRow("Daily")!;
  expect(row.ariaLabel ?? row.textContent).toMatch(/Daily.*on Headset \(EarPods\)/);
  expect(row.getAttribute("aria-description")).toMatch(/^Updates this profile with this EQ\. .* Current: 2 filters, pre-amp -3 dB\.$/);
});

test("features: Simple's Use on device has no Update a profile", async () => {
  // (Rust leaves the rows out while the feature is hidden; with no rows there is no submenu)
  const studio = new ResultStudio();
  studio.menu = { ...MENU, update_on: [], update_others: [] };
  const w = await openResult({ studio, shown: FEATURES.filter((f) => f !== "update_profile") });
  await w.pick();
  expect(rows()[0].some((r) => /update/i.test(r))).toBe(false);
});

test("a device row makes a profile of the EQ as it is, with the File name (80 letters at most), and says what happened", async () => {
  const w = await openResult();
  await w.type(w.guide<HTMLInputElement>("file-name")!, "x".repeat(90));
  await w.edit(louder);
  await w.pick("Speakers");
  const { shown } = w.eq;
  expect(argsOf("eq_use_on_device")).toMatchObject([
    { device: "speakers", shown: shown!.id, filters: shown!.filters, name: "x".repeat(80) },
  ]);
  expect(line()).toBe(`“${"x".repeat(80)}” is now the EQ for Headset (EarPods).`);
  also({ eq_use_on_device: () => Promise.reject(cmdError("words", "The profile can't be written")) });
  await w.pick("Other devices", "TV");
  expect(box("Use on device")!.textContent).toContain("The profile can't be written");
});

test("a long automatic name keeps its end, which tells the profiles apart: its measurement and target are cut", async () => {
  const [device, target_name] = ["Sennheiser HD560S (center) (EA HP)", "Filk v2 Target (Filk (Headphones)) (AutoEq)"];
  const w = await openResult({ runs: [{ ...RUN, device, target_name }] });
  await w.edit(louder);
  await w.pick("Speakers");
  await w.pick("Update a profile", "Daily");
  const name = "Sennheiser HD560S (center) (EA HP) to Filk v2 Target (Filk… - 5 filters, edited";
  expect([argsOf("eq_use_on_device")[0].name, argsOf("eq_update_profile")[0].name]).toEqual([name, name]);
  expect([...name].length).toBeLessThanOrEqual(80);
});

test("an Update row puts the EQ into the profile, with Undo in the message that puts the profile's own EQ back; an EQ by hand begun from the profile has its own row", async () => {
  const w = await openResult();
  await w.pick("Update a profile", "Daily");
  expect(argsOf("eq_update_profile")).toMatchObject([{ id: "daily", own: false, name: "HD 600 to Harman 2018 - 5 filters" }]);
  expect(line()).toBe("Updated “Daily”. Headset (EarPods) uses the new EQ immediately.");
  await undo();
  expect([argsOf("eq_restore_profile"), line()]).toEqual([[{ undo: 1 }], "Restored previous EQ for “Daily”"]);
  w.studio.menu = { ...MENU, own: profile("daily", "Daily", [], { text: "Update “Daily”" }) };
  w.runs.begin({ filters: [peak(100, 3)], source: "from “Daily”", profile: "daily", leftOut: ["Filter 3 (LP)"] });
  await settle();
  await w.pick();
  expect(rows()[0].slice(0, 2)).toEqual(["Update “Daily” off", "---"]);
  expect(argsOf("eq_use_menu").at(-1)).toMatchObject({ profile: "daily", left_out: ["Filter 3 (LP)"] });
  w.menuRow("Update “Daily”")!.click();
  await settle();
  expect(argsOf("eq_update_profile").at(-1)).toMatchObject({ id: "daily", own: true, shown: "profile:daily:2" });
  also({ eq_update_profile: () => Promise.reject(cmdError("words", "No such profile")) });
  await w.pick("Update “Daily”");
  expect(box("Update the profile")!.textContent).toContain("No such profile");
});

test("with no EQ, no Equalizer APO or no devices, the menu has one line that says so and does nothing", () => {
  const nothing: Actions = { use: () => {}, update: () => {} };
  const plain = () => 0;
  expect(menuItems({ ...MENU, note: "Calculate first" }, plain, nothing)).toEqual([{ text: "Calculate first", disabled: true }]);
  expect(menuItems({ ...NO_MENU, no_devices: true }, plain, nothing)).toEqual([{ text: "No playback devices", disabled: true }]);
});

// ---------------------------------------------------------------- live edits

test("the first edit after Use on device is followed on the device: the message says so, and Undo changes puts the filters from before the edits back, here and in the profile", async () => {
  const w = await openResult({ parts: filtersPart });
  await w.edit(louder);
  expect([w.guide("undo-changes"), editingOf(w.eq).undoChanges]).toEqual([null, null]);
  await w.pick("Headset");
  const used = w.eq.shown!.filters;
  await w.edit(louder);
  await w.eq.editsDone();
  await settle();
  expect(line()).toMatch(/^“Daily” updates live as you edit\..* Click Undo changes to restore the previous EQ\.$/);
  await w.edit(louder);
  await w.eq.editsDone();
  await settle();
  // (every edit goes to Rust, which writes at most as often as its own pace says; the page writes nothing itself)
  expect(count("eq_edit")).toBeGreaterThanOrEqual(3);
  expect(w.guide("undo-changes")).not.toBeNull();
  const edits = count("eq_edit");
  await w.click("undo-changes");
  expect(argsOf("eq_live_undo")).toEqual([{ shown: w.eq.shown!.id }]);
  expect([w.eq.shown!.filters, line(), w.guide("undo-changes")]).toEqual([used, "Restored previous EQ for “Daily”", null]);
  // (sent as an edit, the filters put back would be written into the profile again)
  expect([count("eq_edit"), argsOf("eq_numbers").at(-1)!.filters]).toEqual([edits, used]);
});

test("an edit still on its way when you click Undo changes doesn't stay in the profile", async () => {
  const w = await openResult({ parts: filtersPart });
  await w.pick("Headset");
  const used = w.eq.shown!.filters;
  await w.edit(louder);
  // (two at once: the second one waits for its turn, and reaches Rust after the Undo)
  w.eq.edit(louder(w.eq.shown!.filters));
  w.eq.edit(louder(w.eq.shown!.filters));
  const late = w.eq.shown!.filters;
  const edits = count("eq_edit");
  await w.click("undo-changes");
  await vi.waitFor(() => expect(argsOf("eq_edit").at(-1)!.filters).toEqual(late), timeLimit(1_000));
  expect(count("eq_edit")).toBeGreaterThan(edits);
  await settle();
  expect([count("eq_live_undo"), w.studio.live, w.guide("undo-changes"), w.eq.shown!.filters]).toEqual([2, null, null, used]);
  expect([line(), argsOf("eq_numbers").at(-1)!.filters]).toEqual(["Restored previous EQ for “Daily”", used]);
});

test("an edit's answer that comes after another EQ is shown stays with the EQ edited: Remove's Undo stays in the message, and Undo changes is back with that EQ", async () => {
  const w = await openResult({ runs: [RUN, RUN], parts: filtersPart });
  await w.pick("Headset");
  const used = w.eq.shown!.filters;
  const answer = held<null>();
  const now = w.studio.handlersNow().eq_edit as (a: unknown) => unknown;
  also({ eq_edit: (a) => answer.answer.then(() => now(a)) as never });
  w.eq.edit(louder(used));
  const edited = w.eq.shown!.filters;
  await vi.waitFor(() => expect(count("eq_edit")).toBe(1), timeLimit(1_000));
  await w.click("made-remove");
  answer.give(null);
  await settle();
  await settle();
  expect([line(), w.guide("undo-changes")]).toEqual(["Removed “#2 · Best fit” from the list", null]);
  await undo();
  expect([w.eq.shown!.filters, w.guide("undo-changes") !== null]).toEqual([edited, true]);
  await w.click("undo-changes");
  expect([w.eq.shown!.filters, line()]).toEqual([used, "Restored previous EQ for “Daily”"]);
});

/** The EQ `n` of the session's three, chosen in the list (one left with edits says so there). */
const choose = async (w: Awaited<ReturnType<typeof openResult>>, n: number) =>
  w.choose("made-eqs", (await w.rows("made-eqs")).find((row) => row.startsWith(`#${n} `))!);

test("an EQ that comes back before its first live edit is answered, also by way of two others: Undo changes puts back the filters it had before that edit", async () => {
  for (const [by, late] of [[[1], true], [[2, 1], true], [[2, 1], false]] as const) {
    const w = await openResult({ runs: [RUN, RUN, RUN], parts: filtersPart });
    await w.pick("Headset");
    const used = w.eq.shown!.filters;
    const answer = held<null>();
    const now = w.studio.handlersNow().eq_edit as (a: unknown) => unknown;
    also({ eq_edit: (a) => answer.answer.then(() => now(a)) as never });
    const before = count("eq_edit");
    w.eq.edit(louder(used));
    await vi.waitFor(() => expect(count("eq_edit")).toBe(before + 1), timeLimit(1_000));
    for (const n of by) await choose(w, n);
    if (late) await choose(w, 3);
    answer.give(null);
    await settle();
    await settle();
    if (!late) await choose(w, 3);
    expect([w.eq.shown!.filters, w.guide("undo-changes") !== null]).toEqual([louder(used), true]);
    await w.click("undo-changes");
    expect([w.eq.shown!.filters, line()]).toEqual([used, "Restored previous EQ for “Daily”"]);
    w.unmount();
  }
});

test("an EQ with live edits that comes back after another EQ's took over: Undo changes goes back to it as it came back", async () => {
  const w = await openResult({ runs: [RUN, RUN], parts: filtersPart });
  await w.pick("Headset");
  const { id } = w.eq.shown!;
  await w.edit(louder);
  const answer = held<null>();
  const now = w.studio.handlersNow().eq_edit as (a: unknown) => unknown;
  also({ eq_edit: (a) => answer.answer.then(() => now(a)) as never });
  await w.edit(louder);
  const left = w.eq.shown!.filters;
  await choose(w, 1);
  const other = w.eq.shown!.id;
  w.studio.applied = { id: other, pid: "beta" };
  await w.edit(louder);
  await choose(w, 2);
  answer.give(null);
  // (an edit goes to Rust 30 ms after the one before: waited for, not timed)
  await w.eq.editsDone();
  await settle();
  await settle();
  w.studio.applied = { id, pid: "new" };
  await w.edit(louder);
  await w.eq.editsDone();
  await settle();
  await w.click("undo-changes");
  expect(w.eq.shown!.filters).toEqual(left);
});

test("Use on device answered after its EQ has left: Undo changes goes back to the filters that were put on the device", async () => {
  const w = await openResult({ runs: [RUN, RUN], parts: filtersPart });
  const answer = held<null>();
  const { eq_edit, eq_use_on_device: use } = w.studio.handlersNow() as Record<string, (a: unknown) => unknown>;
  await w.edit(louder);
  const used = w.eq.shown!.filters;
  also({
    eq_edit: (a) => answer.answer.then(() => eq_edit(a)) as never,
    eq_use_on_device: (a) => answer.answer.then(() => use(a)) as never,
  });
  await w.pick("Headset");
  await w.edit(louder);
  await choose(w, 1);
  answer.give(null);
  await settle();
  await settle();
  await choose(w, 2);
  await w.edit(louder);
  await w.click("undo-changes");
  expect(w.eq.shown!.filters).toEqual(used);
});

test("an EQ by hand begun from a profile, removed before its live edit is answered and put back: an Update of that profile keeps its Undo changes", async () => {
  const studio = new ResultStudio();
  studio.menu = { ...MENU, own: profile("beta", "Beta", [], { text: "Update “Beta”" }) };
  const w = await openResult({ studio, hand: { filters: [peak(100, 3)], profile: "beta" }, parts: filtersPart });
  studio.applied = { id: w.eq.shown!.id, pid: "beta" };
  const answer = held<null>();
  const now = w.studio.handlersNow().eq_edit as (a: unknown) => unknown;
  also({ eq_edit: (a) => answer.answer.then(() => now(a)) as never });
  w.eq.edit(louder(w.eq.shown!.filters));
  await vi.waitFor(() => expect(count("eq_edit")).toBe(1), timeLimit(1_000));
  await w.click("made-remove");
  answer.give(null);
  await settle();
  await settle();
  await undo();
  expect(w.guide("undo-changes")).not.toBeNull();
  await w.pick("Update “Beta”");
  expect([count("eq_update_profile"), w.guide("undo-changes") !== null]).toEqual([1, true]);
});

test("a change that can't be written is said also when another EQ is shown by then", async () => {
  const w = await openResult({ runs: [RUN, RUN], parts: filtersPart });
  await w.pick("Headset");
  const { id } = w.eq.shown!;
  await w.edit(louder);
  await w.choose("made-eqs", "#1  ·  Best fit  ·  0.24 dB  ·  HD 600 → Harman 2018");
  await fromRust("live-edit", { id, words: "Couldn't update “Daily”: the file is in use", undo: true });
  await settle();
  expect([line(), w.guide("undo-changes")]).toEqual(["Couldn't update “Daily”: the file is in use", null]);
});

test("Undo changes shows only for the EQ that has changes in a profile; another EQ shown has none, and an Undo that Rust refuses leaves the filters as they are", async () => {
  const w = await openResult({ runs: [RUN, RUN], parts: filtersPart });
  await w.pick("Headset");
  await w.edit(louder);
  const mine = w.eq.shown!.filters;
  await w.choose("made-eqs", "#1  ·  Best fit  ·  0.24 dB  ·  HD 600 → Harman 2018");
  expect(w.guide("undo-changes")).toBeNull();
  await choose(w, 2);
  expect(w.guide("undo-changes")).not.toBeNull();
  also({ eq_live_undo: { words: "Can't undo: “Daily” was modified externally", done: false } });
  await w.click("undo-changes");
  expect([w.eq.shown!.filters, line()]).toEqual([mine, "Can't undo: “Daily” was modified externally"]);
});

test("a change written after the page was told of its edit (Rust's pace) shows Undo changes too, and one that can't be written is said", async () => {
  const w = await openResult({ parts: filtersPart });
  await w.pick("Headset");
  const { id } = w.eq.shown!;
  await fromRust("live-edit", { id, words: null, undo: true });
  await settle();
  expect(w.guide("undo-changes")).not.toBeNull();
  await fromRust("live-edit", { id, words: "Couldn't update “Daily”: the file is in use", undo: true });
  await settle();
  expect(line()).toBe("Couldn't update “Daily”: the file is in use");
});

test("the changes in a profile can still be undone after the window was hidden", async () => {
  const w = await openResult({ parts: filtersPart });
  await w.pick("Headset");
  const used = w.eq.shown!.filters;
  await w.edit(louder);
  await fromRust("window-hiding");
  await settle();
  const kept = JSON.parse(JSON.stringify(argsOf("session_save").at(-1)));
  w.unmount();
  const again = await openResult({ studio: w.studio, runs: [], rust: { session_load: kept }, parts: filtersPart });
  await again.click("undo-changes");
  expect([again.eq.shown!.filters, line()]).toEqual([used, "Restored previous EQ for “Daily”"]);
});

test("a device's name that Rust gives as it is shows as it is", () => {
  const [item] = menuItems({ ...NO_MENU, devices: [device("a", "TV (R&D Audio)")] }, () => 0, { use: () => {}, update: () => {} });
  expect(item).toMatchObject({ text: "TV (R&D Audio)", end: "connected", tip: undefined });
});
