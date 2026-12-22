// Adjust the target as Edge lays it out in its 410 x 365 px (rust\app\src\rules.rs): what fits, its arrows, the real
// keys. Ported from tests\eq_screen\test_adjust.py (names kept).

import { cleanup, render } from "@testing-library/svelte";
import { afterEach, expect, test } from "vitest";
import { commands, page, userEvent } from "vitest/browser";
import { standIn, standInOff } from "../../../src/lib/api/mock";
import { settled } from "../../../src/lib/forms";
import Window from "../../../src/screens/adjust/Window.svelte";
import { onAsk, type Asked } from "../../../src/screens/adjust/talk";
import { settle } from "../../eq-method/settle";
import { MethodStudio } from "../../eq-method/studio";
import { nextFrame } from "../drawn";

const [WIDTH, HEIGHT] = [410, 365];
const stops: (() => void)[] = [];

afterEach(async () => {
  stops.splice(0).forEach((stop) => stop());
  cleanup();
  standInOff();
  document.body.querySelectorAll(":scope > div").forEach((d) => d.remove());
  await commands.colorScheme("light");
  await page.viewport(1040, 760);
});

const rect = (el: Element) => el.getBoundingClientRect();

async function open(studio = new MethodStudio()) {
  await page.viewport(WIDTH, HEIGHT);
  standIn({ ...studio.handlersNow(), win_close: null });
  const asked: Asked[] = [];
  stops.push(onAsk((what) => void asked.push(what)));
  const host = document.createElement("div");
  host.style.cssText = "position: fixed; inset: 0";
  document.body.append(host);
  render(Window, { target: host });
  await settle();
  await settle();
  await nextFrame();
  await nextFrame();
  const guide = <T extends HTMLElement = HTMLInputElement>(name: string) => host.querySelector<T>(`[data-guide='${name}']`)!;
  return { host, asked, guide, main: host.querySelector<HTMLElement>("main")!, box: (key: string) => guide(`box:target_adjust.${key}`) };
}

test("target: a value's two small arrows are at its box's right, up over down, together as high as the box; Adjust…'s window opens no wider or taller than its parts need", async () => {
  const w = await open();
  for (const key of ["tilt", "bass_gain", "air_gain"]) {
    const box = w.box(key).closest(".numberbox")!;
    const [up, down] = [...box.querySelectorAll("button")].map(rect);
    const b = rect(box);
    expect([up.left === down.left, Math.abs(up.bottom - down.top) < 0.6, up.width <= 20]).toEqual([true, true, true]);
    expect([b.right - up.right <= 4, b.right >= up.right, up.top - b.top <= 4, b.bottom - down.bottom <= 4]).toEqual(Array(4).fill(true));
  }
  // (nothing scrolls, and the last row and the message under it take what there is)
  expect([w.main.scrollHeight, w.main.scrollWidth]).toEqual([HEIGHT, WIDTH]);
  const foot = rect(w.host.querySelector(".win-foot")!);
  expect([foot.bottom <= HEIGHT, foot.top - rect(w.box("air_gain")).bottom <= 48]).toEqual([true, true]);
});

test("a message, with Undo too, moves nothing in the window, and every value shows whole", async () => {
  const w = await open(new MethodStudio().with({ "target_adjust.tilt": -3.65, "target_adjust.air_freq": 20000, "target_adjust.air_gain": -19.5 }));
  const places = () => [...w.host.querySelectorAll("input, [role='combobox'], .win-foot button")].map((e) => JSON.stringify(rect(e)));
  const before = places();
  await userEvent.click(w.guide("adjust-clear"));
  await settle();
  expect(w.host.querySelector(".said")!.textContent).toContain("Target adjustments reset to 0.");
  expect(places()).toEqual(before);
  for (const el of w.host.querySelectorAll<HTMLElement>("input, .shown, .said, .name")) {
    expect([el.dataset.guide ?? el.textContent, el.scrollWidth <= el.clientWidth + 1]).toEqual([el.dataset.guide ?? el.textContent, true]);
  }
});

test("Tab goes along each row to the foot's buttons, and ↑ in a value steps it", async () => {
  const w = await open(new MethodStudio().with({ "target_adjust.bass_gain": 3 }));
  w.guide<HTMLElement>("adjust-about").focus();
  const order: (string | undefined)[] = [];
  for (let i = 0; i < 10; i++) {
    await userEvent.keyboard("{Tab}");
    order.push((document.activeElement as HTMLElement).dataset.guide?.replace("box:target_adjust.", ""));
  }
  expect(order).toEqual(["tilt", "bass_gain", "bass_freq", "bass_q", "halftilt_gain", "ear_gain", "treble_gain", "air_gain", "adjust-clear", "adjust-save"]);
  w.box("tilt").focus();
  await userEvent.keyboard("{ArrowUp}");
  await settled();
  await settle();
  expect(w.asked.at(-1)).toMatchObject({ do: "set", values: { tilt: 0.1, bass_gain: 3 } });
});
