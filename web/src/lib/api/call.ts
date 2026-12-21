// call(): a command of Rust (plan 2.1), typed by the contract's maps (maps.ts). Its struct goes as `args`; an error
// comes back as a StudioError.

import { invoke } from "@tauri-apps/api/core";
import { studioError } from "./errors";
import type { Answer, ArgsOf, CommandName } from "./maps";

// (a half of a UTF-16 pair with no other half: Tauri's channel refuses the whole call with one in it, "unexpected end
// of hex escape" (S2, measured). Typing makes none; code that cuts words by UTF-16 positions can)
const LONE_HALF = /[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/g;

/** `v` with each lone half of a UTF-16 pair in its words (keys too) replaced by U+FFFD, as Rust would read it. */
export function wellFormed<T>(v: T): T {
  if (typeof v === "string") return v.replace(LONE_HALF, "\uFFFD") as T;
  if (Array.isArray(v)) return v.map((x) => wellFormed(x)) as T;
  if (v !== null && typeof v === "object" && Object.getPrototypeOf(v) === Object.prototype) {
    return Object.fromEntries(Object.entries(v).map(([k, x]) => [wellFormed(k), wellFormed(x)])) as T;
  }
  return v;
}

/** The command `name` with its struct; its answer, or a StudioError. */
export async function call<K extends CommandName>(name: K, ...rest: ArgsOf<K>): Promise<Answer<K>> {
  try {
    return (await invoke(name, { args: wellFormed(rest[0] ?? {}) })) as Answer<K>;
  } catch (e) {
    throw studioError(e, name);
  }
}

/** Is the page in the app (or in a test that stands in for it), where commands and events reach Rust? */
export function connected(): boolean {
  const internals = (window as { __TAURI_INTERNALS__?: { invoke?: unknown } }).__TAURI_INTERNALS__;
  return typeof internals?.invoke === "function";
}
