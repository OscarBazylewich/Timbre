// One page for every window (src\router.ts, window-label.ts): the window's label picks its screen.

import { expect, test } from "vitest";
import type { Component } from "svelte";
import NotBuilt from "../../src/NotBuilt.svelte";
import { WINDOWS, screenFor, screenPath } from "../../src/router";
import { windowLabel } from "../../src/window-label";

test(
  "page: each window's label picks its screen (screens\\<label>\\Window.svelte, once built); a window not built " +
    "yet says so; a label of no window of the app opens no screen of one",
  async () => {
    const Find = (() => {}) as unknown as Component;
    const built = { [screenPath("find")]: async () => ({ default: Find }) };
    const find = await screenFor("find", built);
    const main = await screenFor("main", built);
    const odd = await screenFor("../find", built);
    expect({
      windows: [...WINDOWS],
      find: find.component === Find,
      main: [main.component === NotBuilt, main.props],
      odd: [odd.component === NotBuilt, odd.props],
    }).toEqual({
      windows: ["main", "find", "sources", "others", "results", "history", "adjust", "wait", "help", "tracer"],
      find: true,
      main: [true, { label: "main" }],
      odd: [true, { label: "../find" }],
    });
  },
);

test("page: outside the app the address names the window (?window=find), else it is the main window", () => {
  expect([windowLabel("?window=find"), windowLabel("?window=help&x=1"), windowLabel(""), windowLabel("?window=")]).toEqual([
    "find",
    "help",
    "main",
    "main",
  ]);
});
