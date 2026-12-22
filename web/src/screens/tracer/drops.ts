// Files dropped on the window: Tauri tells their paths (the page's own drop event would give none).

import { listen } from "@tauri-apps/api/event";
import { connected } from "../../lib/api/call";

/** `fn` with the files of each drop, until the returned function is called. */
export function onFileDrop(label: string, fn: (paths: [string, ...string[]]) => void): () => void {
  if (!connected()) return () => {};
  let live = true;
  const stop = listen<{ paths?: string[] }>(
    "tauri://drag-drop",
    (e) => {
      const [first, ...rest] = e.payload.paths ?? [];
      if (live && first) fn([first, ...rest]);
    },
    // (this window's only: an event reaches every window's page unless told)
    { target: { kind: "Webview", label } },
  );
  stop.catch(() => {});
  return () => {
    live = false;
    stop.then((off) => off()).catch(() => {});
  };
}
