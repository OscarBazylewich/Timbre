// F1's rule in every window's page (src\App.svelte puts it in as the page starts; GH-F02): a window with no screen of
// its own yet and Help's window, whose screen puts the rule in again. Real key events of the page (jsdom); F1 between
// the app's windows is the e2e tests' (help.test.mts).

import { afterEach, expect, test } from "vitest";
import { cleanup, render, waitFor } from "@testing-library/svelte";
import App from "../../src/App.svelte";
import { ringStats } from "../../src/lib/api/focus-ring";
import { called, useKit } from "../kit";

useKit({ win_args: {}, help_hover: null, help_open: "made" });

afterEach(() => cleanup());

const f1 = () => window.dispatchEvent(new KeyboardEvent("keydown", { key: "F1", code: "F1", bubbles: true, cancelable: true }));
const asked = () => called().filter((c) => c.name === "help_open").length;
const settle = () => new Promise((r) => setTimeout(r, 0));

test("F1: every window's page has F1's rule from its start, also a window with no screen of its own yet; Help's window puts it in again, which changes nothing (one F1 asks for Help once); the page's end takes the rule and the focus ring's rules out", async () => {
  const seen: Record<string, unknown> = {};
  for (const label of ["find", "help"]) {
    const r = render(App, { label });
    // (the page's rule is in before the screen comes: Help's screen then puts in nothing, and the page's end takes out
    // the rule that is in)
    const first = Symbol.for("autoeq-studio.f1") in window && !r.container.querySelector(".help, .not-built");
    await waitFor(() => {
      if (!r.container.querySelector(label === "help" ? ".help" : ".not-built")) throw new Error("no screen yet");
    });
    const before = asked();
    f1();
    await settle();
    const once = asked() - before;
    r.unmount();
    const ring = ringStats.calls;
    f1();
    await settle();
    seen[label] = { first, once, after: asked() - before - once, ring: ringStats.calls - ring };
  }
  const want = { first: true, once: 1, after: 0, ring: 0 };
  expect(seen).toEqual({ find: want, help: want });
});
