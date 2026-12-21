// The page's calls to Rust (src\lib\api): a command's struct goes as `args` and its answer comes back; Rust's error
// comes back as the words the page shows; events reach every window; and in the page's tests Rust is stood in for,
// where a command with no stand-in fails the test (TS-B23).

import { afterEach, expect, test } from "vitest";
import { call, wellFormed } from "../../src/lib/api/call";
import { StudioError } from "../../src/lib/api/errors";
import { on, tellAll } from "../../src/lib/api/events";
import { called, cmdError, standInOff, type Handlers } from "../../src/lib/api/mock";
import "../../src/lib/api/kit-contract";
import { kitEnd, kitStart } from "./kit";

/** call() for commands the contract doesn't have (stand-ins made up for these tests). */
const anyCall = call as unknown as (name: string, args?: unknown) => Promise<unknown>;
const stand = (h: Record<string, unknown>) => kitStart(h as Handlers);

afterEach(() => standInOff());

/** What a call threw, as [kind, words]. */
async function failure(p: Promise<unknown>): Promise<[string, string] | "answered"> {
  try {
    await p;
    return "answered";
  } catch (e) {
    return e instanceof StudioError ? [e.kind, e.words] : ["not a StudioError", String(e)];
  }
}

test("api: a command's struct goes to Rust as args and its answer comes back; a command with no input sends an empty one", async () => {
  stand({ echo: (a: { text: string }) => ({ got: a.text, n: 2 }) });
  const answer = await anyCall("echo", { text: "Truthear Gate" });
  const idle = await failure(call("app_idle_ms"));
  expect({ answer, calls: called().map((c) => [c.name, c.args]), idle }).toEqual({
    answer: { got: "Truthear Gate", n: 2 },
    calls: [
      ["echo", { text: "Truthear Gate" }],
      ["app_idle_ms", {}],
    ],
    idle: ["internal", 'No stand-in for the command "app_idle_ms"'],
  });
  expect(() => kitEnd()).toThrow("app_idle_ms");
});

test(
  "api: Rust's error comes back as the words the page shows: its own words, Offline, Busy, a missing part " +
    "(\"Missing settings\") and a fault of the code; Tauri's own refusal and a page outside the app are faults with " +
    "their words",
  async () => {
    stand({
      own: () => {
        throw cmdError("words", "Enter a target name");
      },
      offline: () => {
        throw cmdError("offline", "Downloads: Offline. Untick Offline in Settings to download.");
      },
      busy: () => {
        throw cmdError("busy", "Another EQ calculation is already in progress");
      },
      missing: () => {
        throw cmdError("missing", "settings");
      },
      fault: () => {
        throw cmdError("internal", "Couldn't read the curves. Check C:\\x\\app.log for details.");
      },
      refused: () => {
        throw "command refused not allowed by the capabilities";
      },
    });
    const got = [];
    for (const name of ["own", "offline", "busy", "missing", "fault", "refused"]) got.push(await failure(anyCall(name)));
    kitEnd();
    got.push(await failure(anyCall("own"))); // (no stand-in at all: the page in a browser)
    expect(got).toEqual([
      ["words", "Enter a target name"],
      ["offline", "Downloads: Offline. Untick Offline in Settings to download."],
      ["busy", "Another EQ calculation is already in progress"],
      ["missing", "Missing settings"],
      ["internal", "Couldn't read the curves. Check C:\\x\\app.log for details."],
      ["internal", "command refused not allowed by the capabilities"],
      ["internal", expect.stringContaining("invoke")],
    ]);
  },
);

test("api: a lone half of a UTF-16 pair in a command's words (its keys too) goes to Rust as U+FFFD; a whole pair goes as it is", async () => {
  stand({ echo: (a: unknown) => a });
  const lone = "a\uD83Db";
  const sent = await anyCall("echo", { name: lone, list: [`x\uDE00`, "😀"], [`k\uD83D`]: 1, n: 3, none: null });
  expect({ sent, plain: wellFormed("Tilt 😀 −1"), end: wellFormed("\uD83D") }).toEqual({
    sent: { name: "a\uFFFDb", list: ["x\uFFFD", "😀"], "k\uFFFD": 1, n: 3, none: null },
    plain: "Tilt 😀 −1",
    end: "\uFFFD",
  });
});

test("api: a stand-in's answer comes as Rust's would, through JSON: a copy each time, and undefined as null", async () => {
  const kept = { rows: [1, 2], gone: undefined as unknown };
  stand({ rows: kept, nothing: () => undefined });
  const first = (await anyCall("rows")) as { rows: number[] };
  first.rows.push(3);
  expect({ again: await anyCall("rows"), nothing: await anyCall("nothing"), kept }).toEqual({
    again: { rows: [1, 2] },
    nothing: null,
    kept: { rows: [1, 2], gone: undefined },
  });
});

test("api: an event reaches its listener in this window (one this page told every window too) until it stops listening", async () => {
  stand({});
  const seen: unknown[] = [];
  const stop = on("pointer-pressed", (p) => seen.push(p));
  await Promise.resolve();
  tellAll("pointer-pressed", { from: "find" });
  await new Promise((r) => setTimeout(r, 0));
  stop();
  tellAll("pointer-pressed", null);
  await new Promise((r) => setTimeout(r, 0));
  expect(seen).toEqual([{ from: "find" }]);
});

test("api: outside the app nothing comes and nothing goes, and no error is thrown", async () => {
  standInOff();
  const seen: unknown[] = [];
  const stop = on("pointer-pressed", (p) => seen.push(p));
  expect(() => tellAll("pointer-pressed", null)).not.toThrow();
  await new Promise((r) => setTimeout(r, 0));
  stop();
  expect(seen).toEqual([]);
});

test(
  "page tests: a command with no stand-in fails the test at its end, also when the page caught its error and " +
    "went on; one with a stand-in doesn't, nor does a test that called nothing",
  async () => {
    stand({});
    await anyCall("eq_open").catch(() => "the page went on");
    let ended = "";
    try {
      kitEnd();
    } catch (e) {
      ended = String(e);
    }
    stand({ app_idle_ms: 5 });
    const idle = await call("app_idle_ms");
    expect(() => kitEnd()).not.toThrow();
    stand({});
    expect(() => kitEnd()).not.toThrow();
    expect({ ended, idle }).toEqual({
      ended: "Error: A command with no stand-in was called (give it one with useKit or also): eq_open",
      idle: 5,
    });
  },
);
