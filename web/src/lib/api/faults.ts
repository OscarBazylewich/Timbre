// A page's faults go to the app's log (rust\app\src\faults.rs): in the installed app nobody sees the page's console,
// and the words on screen send you to app.log for the details ("Check ... for details.", SH-WN-10). They go as the
// event page-fault, which Rust hears; its payload has its type here, not in Rust's tables of the contract.

import { windowLabel } from "../../window-label";
import { StudioError, studioError } from "./errors";
import { tellAll } from "./events";

export interface PageFault {
  /** The window whose page it is, by its label. */
  window: string;
  /** What went wrong, in words: "Couldn't open Make an EQ". */
  what: string;
  /** The error with its stack. */
  error: string;
}

declare module "./maps" {
  interface Events {
    "page-fault": PageFault;
  }
}

/** An error with all that is known of it: its words and its stack, and the command it came from. */
export function details(e: unknown): string {
  const { words } = studioError(e, "");
  const stack = e instanceof Error ? (e.stack ?? "") : "";
  const text = stack.includes(words) ? stack : [words, stack].filter(Boolean).join("\n");
  return e instanceof StudioError && e.command ? `${text}\n(the command ${e.command})` : text;
}

// (the same fault again, as one in each redraw, is told once per page: it would fill the log)
const told = new Set<string>();

function tell(what: string, error: string): void {
  const once = `${what}\n${error}`;
  if (told.has(once)) return;
  told.add(once);
  tellAll("page-fault", { window: windowLabel(), what, error });
}

/** A fault that was caught: `what` went wrong, with its error, to app.log. */
export function fault(what: string, e: unknown): void {
  console.error(e);
  tell(what, details(e));
}

/** Every fault of this page that nothing caught goes to app.log, until the returned function is called. */
export function watchFaults(): () => void {
  const thrown = (e: ErrorEvent) => {
    // (the engine's own notice that a size changed again while sizes were read: no fault)
    if (e.message.startsWith("ResizeObserver loop")) return;
    tell("A fault nothing caught", e.error ? details(e.error) : `${e.message} (${e.filename}:${e.lineno}:${e.colno})`);
  };
  const rejected = (e: PromiseRejectionEvent) => tell("A promise's fault nothing caught", details(e.reason));
  window.addEventListener("error", thrown);
  window.addEventListener("unhandledrejection", rejected);
  return () => {
    window.removeEventListener("error", thrown);
    window.removeEventListener("unhandledrejection", rejected);
  };
}
