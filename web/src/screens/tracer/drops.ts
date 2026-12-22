// A file dropped on the window: Tauri tells its path (the page's own drop event would give none).

import { listen } from "@tauri-apps/api/event";
import { connected } from "../../lib/api/call";

/** `fn` with the first file of each drop, until the returned function is called. */
export function onFileDrop(label: string, fn: (path: string) => void): () => void {
  if (!connected()) return () => {};
  let live = true;
  const stop = listen<{ paths?: string[] }>(
    "tauri://drag-drop",
    (e) => {
      const path = e.payload.paths?.[0];
      if (live && path) fn(path);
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
