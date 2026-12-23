// The page of Your result's pictures (pictures.html, served by Vite while pictures.mjs takes them), over the stand-in
// of its tests.

import "../../src/theme/tokens.css";
import "../../src/theme/base.css";
import "../../src/theme/controls.css";
import "../../src/theme/focus.css";
import { mount, tick } from "svelte";
import { standIn } from "../../src/lib/api/mock";
import type { AppState } from "../../src/lib/api/types/AppState.gen";
import type { Message } from "../../src/lib/api/types/Message.gen";
import { bubbleLayer } from "../../src/lib/ui";
import Filters from "../../src/screens/eq/filters/Filters.svelte";
import Method from "../../src/screens/eq/method/Method.svelte";
import { runsOf } from "../../src/screens/eq/method/runs.svelte";
import Result from "../../src/screens/eq/result/Result.svelte";
import { Shell } from "../../src/screens/main/shell.svelte";
import Window from "../../src/screens/main/Window.svelte";
import { FILES } from "../eq/fixture";
import { giveParts, stand } from "../eq/parts";
import WithParts from "../eq/WithParts.svelte";
import { settle } from "../eq-method/settle";
import { peak } from "../eq-method/studio";
import { device, MENU, OTHER_RUN, profile, ResultStudio, RUN } from "./studio";

export interface Look {
  /** the EQs on the page, the last one shown */
  eqs?: ("run" | "other" | "manual" | "empty")[];
  edited?: boolean;
  long?: boolean;
  nothing?: boolean;
  noFormat?: boolean;
  saved?: boolean;
  history?: boolean;
  /** Your EQ app is Equalizer APO */
  apo?: boolean;
  /** a calculation goes on */
  running?: boolean;
}

const LONG = "Truthear x Crinacle Zero Red (Wide Bore Tips) (L800 IEM)";
const LONG_TARGET = "Diffuse field 5128 -1dB per octave (AutoEq)";

async function show(look: Look = {}): Promise<void> {
  bubbleLayer();
  const load = (code: unknown) => async () => ({ default: code as never });
  giveParts({ method: load(Method), result: load(Result), filters: load(Filters) });
  const files = structuredClone(FILES);
  if (look.nothing) files.measurements = [];
  const studio = new ResultStudio(files).with({ "auto.enabled": false, "export.apo": !look.noFormat });
  if (look.apo) studio.with({ eq_app: "apo" });
  if (look.long) {
    studio.menu = {
      ...MENU,
      devices: [device("s", "Speakers (Realtek(R) High Definition Audio, the second output of the dock)", "active")],
      update_on: [profile("l", `${LONG} to ${LONG_TARGET} - 10 filters`.slice(0, 80), ["Speakers (Realtek(R) High Definition Audio)", "TV"])],
    };
  }
  const run = look.long ? { ...RUN, device: LONG, target_name: LONG_TARGET } : RUN;
  if (look.saved) studio.saved = ["HD 600 to Harman 2018 - 5 filters - filters.txt"];
  const ui = { graph: { view: "abs", y: "auto", channels: false, hidden: [] }, make_way: "auto" };
  standIn(studio.handlersNow({ ui } as unknown as Partial<AppState>));
  const shell = new Shell();
  mount(Window, { target: document.body, props: { shell, code: async (screen) => (screen === "eq" ? WithParts : null) } });
  while (shell.eq !== "ready" || !document.querySelector(".eq-method")) await new Promise((r) => setTimeout(r, 10));
  const eq = stand.eq!;
  const runs = runsOf(eq);
  for (const kind of look.eqs ?? []) {
    if (kind === "run") runs.finished(run, false);
    if (kind === "other") runs.finished(OTHER_RUN, false);
    if (kind === "manual") runs.begin({ filters: [peak(1000, 3), peak(90, -4)], source: "from KZ export.txt", name: "KZ export" });
    if (kind === "empty") runs.begin({ filters: [], source: "from scratch" });
  }
  if (look.history) {
    const { filters, ...about } = RUN.results[2];
    const entry = { base: "x", when: 1_796_000_000, device: "HD 650", target: "Flat", target_file: "Gone.txt", meas_files: ["Gone.txt"], mode: "best_fit", filters, result: about, band: [20, 16000] };
    eq.told({ type: "ShowHistoryEntry", entry } as unknown as Message);
  }
  if (look.running) {
    document.querySelector<HTMLElement>("[data-guide='calculate']")!.click();
    await settle();
  }
  eq.pane = "result";
  await settle();
  if (look.edited) eq.edit(eq.shown!.filters.map((f, i) => (i ? f : { ...f, gain: f.gain - 3 })));
  await settle();
  await new Promise((r) => setTimeout(r, 200));
  await tick();
  await document.fonts.ready;
}
Object.assign(window, { show });
document.documentElement.dataset.ready = "";
