// Which window this page is: its label, as Rust made the window. Outside the app (the page in a browser while
// working on it, the tests) the address says it: ?window=find.

import { isTauri } from "@tauri-apps/api/core";
import { getCurrentWindow } from "@tauri-apps/api/window";

export function windowLabel(search: string = location.search): string {
  if (isTauri()) return getCurrentWindow().label;
  return new URLSearchParams(search).get("window") || "main";
}
