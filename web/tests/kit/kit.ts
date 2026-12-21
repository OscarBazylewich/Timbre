// The page tests' stand-in for Rust (TS-B23): in each test, the commands it gave stand-ins answer; a command with none
// fails the test at its end, also when the page caught the error and went on; Windows' dialogs never open (dialogs.ts).

import { afterEach, beforeEach } from "vitest";
import { cmdError, standIn, standInOff, unmockedWords, type Handlers } from "../../src/lib/api/mock";
import { dialogs } from "./dialogs";
import { dialogMethods } from "./jsdom";

const missed: string[] = [];

/** Rust stood in for in each test of the file that calls this (at its top): `stand` answers its commands, also()
 * adds more in a test. A command with no stand-in fails its test. (Every page test has the kit with no commands
 * already: setup.ts.) */
export function useKit(stand: Handlers = {}): void {
  beforeEach(() => kitStart(stand));
  afterEach(() => kitEnd());
}

/** A test's start: Rust stood in for by `stand`, nothing asked yet. */
export function kitStart(stand: Handlers = {}): void {
  dialogMethods();
  missed.length = 0;
  dialogs.reset();
  standIn(stand, {
    plugin: (cmd, args) => {
      if (cmd.startsWith("plugin:dialog|")) return dialogs.native(cmd, args);
      missed.push(cmd);
      throw cmdError("internal", unmockedWords(cmd));
    },
    unmocked: (cmd) => {
      missed.push(cmd);
      throw cmdError("internal", unmockedWords(cmd));
    },
  });
}

/** A test's end: the stand-in gone; throws (the test fails) when a command had no stand-in. */
export function kitEnd(): void {
  standInOff();
  dialogs.stop();
  const names = [...new Set(missed)];
  missed.length = 0;
  if (names.length) {
    throw new Error(`A command with no stand-in was called (give it one with useKit or also): ${names.join(", ")}`);
  }
}
