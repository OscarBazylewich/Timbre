// The commands and events the page kit itself uses, in the contract's maps (maps.ts). The studio's generated files
// will describe them too (window.gen.ts for app_idle_ms, plan 2.7; the event of S2's focus ring): a second
// description of the same type is allowed, a different one is an error that names both, so these lines go when the
// generated ones come.

declare module "./maps" {
  interface Commands {
    /** How long since the last key or mouse use in any program (Windows' GetLastInputInfo), in ms: where a message
     * goes. */
    app_idle_ms: { args: Record<string, never>; answer: number };
  }
  interface Events {
    /** A mouse press in a window of the app (each page tells the others, `from` naming the page) or on a title bar
     * (Rust tells them all, with nothing): every page forgets that the keys were in use (spikes\S2-webview2\
     * DECISION.md, the focus ring). */
    "pointer-pressed": { from: string } | null;
  }
}

export {};
