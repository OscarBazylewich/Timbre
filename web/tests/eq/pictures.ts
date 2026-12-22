// The page of Make an EQ's pictures (pictures.html, served by Vite while pictures.mjs takes them): the main window
// over the stand-in of its tests.

import "../../src/theme/tokens.css";
import "../../src/theme/base.css";
import "../../src/theme/controls.css";
import "../../src/theme/focus.css";
import { mount, tick } from "svelte";
import type { GraphViews } from "../../src/lib/api/types/GraphViews.gen";
import { standIn } from "../../src/lib/api/mock";
import { bubbleLayer } from "../../src/lib/ui";
import { Shell } from "../../src/screens/main/shell.svelte";
import Window from "../../src/screens/main/Window.svelte";
import { F, FILES, FILTERS, NOTHING_YET, Studio, told } from "./fixture";
import { giveParts, stand } from "./parts";
import WithParts from "./WithParts.svelte";

export interface Look {
  files?: "none" | "long" | "one";
  views?: Partial<GraphViews>;
  eq?: boolean;
  adjusted?: boolean;
  eqd?: number;
  previews?: string[];
  pin?: boolean;
  marker?: number;
  converted?: boolean;
  simple?: boolean;
}

const LONG = "Sennheiser HD 600 Limited Anniversary Edition with the thick worn velour pads and the balanced cable";

async function show(look: Look = {}): Promise<void> {
  bubbleLayer();
  giveParts();
  const files = look.files === "none" ? NOTHING_YET : structuredClone(FILES);
  if (look.files === "long") {
    files.targets = [`${LONG} target.txt`];
    files.active_target = files.targets[0];
    files.measurements = ["L", "R"].map((side) => ({ name: `${LONG} ${side}.txt`, included: true }));
  }
  if (look.files === "one") files.measurements = [{ name: "IE 900.txt", included: true }];
  const studio = new Studio(files);
  if (look.adjusted) studio.settings = { ...studio.settings, target_adjust: { tilt: -1, bass_gain: 4 } };
  if (look.converted) {
    studio.rig = { ...studio.rig, applied: true, unit: "the 5128", uncertainty: F.map((hz) => 0.4 + 2 * (hz / 20000)) };
  }
  studio.history = Array.from({ length: look.eqd ?? 0 }, () => ({ device: "HD 600", when: 1.79e9 }));
  standIn(studio.handlers(look.simple ? { features: { mode: "simple", on: [], defaults: true, shown: [] } } : {}));
  const shell = new Shell();
  mount(Window, { target: document.body, props: { shell, code: async (screen) => (screen === "eq" ? WithParts : null) } });
  while (shell.eq !== "ready") await new Promise((r) => setTimeout(r, 10));
  const eq = stand.eq!;
  if (look.views) eq.setView(look.views);
  if (look.eq) eq.showEq({ id: "1#1", filters: FILTERS });
  if (look.pin) eq.pins = [{ name: "Oratory", gain: F.map((hz) => (hz < 200 ? 3 : -1)), colour: "var(--g-c4)", shown: true }];
  if (look.marker) eq.marker = look.marker;
  for (const name of look.previews ?? []) {
    const { vals } = { vals: studio.handlers().eq_preview as unknown as (a: { name: string }) => { vals: number[] } };
    await told({ type: "PreviewAdd", key: name, name, kind: "measurement", vals: vals({ name }).vals, body: { name } });
  }
  while (look.eq && !eq.numbers) await new Promise((r) => setTimeout(r, 10));
  await tick();
  await document.fonts.ready;
}
Object.assign(window, { show });
document.documentElement.dataset.ready = "";
