// The main window on Devices or Profiles (their real screens) over the stand-in switcher, for the page's and the
// layout tests.

import { waitFor } from "@testing-library/svelte";
import { also } from "../../src/lib/api/mock";
import type { AppState } from "../../src/lib/api/types/AppState.gen";
import type { Screen } from "../../src/lib/api/types/Screen.gen";
import { screenCode } from "../../src/screens/main/screens";
import { appState, open } from "../main/fixture";
import type { Stand } from "./stand";

export const FEATURES = { mode: "advanced", on: [], defaults: true, shown: ["edit_profile"] };

export async function openScreen(page: Screen, stand: Stand, o: { state?: Partial<AppState>; target?: HTMLElement } = {}) {
  const state = () => appState({ page, features: FEATURES, ...o.state });
  also({ app_state: state, ...stand.handlers() });
  const w = await open({ code: screenCode, target: o.target });
  const ready = page === "devices" ? ".rows" : ".table-wrap";
  await waitFor(() => {
    if (!w.q(ready)) throw new Error(`${page} isn't drawn yet`);
  });
  const by = (name: string) => w.q(`[data-guide="${name}"]`);
  const all = (s: string) => [...w.c.querySelectorAll<HTMLElement>(s)];
  return {
    ...w,
    /** A control by its name for the Guide. */
    by,
    all,
    /** Devices' rows: their words, and the one chosen. */
    rows: () => all(".list-row").map((r) => [...r.querySelectorAll(".name, .sub")].map((x) => x.textContent)),
    chosen: () => w.q(".list-row.selected .name")?.textContent ?? null,
    /** The card's EQs, and the one that is on. */
    eqs: () => all("input[name='dev-eq']").map((r) => r.closest("label")!.querySelector(".words")!.firstElementChild?.textContent || "Off"),
    on: () => all("input[name='dev-eq']").find((r) => (r as HTMLInputElement).checked)?.dataset.guide ?? null,
    /** What has the focus, by its name for the Guide. */
    focus: () => (document.activeElement as HTMLElement | null)?.dataset?.guide ?? document.activeElement?.tagName ?? null,
    /** Profiles' names, as the table shows them. */
    names: () => all("tbody tr").map((r) => r.querySelector("td")!.textContent!.trim()),
  };
}

const said = (kind: string) => document.querySelector(`[data-bubble="${kind}"] .words`)?.textContent?.trim() ?? "";
/** The main window's message, and the bubble at a control ("" when there is none). */
export const message = () => said("say");
export const bubble = () => said("tell");
export const undo = () => document.querySelector<HTMLElement>("[data-bubble='say'] .undo");
