// Dialogs answered by themselves and recorded, so no test opens a window of Windows' or waits for a click
// (tests\helpers\dialogs.py's successor, TS-A088, TS-B23):
// - Windows' own dialogs, through tauri-plugin-dialog: the file pickers (open, open many, a folder, save) are
//   cancelled; a message box answers OK, a Yes / No question Yes, an OK / Cancel question OK. A button with words of
//   its own (okLabel, cancelLabel) answers with its words, as Windows does. Each is recorded as [kind, its title or
//   words]: "ask" or "confirm" by the function that asked, "message" for a message box.
// - The page's own dialogs (lib\ui\Dialog.svelte: a <dialog> that opens) are recorded as ["dialog", its title] as
//   they open, and stay open for the test unless it gave an answer: the words of the button to press.
// A test gives its own answer with dialogs.answer(kind, value), kept until the test ends.

export type Asked = [kind: string, text: string];

const asked: Asked[] = [];
const answers = new Map<string, unknown>();

/** The kind of a file picker, from tauri-plugin-dialog's command and options. */
function kindOf(cmd: string, args: Record<string, unknown>): string {
  if (cmd === "plugin:dialog|open") {
    const o = (args.options ?? {}) as { directory?: boolean; multiple?: boolean };
    return o.directory ? "folder" : o.multiple ? "open many" : "open";
  }
  if (cmd === "plugin:dialog|save") return "save";
  return cmd;
}

/** A message box or a question as tauri-plugin-dialog 2.9.0 sends it (its buttons: MessageDialogButtons). `words`
 * are what its buttons say and answer with; `roles` the words a test names them by, in the same order: Windows' own
 * (Ok, Cancel, Yes, No), or those the asking function fills in (ask's Yes and No, confirm's Ok and Cancel). */
interface Question {
  kind: "message" | "ask" | "confirm";
  words: string[];
  roles: string[];
}

const YES_NO_CANCEL = ["Yes", "No", "Cancel"];

// (ask and confirm send the same buttons when both have words of their own: which one asked is read from the call
// stack, which runs from it to the stand-in without a pause; else from the words they fill in, ask's Yes and No.
// The engine (V8) keeps 10 calls of a stack unless told, and the asking function is the ninth from here)
function askedBy(ok: string, cancel: string): "ask" | "confirm" {
  const v8 = Error as ErrorConstructor & { stackTraceLimit?: number };
  const limit = v8.stackTraceLimit;
  v8.stackTraceLimit = 40;
  const stack = new Error().stack ?? "";
  v8.stackTraceLimit = limit;
  const by = /^\s*at (ask|confirm)\d* \(.*plugin-dialog/m.exec(stack);
  if (by) return by[1] as "ask" | "confirm";
  return ok === "Yes" || cancel === "No" ? "ask" : "confirm";
}

function questionOf(buttons: unknown): Question {
  const same = (kind: Question["kind"], words: string[]): Question => ({ kind, words, roles: words });
  if (buttons === undefined || buttons === null || buttons === "Ok") return same("message", ["Ok"]);
  if (buttons === "OkCancel") return same("confirm", ["Ok", "Cancel"]);
  if (buttons === "YesNo") return same("ask", ["Yes", "No"]);
  if (buttons === "YesNoCancel") return same("ask", YES_NO_CANCEL);
  const own = buttons as { OkCustom?: string; OkCancelCustom?: [string, string]; YesNoCancelCustom?: string[] };
  if (typeof own.OkCustom === "string") return { kind: "message", words: [own.OkCustom], roles: ["Ok"] };
  if (own.OkCancelCustom) {
    const kind = askedBy(...own.OkCancelCustom);
    return { kind, words: [...own.OkCancelCustom], roles: kind === "ask" ? ["Yes", "No"] : ["Ok", "Cancel"] };
  }
  if (own.YesNoCancelCustom) return { kind: "ask", words: [...own.YesNoCancelCustom], roles: YES_NO_CANCEL };
  throw new Error(`a message box with buttons the kit doesn't know: ${JSON.stringify(buttons)}`);
}

/** The words `q` answers with when the button `answer` names is pressed (its own words, or Windows' word for it). */
function pressed(q: Question, answer: unknown, text: string): string {
  if (typeof answer === "string") {
    if (q.words.includes(answer)) return answer;
    const i = q.roles.indexOf(answer);
    if (i >= 0) return q.words[i];
  }
  throw new Error(`the ${q.kind} "${text}" has no button ${JSON.stringify(answer)} (its buttons: ${q.words.join(", ")})`);
}

const DEFAULTS: Record<string, unknown> = {
  open: null,
  "open many": null,
  folder: null,
  save: null,
  message: "Ok",
  ask: "Yes",
  confirm: "Ok",
};

let watch: MutationObserver | null = null;
const seen = new WeakSet<HTMLDialogElement>();

function opened(d: HTMLDialogElement): void {
  if (!d.hasAttribute("open")) {
    seen.delete(d);
    return;
  }
  if (seen.has(d)) return;
  seen.add(d);
  const title = d.getAttribute("aria-label") ?? "";
  asked.push(["dialog", title]);
  const press = answers.get(`dialog:${title}`) ?? answers.get("dialog");
  if (typeof press !== "string") return;
  // (once its buttons are drawn: the dialog opens before its parts)
  queueMicrotask(() => {
    const b = [...d.querySelectorAll("button")].find((x) => x.textContent?.trim() === press);
    if (!b) throw new Error(`the dialog "${title}" has no button "${press}"`);
    b.click();
  });
}

export const dialogs = {
  /** What was asked since the test began, in order. */
  asked: asked as readonly Asked[],

  /** The answer to every `kind` asked from now until the test ends: "open", "open many", "folder", "save" (a path,
   * paths or null), "message", "ask", "confirm" (the button to press: "Ok", "Yes", "No", "Cancel", or a button's
   * own words), "dialog" or "dialog:<its title>" (the words of the button to press). */
  answer(kind: string, value: unknown): void {
    answers.set(kind, value);
  },

  /** A native dialog's command: recorded and answered. */
  native(cmd: string, args: Record<string, unknown>): unknown {
    if (cmd === "plugin:dialog|message") {
      const q = questionOf(args.buttons);
      const text = String(args.message);
      asked.push([q.kind, text]);
      return pressed(q, answers.has(q.kind) ? answers.get(q.kind) : DEFAULTS[q.kind], text);
    }
    const kind = kindOf(cmd, args);
    const o = (args.options ?? {}) as { title?: string };
    asked.push([kind, String(o.title ?? "")]);
    if (answers.has(kind)) return answers.get(kind);
    if (kind in DEFAULTS) return DEFAULTS[kind];
    throw new Error(`no answer for ${cmd}`);
  },

  /** A new test: nothing asked, the usual answers, the page's dialogs watched. */
  reset(): void {
    asked.length = 0;
    answers.clear();
    watch?.disconnect();
    watch = new MutationObserver((records) => {
      for (const r of records) {
        if (r.target instanceof HTMLDialogElement) opened(r.target);
        for (const n of r.addedNodes) {
          if (!(n instanceof Element)) continue;
          if (n instanceof HTMLDialogElement) opened(n);
          n.querySelectorAll("dialog").forEach(opened);
        }
      }
    });
    watch.observe(document, { subtree: true, childList: true, attributes: true, attributeFilter: ["open"] });
  },

  stop(): void {
    watch?.disconnect();
    watch = null;
  },
};
