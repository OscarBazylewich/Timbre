// A website's picture asked for from a window (Find…, Other measurements): what that window says.

import { emit } from "@tauri-apps/api/event";
import { waitFor } from "@testing-library/svelte";
import { expect, test, vi } from "vitest";
import { also, called, cmdError } from "../kit";
import { TIMED_OUT_MS, hearsTimeLimit, traceFromWebsite } from "../../src/screens/wait/ask";
import { WORDS } from "./words";

const bubbles = vi.hoisted(() => ({ tell: vi.fn() }));
vi.mock("../../src/lib/ui/bubbles.svelte", async (whole) => ({ ...(await whole<object>()), tell: bubbles.tell }));

const asker = () => {
  const said: unknown[][] = [];
  return { from: "find", say: (...a: unknown[]) => void said.push(a), said };
};

test("website flow: the wait of an entry is asked for with what the window adds; words for its line are said there, a “do this first” or an error at the button", async () => {
  const find = asker();
  const at = document.createElement("button");
  bubbles.tell.mockClear();
  also({ wait_start: { then: "started", window: WORDS } });
  await traceFromWebsite(find, "s1", "target", at);
  const quiet = [find.said.length, bubbles.tell.mock.calls.length];
  also({ wait_start: { then: "line", words: "In the line" } });
  await traceFromWebsite(find, "s1", undefined, at);
  also({ wait_start: { then: "bubble", words: "Save your curves first" } });
  await traceFromWebsite(find, "s1", undefined, at);
  also({
    wait_start: () => {
      throw cmdError("words", "No browser");
    },
  });
  await traceFromWebsite(find, "s1", undefined, at);
  expect([quiet, find.said, bubbles.tell.mock.calls, called()[0].args]).toEqual([
    [0, 0],
    [["In the line"]],
    [[at, "Save your curves first"], [at, "No browser"]],
    { id: "s1", as: "target", from: "find" },
  ]);
});

test("website flow: the time limit of the wait is said in the window that asked, for a minute, until it goes", async () => {
  const find = asker();
  const stop = hearsTimeLimit(find);
  const news = { got: "timeout", from: "find", words: "Timed out after 10 minutes without a screenshot. Select the entry again." };
  await emit("wait", { ...news, from: "measurements" });
  await emit("wait", { got: "picture", from: "find", name: "Gate" });
  await emit("wait", news);
  await waitFor(() => expect(find.said).toEqual([[news.words, TIMED_OUT_MS]]));
  stop();
  await emit("wait", news);
  expect([find.said.length, TIMED_OUT_MS]).toEqual([1, 60_000]);
});
