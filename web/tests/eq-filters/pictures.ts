// The page of the filters editor's pictures (pictures.html, served by Vite while pictures.mjs takes them).

import "../../src/theme/tokens.css";
import "../../src/theme/base.css";
import "../../src/theme/controls.css";
import "../../src/theme/focus.css";
import { mount, tick } from "svelte";
import { standIn } from "../../src/lib/api/mock";
import { bubbleLayer } from "../../src/lib/ui";
import { editingOf } from "../../src/screens/eq/filters/editing.svelte";
import { Shell } from "../../src/screens/main/shell.svelte";
import Window from "../../src/screens/main/Window.svelte";
import { Studio } from "../eq/fixture";
import { giveParts, stand } from "../eq/parts";
import WithParts from "../eq/WithParts.svelte";
import { handlersOf, many, PARTS, TEN } from "./fixture";

export interface Look {
  /** how many filters (10: demo I's); none: no EQ */
  filters?: number;
  /** the fold open */
  open?: boolean;
  /** the graph column scrolled to its end */
  scrolled?: boolean;
  off?: number;
  undo?: boolean;
}

async function show(look: Look): Promise<void> {
  bubbleLayer();
  giveParts(PARTS);
  standIn(handlersOf(new Studio()));
  const shell = new Shell();
  mount(Window, { target: document.body, props: { shell, code: async (screen) => (screen === "eq" ? WithParts : null) } });
  while (shell.eq !== "ready") await new Promise((r) => setTimeout(r, 10));
  const eq = stand.eq!;
  const n = look.filters;
  if (n !== undefined) {
    const filters = (n === 10 ? TEN : many(n)).map((f, i) => ({ ...f, enabled: i + 1 !== look.off }));
    eq.showEq({ id: "1#1", filters });
    while (!eq.numbers) await new Promise((r) => setTimeout(r, 10));
  }
  await tick();
  if (look.open) document.querySelector<HTMLDetailsElement>("[data-guide='filters-fold']")!.open = true;
  if (look.undo) editingOf(eq).undoChanges = () => {};
  await tick();
  if (look.scrolled) document.querySelector(".stage")!.scrollTop = 1e4;
  await document.fonts.ready;
}
Object.assign(window, { show });
document.documentElement.dataset.ready = "";
