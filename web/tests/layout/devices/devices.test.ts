// Devices as Edge lays it out (src\screens\main\devices): what fits at the window's smallest size and on a laptop's
// screen, the line between the list and the card, and the colours of the dots. Ported from tests\ui\test_screens_fit.py
// and test_screens_layout.py. Renamed because the demos have no card's frame and no "…" after a control's name:
// "devices: the name, its condition and Rename… are in one card; …"; and "…" stands at a long name's end as before.

import { cleanup } from "@testing-library/svelte";
import { afterEach, beforeEach, expect, test } from "vitest";
import { commands, page, userEvent } from "vitest/browser";
import { standInOff } from "../../../src/lib/api/mock";
import { closeBubble } from "../../../src/lib/ui";
import { CARD_LEAST, LIST_LEAST, LIST_WIDTH } from "../../../src/screens/main/devices/devices.svelte";
import { BAD, Stand } from "../../devices/stand";
import { contrast } from "../../theme/colour";
import { drawn, nextFrame } from "../drawn";
import { LONG, SIZES, at, problems, rect } from "./screen";

const KEY = "Headset|EarPods";
let stand: Stand;
beforeEach(() => {
  stand = new Stand();
});
afterEach(async () => {
  closeBubble("say");
  cleanup();
  standInOff();
  document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
  await commands.forcedColors(false);
  await commands.colorScheme("light");
  await page.viewport(1040, 760);
});

/** As full as a card gets: a long name, APO missing, long profiles, Equalizer APO's warning. */
function full() {
  stand.profiles.push({ id: "long", name: LONG, line: "10 filters, pre-amp -12.65 dB", missing: true });
  const d = stand.device(KEY)!;
  d.nickname = "Dongle – KZ, the one with a long name for the width of the card";
  d.apo = false;
  d.profiles = ["p1", "long"];
  stand.check = () => BAD;
}

test("devices: at the window's smallest width a long profile name ends in “…” (its whole name in its tooltip and for a screen reader); Rename… and each row's ✕ are whole and in view, and nothing needs a sideways scroll bar", async () => {
  full();
  const w = await at("devices", stand, SIZES[0]);
  // (the device list as wide as it can be: the card beside it at its narrowest)
  await userEvent.dragAndDrop(w.q(".line"), w.by("dev-rename"), { targetPosition: { x: 60, y: 10 } });
  await nextFrame();
  const cut = [...w.q(".details").querySelectorAll<HTMLElement>(".cut")].find((c) => c.textContent === LONG)!;
  const right = rect(w.q(".details")).right;
  await userEvent.hover(cut);
  await expect.poll(() => document.querySelector("[data-tooltip]:not([hidden])")?.textContent).toBe(LONG);
  expect({
    problems: problems(w.q(".devices")),
    card: Math.round(rect(w.q(".details")).width),
    cut: [getComputedStyle(cut).textOverflow, cut.scrollWidth > cut.clientWidth, cut.textContent],
    inside: ["dev-rename", "dev-remove", "dev-eq-remove:p1", "dev-eq-remove:long"].map((n) => rect(w.by(n)).right <= right),
  }).toEqual({
    problems: [],
    card: CARD_LEAST,
    cut: ["ellipsis", true, LONG],
    inside: [true, true, true, true],
  });
});

test("devices: nothing is cut, out at the side or over another at the window's smallest size and on a laptop's screen at 175 % and 150 %, with long names and both warnings; the last line can be scrolled to", async () => {
  full();
  const seen: unknown[] = [];
  for (const size of SIZES) {
    const w = await at("devices", stand, size);
    await expect.poll(() => w.q(".check")?.classList.contains("infobar")).toBe(true);
    const details = w.q(".details");
    details.scrollTop = 1e6;
    await nextFrame();
    const last = w.q(".last");
    seen.push([problems(w.q(".devices")), rect(last).bottom <= innerHeight + 0.5, rect(w.q(".list")).height > 200]);
    cleanup();
  }
  expect(seen).toEqual(SIZES.map(() => [[], true, true]));
});

test("devices: a profile's data is under its name in small gray text, its Rename and ✕ beside them; Rename and Remove are 12 px apart", async () => {
  const w = await at("devices", stand, [1040, 760]);
  const item = w.by("dev-profile:p1").closest("label")!;
  const [name, data] = [item.querySelector(".words")!.firstElementChild!, item.querySelector(".sub")!];
  const look = (el: Element) => [getComputedStyle(el).fontSize, getComputedStyle(el).color];
  const tool = rect(w.by("dev-eq-remove:p1"));
  expect({
    below: rect(data).top >= rect(name).bottom - 1,
    small: parseFloat(look(data)[0]) < parseFloat(look(name)[0]) && look(data)[1] !== look(name)[1],
    beside: tool.top >= rect(item).top - 4 && tool.bottom <= rect(item).bottom + 4 && tool.left >= rect(name).right,
    gap: Math.round(rect(w.by("dev-remove")).left - rect(w.by("dev-rename")).right),
  }).toEqual({ below: true, small: true, beside: true, gap: 12 });
});

test("devices: the line between the list and the card is dragged; the list keeps 260 px and the card 340, a narrower window makes the list narrower, and a wide one gives it back its width", async () => {
  const w = await at("devices", stand, [1040, 760]);
  const list = () => Math.round(rect(w.q(".list")).width);
  const seen = [list()];
  const to = async (x: number) => {
    await userEvent.dragAndDrop(w.q(".line"), w.q(".devices"), { targetPosition: { x, y: 300 } });
    await nextFrame();
    seen.push(list());
  };
  await to(420);
  await to(20);
  await to(1030);
  await page.viewport(680, 420);
  await nextFrame();
  seen.push(list());
  await page.viewport(1040, 760);
  await nextFrame();
  seen.push(list());
  // (within the pixel of the line taken hold of)
  const want = [LIST_WIDTH, 420, LIST_LEAST, 1039 - CARD_LEAST, 679 - CARD_LEAST, 1039 - CARD_LEAST];
  expect(seen.map((x, i) => Math.abs(x - want[i]) <= 2 || [x, want[i]])).toEqual(want.map(() => true));
});

test("icons: a device's dot has the colour of its kind in the theme of the moment, light and dark, 3:1 or more on the list and on the chosen row, in a contrast theme too", async () => {
  const seen: Record<string, string[]> = {};
  const low: string[] = [];
  // (a fourth kind: its EQ can't play)
  stand.devices.push({ key: "TV|HDMI", label: "TV (HDMI)", dot: "connected", blocked: true, apo: true, profiles: ["p2"], on: "p2" });
  for (const look of ["light", "dark", "contrast"]) {
    await commands.colorScheme(look === "light" ? "light" : "dark");
    await commands.forcedColors(look === "contrast");
    const w = await at("devices", stand, [1040, 760]);
    const window = getComputedStyle(document.body).backgroundColor;
    seen[look] = [];
    for (const [i, row] of w.all(".list-row").entries()) {
      row.click();
      await expect.poll(() => row.classList.contains("selected")).toBe(true);
      await Promise.all(row.getAnimations().map((a) => a.finished));
      for (const on of [row, w.all(".list-row")[(i + 1) % 4]]) {
        const dot = on.querySelector(".dot")!;
        const under = drawn(getComputedStyle(on).backgroundColor, window);
        const ratio = contrast(drawn(getComputedStyle(dot).backgroundColor), under);
        if (ratio < 3) low.push(`${look}: ${dot.className} ${on === row ? "chosen" : ""} ${ratio.toFixed(2)}`);
        if (on !== row) seen[look].push(getComputedStyle(dot).backgroundColor);
      }
    }
    cleanup();
  }
  expect(low).toEqual([]);
  expect([new Set(seen.light).size, new Set(seen.dark).size, seen.light[0] !== seen.dark[0]]).toEqual([4, 4, true]);
});

test("devices: the empty list's line is in the list's middle, inside it", async () => {
  stand.devices = [];
  const w = await at("devices", stand, SIZES[0]);
  const [list, line] = [rect(w.q(".list")), rect(w.q("[data-empty]"))];
  expect([Math.abs(line.left + line.width / 2 - list.left - list.width / 2) < 8, line.right <= list.right, problems(w.q(".devices"))]).toEqual([true, true, []]);
});

test("devices: a round button chosen with ↑ ↓ sets the device's EQ at once and keeps the focus when the card is drawn again, though the list was clicked last", async () => {
  const w = await at("devices", stand, [1040, 760]);
  await userEvent.click(w.q(".list-row"));
  const seen = [w.focus()];
  w.by("dev-profile:p1").focus();
  for (const [key, says] of [["{ArrowDown}", "EQ: Samson"], ["{ArrowUp}", "EQ: EarPods"], ["{ArrowUp}", "EQ off"]]) {
    await userEvent.keyboard(key);
    await expect.poll(() => w.rows()[0][1]).toBe(`Active · ${says}`);
    seen.push(w.focus());
  }
  expect(seen).toEqual(["dev-list", "dev-profile:p2", "dev-profile:p1", "dev-off"]);
});

test("devices: in a card that scrolls, Space on a profile or on a profile's ✕ at the top of the view keeps the card where it is, and the focus in sight (the card scrolled to its end, the focus out of sight)", async () => {
  const d = stand.device(KEY)!;
  d.profiles = [];
  for (let i = 0; i < 14; i++) {
    stand.profiles.push({ id: `r${i}`, name: `Row ${i}` });
    d.profiles.push(`r${i}`);
  }
  d.on = "r0";
  const w = await at("devices", stand, [1040, 420]);
  const card = w.q(".details");
  const seen: unknown[] = [];
  for (const [name, done] of [
    ["dev-profile:r2", () => stand.device(KEY)!.on === "r2"],
    ["dev-eq-remove:r3", () => !stand.device(KEY)!.profiles.includes("r3")],
  ] as const) {
    card.scrollTop += rect(w.by(name)).top - rect(card).top - 4;
    w.by(name).focus({ preventScroll: true });
    await nextFrame();
    const top = card.scrollTop;
    await userEvent.keyboard(" ");
    await expect.poll(done).toBe(true);
    await expect.poll(() => card.contains(document.activeElement)).toBe(true);
    await nextFrame();
    await nextFrame();
    const [f, c] = [rect(document.activeElement!), rect(card)];
    const most = card.scrollHeight - card.clientHeight;
    seen.push([top > 0, Math.abs(card.scrollTop - Math.min(top, most)) <= 1, f.top >= c.top && f.bottom <= c.bottom]);
  }
  expect(seen).toEqual([[true, true, true], [true, true, true]]);
});

test("devices: the menu of Add a profile with 80 profiles stays inside the window, at its smallest size and on a laptop's screen at 175 % and 150 %; the wheel and End bring its last rows into view, Home its first, and Import EQ files can be clicked", async () => {
  for (let i = 1; i <= 80; i++) stand.profiles.push({ id: `m${i}`, name: i === 40 ? LONG : `Many ${i}` });
  const seen: unknown[] = [];
  for (const size of SIZES) {
    const w = await at("devices", stand, size);
    await userEvent.click(w.by("dev-add"));
    const menu = document.querySelector<HTMLElement>(".menu")!;
    const rows = [...menu.querySelectorAll<HTMLElement>(".mi")];
    const row = (words: string) => rows.find((r) => r.textContent?.trim() === words)!;
    /** Is the row whole in the menu, and nothing over its middle? */
    const shown = (el: HTMLElement) => {
      const [r, m] = [rect(el), rect(menu)];
      return r.top >= m.top && r.bottom <= m.bottom && el.contains(document.elementFromPoint(r.left + 20, r.top + r.height / 2));
    };
    const active = () => menu.querySelector<HTMLElement>(".mi.active");
    const m = rect(menu);
    const inside = m.top >= 4 && m.left >= 4 && m.bottom <= innerHeight - 4 && m.right <= innerWidth - 4;
    const sideways = menu.scrollWidth > menu.clientWidth;
    await userEvent.wheel(menu, { delta: { y: 10_000 } });
    await expect.poll(() => shown(row("Import EQ files"))).toBe(true);
    await userEvent.keyboard("{Home}");
    await expect.poll(() => [active() === rows[0], shown(rows[0])]).toEqual([true, true]);
    // (the pointer rests on the menu: the rows moving under it don't take the choice from the keys)
    await userEvent.keyboard("{End}");
    await nextFrame();
    await nextFrame();
    const end = [active()?.textContent?.trim(), shown(row("Make an EQ"))];
    await userEvent.click(row("Import EQ files"));
    seen.push([rows.length, inside, sideways, end, document.querySelector(".menu") === null]);
    cleanup();
  }
  expect(seen).toEqual(SIZES.map(() => [85, true, false, ["Make an EQ", true], true]));
});
