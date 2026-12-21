// Rust stood in for, for the page's tests (tests\kit) and for a screen looked at in a browser without the app: each
// command answered by its stand-in, each event kept in this page (Tauri's own mock of its channel, mockIPC).

import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import type { ErrorKind } from "./errors";
import type { Answer, Args, CommandName } from "./maps";

/** A command's stand-in: its answer, or a function of its struct that answers (or throws a cmdError()). */
export type Handler<K extends CommandName> = Answer<K> | ((args: Args<K>) => Answer<K> | Promise<Answer<K>>);
export type Handlers = { [K in CommandName]?: Handler<K> };

export interface StandInOptions {
  /** A command of a plugin ("plugin:dialog|open", its options as `args`). */
  plugin?: (cmd: string, args: Record<string, unknown>) => unknown;
  /** A command that has no stand-in (the default: it fails with words that name it). */
  unmocked?: (cmd: string, args: unknown) => unknown;
}

/** A command called while Rust was stood in for. */
export interface Called {
  name: string;
  args: unknown;
}

let handlers = new Map<string, unknown>();
let options: StandInOptions = {};
let calls: Called[] = [];
let active = false;

/** What Rust answers a failed command with (CmdError, plan 2.3): throw it from a stand-in. */
export function cmdError(kind: ErrorKind, words: string): { kind: ErrorKind; words?: string; field?: string } {
  return kind === "missing" ? { kind, field: words } : { kind, words };
}

/** Words that name a command with no stand-in. */
export function unmockedWords(cmd: string): string {
  return `No stand-in for the command "${cmd}"`;
}

// (an answer goes through JSON, as Rust's does: each call gets its own copy, and what JSON can't hold is gone)
function asSent(v: unknown): unknown {
  return v === undefined ? null : JSON.parse(JSON.stringify(v));
}

async function answer(cmd: string, payload: unknown): Promise<unknown> {
  const args = payload !== null && typeof payload === "object" && "args" in payload ? payload.args : payload;
  calls.push({ name: cmd, args });
  if (cmd.startsWith("plugin:")) {
    if (options.plugin) return asSent(await options.plugin(cmd, (payload ?? {}) as Record<string, unknown>));
  } else if (handlers.has(cmd)) {
    const h = handlers.get(cmd);
    return asSent(typeof h === "function" ? await (h as (a: unknown) => unknown)(args) : h);
  }
  if (options.unmocked) return asSent(await options.unmocked(cmd, args));
  throw cmdError("internal", unmockedWords(cmd));
}

/** Rust stood in for in this page from now: `stand` answers its commands (more with also()), events stay in this
 * page. Until standInOff(). */
export function standIn(stand: Handlers = {}, opts: StandInOptions = {}): void {
  handlers = new Map(Object.entries(stand));
  options = opts;
  calls = [];
  active = true;
  mockIPC(answer, { shouldMockEvents: true });
}

/** More stand-ins, or other answers for commands that have one. */
export function also(stand: Handlers): void {
  for (const [k, v] of Object.entries(stand)) handlers.set(k, v);
}

/** The commands called since standIn(), in order. */
export function called(): readonly Called[] {
  return calls;
}

export function standingIn(): boolean {
  return active;
}

export function standInOff(): void {
  if (!active) return;
  active = false;
  handlers = new Map();
  options = {};
  clearMocks();
}
