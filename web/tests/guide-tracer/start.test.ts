// The Guide button of the tracer's window (screens\tracer\Window.svelte) and what its Guide asks of Rust
// (lib\guide\steps\tracer\start.ts), over the stand-in session. What it looks like: tests\layout\guide\tracer-steps.

import { cleanup, waitFor } from "@testing-library/svelte";
import { afterEach, beforeAll, expect, test, vi } from "vitest";
import { called } from "../../src/lib/api/mock";
import { bubbleWords, closeBubble } from "../../src/lib/ui/bubbles.svelte";
import { button, key, open, stageSize } from "../tracer/page";
import { STATES } from "../tracer/stand";
import { withSample } from "./session";

beforeAll(async () => {
  stageSize();
  // (the button loads the steps' code at its first click: compiled here, it isn't waited for in a test's own limit)
  await import("../../src/lib/guide/steps/tracer/start");
});
afterEach(() => {
  closeBubble("say");
  cleanup();
  vi.restoreAllMocks();
});

const asked = () => called().map((c) => c.name).filter((name) => /^trace_(keep|sample|put_back|set|curve|edit|line)$/.test(name));
const card = () => document.querySelector(".guide-card");
const NO_GUIDE = "Couldn't open the Guide. Check C:\\Users\\you\\app.log for details.";

test("a second click on Guide while the sample graph opens starts nothing more", async () => {
  const { stand } = await open();
  withSample(stand);
  let go = () => {};
  stand.hold = new Promise((r) => (go = r));
  button("Guide").click();
  button("Guide").click();
  go();
  await waitFor(() => expect(card()).not.toBeNull());
  expect([asked(), document.querySelectorAll(".guide-card").length]).toEqual([["trace_keep", "trace_sample"], 1]);
  await key("Escape");
  await waitFor(() => expect(document.querySelector(".drop")).not.toBeNull());
});

test("Guide clicked again while its sample graph still closes opens a new one", async () => {
  const { stand } = await open();
  withSample(stand);
  button("Guide").click();
  await waitFor(() => expect(card()).not.toBeNull());
  let go = () => {};
  stand.hold = new Promise((r) => (go = r));
  await key("Escape");
  button("Guide").click();
  go();
  await waitFor(() => expect(asked()).toEqual(["trace_keep", "trace_sample", "trace_put_back", "trace_keep", "trace_sample"]));
  await waitFor(() => expect([card() !== null, stand.state.name]).toEqual([true, "Sample graph"]));
  await key("Escape");
  await waitFor(() => expect(stand.state.name).toBe("No image"));
});

test("Guide is off while a picture loads or the automatic read runs", async () => {
  await open({ ...STATES.opened, busy: "read" });
  expect(button("Guide").disabled).toBe(true);
});

test("the tracer's values can't be kept: no sample graph opens, and the window says that the Guide couldn't open", async () => {
  const errors = vi.spyOn(console, "error").mockImplementation(() => {});
  const { stand } = await open();
  withSample(stand).on("trace_keep", () => {
    throw new Error("no");
  });
  button("Guide").click();
  await waitFor(() => expect(bubbleWords("say")).toBe(NO_GUIDE));
  expect([asked(), card(), stand.state.name]).toEqual([["trace_keep", "trace_put_back"], null, "No image"]);
  expect(errors).toHaveBeenCalled();
});

test("the sample graph can't be opened: what was kept is put back, and the window says that the Guide couldn't open", async () => {
  vi.spyOn(console, "error").mockImplementation(() => {});
  const { stand } = await open();
  withSample(stand).on("trace_sample", () => {});
  button("Guide").click();
  await waitFor(() => expect(bubbleWords("say")).toBe(NO_GUIDE));
  expect([asked(), card()]).toEqual([["trace_keep", "trace_sample", "trace_put_back"], null]);
});
