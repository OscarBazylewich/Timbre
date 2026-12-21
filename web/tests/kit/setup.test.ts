// The kit in every page test (TS-B23): vite.config.ts's page project runs tests\kit\setup.ts before each file. This
// file doesn't call useKit, as most screens' tests won't.

import { expect, test } from "vitest";
import { call } from "../../src/lib/api/call";
import { kitEnd, kitStart } from "./kit";

test(
  "kit: a page test that doesn't call useKit has Rust stood in for too: a command that nobody gave a stand-in fails " +
    "the test at its end, also when the page caught its error and went on",
  async () => {
    // (as message() asks where to put a message: the page goes on without the answer)
    const idle = await call("app_idle_ms").catch(() => 0);
    let end = "";
    try {
      kitEnd();
    } catch (e) {
      end = (e as Error).message;
    }
    // (a new start, so the setup file's own end of this test finds nothing)
    kitStart();
    expect({ idle, end }).toEqual({
      idle: 0,
      end: "A command with no stand-in was called (give it one with useKit or also): app_idle_ms",
    });
  },
);
