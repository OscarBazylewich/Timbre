// What pops up over a window (lib\ui\popups.ts: a drop-down's list, a menu) as Edge does it: an open one takes the
// mouse wheel, as Qt's pop-ups do, so the part under it can't scroll away from it.

import { afterEach, expect, test } from "vitest";
import { createRawSnippet, flushSync } from "svelte";
import { render } from "@testing-library/svelte";
import { userEvent } from "vitest/browser";
import Button from "../../src/lib/ui/Button.svelte";
import Select from "../../src/lib/ui/Select.svelte";
import { nextFrame } from "./drawn";

const words = (text: string) => createRawSnippet(() => ({ render: () => `<span>${text}</span>` }));

afterEach(() => {
  document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
});

/** A part of a screen that scrolls (600 × 400 px, its content 2000 px high), a place for controls in it, and a spot
 * in it away from any list or menu they open. */
function part() {
  const area = document.createElement("div");
  area.style.cssText = "position: fixed; left: 0; top: 0; width: 600px; height: 400px; overflow-y: auto";
  const inner = document.createElement("div");
  inner.style.cssText = "position: relative; height: 2000px; padding: 20px; display: flex; flex-direction: column; align-items: flex-start; gap: 12px";
  const spot = document.createElement("div");
  spot.style.cssText = "position: absolute; left: 480px; top: 300px; width: 80px; height: 80px";
  inner.append(spot);
  area.append(inner);
  document.body.append(area);
  return { area, inner, spot };
}

/** A turn of the mouse wheel over `el` (the pointer moved there first). Returns whether the page left the wheel to
 * scroll what is under the pointer (its default not prevented), once the turn has reached the page and been drawn. */
async function wheelAt(el: Element): Promise<boolean> {
  let free: boolean | undefined;
  // (on the window, as the event goes back up: after every listener of the page)
  const seen = (e: WheelEvent) => (free = !e.defaultPrevented);
  window.addEventListener("wheel", seen);
  try {
    await userEvent.wheel(el, { delta: { y: 150 } });
    await expect.poll(() => free).toBeDefined();
  } finally {
    window.removeEventListener("wheel", seen);
  }
  await nextFrame();
  await nextFrame();
  return free!;
}

const gapUnder = (pop: Element, control: Element) =>
  Math.round(pop.getBoundingClientRect().top - control.getBoundingClientRect().bottom);

test(
  "drop-down lists and menus: an open list or menu takes the mouse wheel, as Qt's pop-ups do: the part under it " +
    "doesn't scroll and it stays against its control; the wheel on a long list scrolls the list",
  async () => {
    const { area, inner, spot } = part();
    const apps = Array.from({ length: 40 }, (_, i) => ({ value: `App ${i + 1}`, text: `App ${i + 1}` }));
    const box = render(Select<string>, { target: inner, props: { items: apps, value: "App 1", name: "Apps", width: 200 } }).getByRole("combobox", {
      name: "Apps",
    });
    const useOn = render(Button, {
      target: inner,
      props: { children: words("Use on device"), menu: [{ text: "Headphones (FiiO KA17)", end: "active", onclick: () => {} }] },
    }).getByRole("button", { name: "Use on device" });

    // (nothing open: the wheel scrolls the part, as it should)
    const closed = await wheelAt(spot);
    await expect.poll(() => area.scrollTop).toBeGreaterThan(0);
    area.scrollTop = 0;
    await nextFrame();

    await userEvent.click(box);
    flushSync();
    await nextFrame();
    const list = document.querySelector<HTMLElement>(".select-list")!;
    const listOpened = gapUnder(list, box);
    const overPart = await wheelAt(spot);
    const withList = { free: overPart, scrolled: area.scrollTop, gap: gapUnder(list, box), open: box.getAttribute("aria-expanded") };
    const rows = list.querySelector<HTMLElement>(".rows")!;
    const overList = await wheelAt(rows);
    await expect.poll(() => rows.scrollTop).toBeGreaterThan(0);
    const onList = { free: overList, scrolled: area.scrollTop };
    await userEvent.keyboard("{Escape}");

    await userEvent.click(useOn);
    flushSync();
    await nextFrame();
    const menu = document.querySelector<HTMLElement>(".menu[role='menu']")!;
    const menuOpened = gapUnder(menu, useOn);
    const withMenu = { free: await wheelAt(spot), scrolled: area.scrollTop, gap: gapUnder(menu, useOn), open: menu.isConnected };
    await userEvent.keyboard("{Escape}");

    expect({ closed, listOpened, withList, onList, menuOpened, withMenu }).toEqual({
      closed: true,
      listOpened: 2,
      withList: { free: false, scrolled: 0, gap: 2, open: "true" },
      onList: { free: true, scrolled: 0 },
      menuOpened: 2,
      withMenu: { free: false, scrolled: 0, gap: 2, open: true },
    });
  },
);

test("menus: a menu with more rows than the window has room for, and its submenu, stay 4 px inside the window and scroll; the keys bring the chosen row into view", async () => {
  const { inner } = part();
  const many = (name: string) => Array.from({ length: 60 }, (_, i) => ({ text: `${name} ${i + 1}`, onclick: () => {} }));
  const button = render(Button, {
    target: inner,
    props: { children: words("Use on device"), menu: [{ text: "Update a profile", items: many("Profile") }, ...many("Device")] },
  }).getByRole("button", { name: "Use on device" });
  await userEvent.click(button);
  flushSync();
  await nextFrame();
  const seen: unknown[] = [];
  const look = async (menu: HTMLElement) => {
    const m = menu.getBoundingClientRect();
    await userEvent.keyboard("{End}");
    await nextFrame();
    const last = menu.querySelector<HTMLElement>(":scope > .mi.active")!;
    const r = last.getBoundingClientRect();
    seen.push([m.top >= 4 && m.bottom <= innerHeight - 4, last.textContent?.trim(), r.top >= m.top && r.bottom <= m.bottom]);
  };
  const menus = () => [...document.querySelectorAll<HTMLElement>(".menu[role='menu']")];
  await look(menus()[0]);
  await userEvent.keyboard("{Home}{ArrowRight}");
  await expect.poll(() => menus().length).toBe(2);
  await nextFrame();
  await look(menus()[1]);
  await userEvent.keyboard("{Escape}{Escape}");
  expect(seen).toEqual([[true, "Device 60", true], [true, "Profile 60", true]]);
});
