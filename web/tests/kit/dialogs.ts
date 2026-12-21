// Dialogs answered by themselves and recorded, so no test opens a window of Windows' or waits for a click
// (tests\helpers\dialogs.py's successor, TS-A088, TS-B23):
// - Windows' own dialogs, through tauri-plugin-dialog: the file pickers (open, open many, a folder, save) are
//   cancelled; a message box answers OK, a Yes / No question Yes, an OK / Cancel question OK. Each is recorded as
//   [kind, its title or words].
// - The page's own dialogs (lib\ui\Dialog.svelte: a <dialog> that opens) are recorded as ["dialog", its title] as
//   they open, and stay open for the test unless it gave an answer: the words of the button to press.
// A test gives its own answer with dialogs.answer(kind, value), kept until the test ends.

export type Asked = [kind: string, text: string];

const asked: Asked[] = [];
const answers = new Map<string, unknown>();

/** The kind of a native dialog, from tauri-plugin-dialog's command and options. */
function kindOf(cmd: string, args: Record<string, unknown>): string {
  if (cmd === "plugin:dialog|open") {
    const o = (args.options ?? {}) as { directory?: boolean; multiple?: boolean };
    return o.directory ? "folder" : o.multiple ? "open many" : "open";
  }
  if (cmd === "plugin:dialog|save") return "save";
  if (cmd === "plugin:dialog|message") {
    return args.buttons === "YesNo" ? "ask" : args.buttons === "OkCancel" ? "confirm" : "message";
  }
  return cmd;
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
   * paths or null), "message", "ask", "confirm" (a button's words: "Ok", "Yes", "No", "Cancel"), "dialog" or
   * "dialog:<its title>" (the words of the button to press). */
  answer(kind: string, value: unknown): void {
    answers.set(kind, value);
  },

  /** A native dialog's command: recorded and answered. */
  native(cmd: string, args: Record<string, unknown>): unknown {
    const kind = kindOf(cmd, args);
    const o = (args.options ?? {}) as { title?: string };
    asked.push([kind, String(cmd === "plugin:dialog|message" ? args.message : (o.title ?? ""))]);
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
