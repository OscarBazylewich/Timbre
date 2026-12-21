// A command's error as the page gets it (plan 2.3). Rust answers a failed command with its CmdError,
// `{ kind, words }` (`{ kind: "missing", field }` for a part the page left out); the page shows `words` where
// 1.7.17 shows them: a box titled with the command, a "do this first" bubble, a window's message line, the main
// window's message, or a gray line. Anything else a call can throw (Tauri's own refusal of a command, the page outside
// the app) is an internal error with its own words.

export type ErrorKind = "words" | "offline" | "busy" | "missing" | "internal";

const KINDS: readonly ErrorKind[] = ["words", "offline", "busy", "missing", "internal"];

export class StudioError extends Error {
  readonly kind: ErrorKind;
  /** what the page shows */
  readonly words: string;
  /** the command that failed */
  readonly command: string;

  constructor(kind: ErrorKind, words: string, command = "") {
    super(words);
    this.name = "StudioError";
    this.kind = kind;
    this.words = words;
    this.command = command;
  }
}

/** Whatever a call of `command` threw, as a StudioError. */
export function studioError(e: unknown, command: string): StudioError {
  if (e instanceof StudioError) return e;
  if (e !== null && typeof e === "object" && "kind" in e) {
    const { kind, words, field } = e as { kind: unknown; words?: unknown; field?: unknown };
    if (kind === "missing" && typeof field === "string") return new StudioError("missing", `Missing ${field}`, command);
    if (KINDS.includes(kind as ErrorKind) && typeof words === "string") {
      return new StudioError(kind as ErrorKind, words, command);
    }
  }
  const words = e instanceof Error ? e.message : typeof e === "string" ? e : JSON.stringify(e) ?? String(e);
  return new StudioError("internal", words, command);
}
