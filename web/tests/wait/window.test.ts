// The wait window "Image from the website": its words, its two buttons and its keys. Ported from
// tests\eq_screen\test_picture_wait.py. What it watches and when it ends is Rust's (studio's wait.rs and
// tests\trace_window\wait.rs); how it is drawn is in tests\layout\wait\window.test.ts.

import { emit, listen } from "@tauri-apps/api/event";
import { fireEvent, render, waitFor } from "@testing-library/svelte";
import { expect, test } from "vitest";
import { also, called, cmdError, conventionProblems } from "../kit";
import { shownTip } from "../../src/lib/ui/tooltip";
import Window from "../../src/screens/wait/Window.svelte";
import type { WaitWindow } from "../../src/lib/api/types/WaitWindow.gen";
import { LONG, NO_IMAGE, WORDS } from "./words";

const button = (name: string) => [...document.querySelectorAll("button")].find((b) => b.textContent?.trim() === name) as HTMLButtonElement;
const dialog = () => document.querySelector("[role='dialog']") as HTMLElement;
const steps = () => called().map((c) => c.name).filter((n) => n.startsWith("wait_") || n === "win_close");
const key = (k: string, more = {}) => fireEvent.keyDown(document.activeElement as Element, { key: k, ...more });

async function open(words: WaitWindow = WORDS) {
  also({ win_args: words as never, wait_paste: null, wait_cancel: null, win_close: null });
  const page = render(Window);
  await waitFor(() => expect(document.activeElement).toBe(button("Paste the image")));
  return page;
}

test("website flow: Paste the image is the main button (the accent, Enter's) and has its help tag, with no tooltip", async () => {
  await open();
  const paste = button("Paste the image");
  expect([paste.classList.contains("accent"), button("Cancel").classList.contains("accent"), paste.dataset.help, paste.getAttribute("aria-description")]).toEqual([true, false, "#pw-paste", null]);
});

test("website flow: Paste the image has no tooltip (its own and its Help line are removed)", async () => {
  await open();
  expect([button("Paste the image"), button("Cancel")].map((b) => [b.title, b.getAttribute("aria-description")])).toEqual(Array(2).fill(["", null]));
});

test("website flow: Paste the image with nothing on the clipboard says so in the window, which stays; a picture closes it", async () => {
  await open();
  also({
    wait_paste: () => {
      throw cmdError("words", NO_IMAGE);
    },
  });
  await fireEvent.click(button("Paste the image"));
  await waitFor(() => expect(document.querySelector("[role='alert']")?.textContent).toBe(NO_IMAGE));
  const stays = steps();
  await emit("wait", { got: "picture", from: "find", name: "Truthear Gate" });
  await waitFor(() => expect(steps()).toContain("win_close"));
  expect([stays, steps()]).toEqual([["wait_paste"], ["wait_paste", "win_close"]]);
});

test("website flow: Cancel closes the wait window, Find… stays, no file and no tracer picture", async () => {
  await open();
  await fireEvent.click(button("Cancel"));
  await waitFor(() => expect(steps()).toEqual(["wait_cancel", "win_close"]));
});

test("website flow: Esc in the wait window is Cancel; the time limit closes it", async () => {
  const { unmount } = await open();
  await key("Escape");
  await waitFor(() => expect(steps()).toEqual(["wait_cancel", "win_close"]));
  unmount();
  await open();
  await emit("wait", { got: "timeout", from: "find", words: "No image" });
  await waitFor(() => expect(steps()).toEqual(["wait_cancel", "win_close", "win_close"]));
});

test("website flow: Ctrl+V in the wait window takes the picture on the clipboard", async () => {
  await open();
  button("Cancel").focus();
  await key("v", { ctrlKey: true });
  // (a key held down is one paste; the Russian layout's м is on the key V)
  await key("v", { ctrlKey: true, repeat: true });
  await key("м", { code: "KeyV", ctrlKey: true });
  await key("v");
  expect(steps()).toEqual(["wait_paste", "wait_paste"]);
});

test("website flow: a screen reader reads the wait window's heading and steps (its description), each control has a name, and Tab goes from Paste the image to Cancel", async () => {
  await open();
  const described = document.getElementById(dialog().getAttribute("aria-describedby") as string);
  const order = [...document.querySelectorAll("button")].map((b) => [b.textContent?.trim(), b.tabIndex]);
  expect([dialog().getAttribute("aria-label"), described?.textContent, order, conventionProblems(document.body)]).toEqual([
    "Image from the website",
    WORDS.description,
    [["Paste the image", 0], ["Cancel", 0]],
    [],
  ]);
});

test("website flow: the heading and the intro of the wait window show the entry's words as plain text", async () => {
  const heading = "Waiting for a graph screenshot of “<b>Gate</b> <img src=x>”…";
  await open({ ...WORDS, heading, intro: "Opened on “<i>a site</i>”. Capture its graph:" });
  expect([document.querySelector("h1")?.textContent, document.querySelector(".words > p")?.textContent, document.querySelectorAll("b, i, img").length]).toEqual([heading, "Opened on “<i>a site</i>”. Capture its graph:", 0]);
});

test("website flow: a name with “<b>” and “<img>”: the tooltip of the wait window's heading shows the name's characters", async () => {
  const name = `<b>Gate</b> <img src=x> ${"x".repeat(80)}`;
  await open({ ...WORDS, heading: "Waiting for a graph screenshot of “<b>Gate</b>…”…", name_tip: name });
  await fireEvent.pointerEnter(document.querySelector("h1") as Element);
  await waitFor(() => expect(shownTip()).toBe(name));
  expect(document.querySelector("[data-tooltip]")?.children.length).toBe(0);
});

test("website flow: a usual name is whole in the heading, with no tooltip", async () => {
  await open();
  const h1 = document.querySelector("h1");
  expect([h1?.textContent, h1?.getAttribute("aria-description")]).toEqual([WORDS.heading, null]);
});

test("website flow: the intro of the wait window shows a short site whole, in quotation marks, with no tooltip; with no site it says “the website”, with no tooltip", async () => {
  const intro = () => [document.querySelector(".words > p")?.textContent, document.querySelector(".words > p")?.getAttribute("aria-description")];
  const { unmount } = await open();
  const short = intro();
  unmount();
  await open({ ...WORDS, intro: "Opened on the website. Capture its graph:" });
  expect([short, intro()]).toEqual([[WORDS.intro, null], ["Opened on the website. Capture its graph:", null]]);
});

test("website flow: a long name and a long site have their whole words as tooltips; a target entry has its own line; with no Downloads folder there is no folder line", async () => {
  const { unmount } = await open(LONG);
  const whole = [...document.querySelectorAll("h1, .words > p")].map((e) => e.getAttribute("aria-description"));
  const lines = document.body.textContent;
  unmount();
  await open({ ...WORDS, folder: null });
  expect([whole, lines?.includes(LONG.target_note as string), document.querySelector(".path")]).toEqual([[LONG.name_tip, LONG.site_tip, null], true, null]);
});

test("wait: the words show once the page's font is there (each weight), so the window is as high as they need from its first moment", async () => {
  const asked: string[] = [];
  let come = () => {};
  const loaded = new Promise<void>((done) => (come = done));
  Object.defineProperty(document, "fonts", { configurable: true, value: { load: (font: string) => (asked.push(font), loaded) } });
  try {
    also({ win_args: WORDS as never });
    render(Window);
    await waitFor(() => expect(called().map((c) => c.name)).toContain("win_args"));
    await new Promise((r) => setTimeout(r));
    const before = document.querySelector("[role='dialog']");
    come();
    await waitFor(() => expect(document.querySelector("h1")?.textContent).toBe(WORDS.heading));
    expect([before, asked]).toEqual([null, ["400 13px Poppins", "500 13px Poppins", "600 13px Poppins"]]);
  } finally {
    Reflect.deleteProperty(document, "fonts");
  }
});

test("website flow: the wait window tells Rust its height when it opens and after the note", async () => {
  const heights: unknown[] = [];
  const stop = await listen("wait-height", (e) => heights.push(e.payload));
  await open();
  await waitFor(() => expect(heights.length).toBeGreaterThan(0));
  const first = heights.length;
  also({
    wait_paste: () => {
      throw cmdError("words", NO_IMAGE);
    },
  });
  await fireEvent.click(button("Paste the image"));
  await waitFor(() => expect(heights.length).toBeGreaterThan(first));
  stop();
});
