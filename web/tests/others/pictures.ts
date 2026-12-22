// Other measurements, All results and History for their pictures (pictures.mjs), with Rust stood in for: ?state=<below>.
// A test page: never in the app's own build.

import "../../src/theme/tokens.css";
import "../../src/theme/base.css";
import "../../src/theme/controls.css";
import "../../src/theme/focus.css";
import { mount } from "svelte";
import { cmdError, standIn } from "../../src/lib/api/mock";
import { bubbleLayer } from "../../src/lib/ui";
import History from "../../src/screens/history/Window.svelte";
import Others from "../../src/screens/others/Window.svelte";
import Results from "../../src/screens/results/Window.svelte";
import { HistoryStand } from "../history/stand";
import { NINE_BY_SIX, run } from "../results/given";
import { BANDS, HISTORY, OTHERS, OTHERS_NONE, OTHERS_NOTED, RUN } from "./seen";
import { OthersStand } from "./stand";

const state = new URLSearchParams(location.search).get("state") ?? "";
const is = (...names: string[]) => names.includes(state);
const q = <T extends HTMLElement = HTMLElement>(s: string) => document.querySelector<T>(s);
const frame = () => new Promise((r) => requestAnimationFrame(r));
async function there<T>(find: () => T | null | undefined): Promise<T> {
  for (;;) {
    const found = find();
    if (found) return found;
    await frame();
  }
}
const settled = async () => {
  for (let i = 0; i < 8; i++) await frame();
};
const press = async (find: () => HTMLElement | null | undefined) => {
  (await there(find)).click();
  await settled();
};
const guide = (name: string) => () => q(`[data-guide^="${name}"]`);
const words = (text: string) => () =>
  [...document.querySelectorAll<HTMLElement>("[role='menuitem']")].find((m) => m.textContent?.trim() === text);

async function others(): Promise<void> {
  const found = is("others-none") ? OTHERS_NONE : is("others-noted") ? OTHERS_NOTED : OTHERS;
  const stand = new OthersStand({ found: () => found, refuses: "The file holds no curve of 8 or more points." });
  stand.query = { ...stand.query, query: found.query, target: found.target };
  if (is("others-search")) stand.held.set("cmp_search", new Promise(() => {}));
  if (is("others-busy")) stand.held.set("files_use", new Promise(() => {}));
  standIn(stand.handlers());
  mount(Others, { target: document.body });
  if (!is("others-search")) await there(() => q(is("others-none") ? ".none" : ".card"));
  if (is("others-folds", "others-end")) {
    for (const title of ["others-not-loaded", "others-ranked"]) {
      await press(() => q(`[data-guide="${title}"] summary`));
    }
  }
  if (is("others-end")) {
    await press(() => q("[data-guide='others-ranked'] summary"));
    const list = q(".found")!;
    list.scrollTop = list.scrollHeight;
  }
  if (is("others-hot")) q(".average")?.dispatchEvent(new PointerEvent("pointerenter"));
  if (is("others-busy", "others-error")) await press(guide("others-use:"));
}

async function results(): Promise<void> {
  const given = is("results-bands") ? BANDS : is("results-wide") ? run(NINE_BY_SIX) : RUN;
  standIn({ win_args: () => given as never, win_tell: null, win_close: null, help_hover: null });
  mount(Results, { target: document.body });
  await there(() => q(".table tbody tr"));
  if (is("results-sorted")) {
    const by = [...document.querySelectorAll<HTMLElement>(".table th button")].find((b) => b.textContent?.trim() === "Filters");
    by?.click();
    by?.click();
  }
}

async function history(): Promise<void> {
  const stand = new HistoryStand({ entries: is("history-empty") ? [] : HISTORY, device: "Truthear GATe - B&K 5128, 10 seatings" });
  standIn({
    ...stand.handlers(),
    ...(is("history-error") && {
      hist_remove: () => {
        throw cmdError("words", "Couldn't save history.json: the disk is full.");
      },
    }),
  });
  mount(History, { target: document.body });
  await there(() => q("[data-empty], .h-row"));
  await settled();
  if (is("history-only")) await press(() => q("[data-guide='history-only']"));
  if (is("history-keeps")) await press(guide("history-keeps"));
  if (is("history-menu", "history-undo", "history-error")) await press(guide("history-more:"));
  if (is("history-undo", "history-error")) await press(words("Remove from History"));
  if (is("history-clear")) await press(guide("history-clear"));
}

bubbleLayer();
if (is("data")) {
  document.body.textContent = JSON.stringify({ f: OTHERS.f, others: OTHERS, "others-none": OTHERS_NONE, run: RUN, history: HISTORY });
} else await (state.startsWith("others") ? others() : state.startsWith("results") ? results() : history());
await settled();
document.documentElement.dataset.ready = "";
