// The page of EQ method's and Adjust the target's pictures (pictures.html, served by Vite while pictures.mjs takes
// them), over the stand-in of their tests.

import "../../src/theme/tokens.css";
import "../../src/theme/base.css";
import "../../src/theme/controls.css";
import "../../src/theme/focus.css";
import { mount, tick } from "svelte";
import { standIn } from "../../src/lib/api/mock";
import type { AppState } from "../../src/lib/api/types/AppState.gen";
import { bubbleLayer } from "../../src/lib/ui";
import Adjust from "../../src/screens/adjust/Window.svelte";
import Method from "../../src/screens/eq/method/Method.svelte";
import { runsOf } from "../../src/screens/eq/method/runs.svelte";
import { Shell } from "../../src/screens/main/shell.svelte";
import Window from "../../src/screens/main/Window.svelte";
import { giveParts, stand } from "../eq/parts";
import WithParts from "../eq/WithParts.svelte";
import { settle } from "./settle";
import { MethodStudio, peak, profileRow, RESULT } from "./studio";

export interface Look {
  window?: "adjust";
  hand?: boolean;
  settings?: Record<string, unknown>;
  app?: string;
  profiles?: boolean;
  /** an EQ made by hand, or a calculated one, on the page */
  eq?: "manual" | "run";
  nothing?: boolean;
}

const studio = new MethodStudio();

async function show(look: Look = {}): Promise<void> {
  bubbleLayer();
  giveParts({ method: async () => ({ default: Method as never }) });
  if (look.app) {
    const app = studio.state().eq_apps.find((a) => a.key === look.app)!;
    studio.with({ eq_app: app.key, "best_fit.layout": app.layout });
  }
  if (look.settings) studio.with(look.settings);
  if (look.nothing) studio.files.measurements = [];
  if (look.profiles) studio.profiles = [profileRow("a", "HD 600 quiet", "Headphones, Speakers"), profileRow("b", "Late evening")];
  const ui = { graph: { view: "abs", y: "auto", channels: false, hidden: [] }, make_way: look.hand ? "hand" : "auto" };
  standIn({ ...studio.handlersNow({ ui } as unknown as Partial<AppState>), win_close: null });
  if (look.window === "adjust") {
    mount(Adjust, { target: document.body });
    await settle();
  } else {
    const shell = new Shell();
    mount(Window, { target: document.body, props: { shell, code: async (screen) => (screen === "eq" ? WithParts : null) } });
    while (shell.eq !== "ready") await new Promise((r) => setTimeout(r, 10));
    const runs = runsOf(stand.eq!);
    if (look.eq === "run") runs.finished(RESULT, false);
    if (look.eq === "manual") runs.begin({ filters: [peak(1000, 3), peak(90, -4)], source: "from scratch" });
    while (!document.querySelector(".eq-method")) await new Promise((r) => setTimeout(r, 10));
    await new Promise((r) => setTimeout(r, 200)); // (the automatic values are in the settings)
  }
  await tick();
  await document.fonts.ready;
}
Object.assign(window, { show, studio });
document.documentElement.dataset.ready = "";
