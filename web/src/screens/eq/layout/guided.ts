// What a step of the Guide shows on Make an EQ's page in place of yours (eq.guided, lib\guide\steps\eq). It is laid over
// the page's state, never put in it: what the page saves, keeps, remembers or tells Rust stays yours, a calculation or
// another window can change yours meanwhile, and yours shows again as soon as this goes.

import type { Numbers } from "../../../lib/api/types/Numbers.gen";
import type { Versions } from "../listen/versions.svelte";
import type { Job } from "../method/job.svelte";
import type { Result, Run } from "../method/runs.svelte";
import type { MakeEq, ShownEq } from "./eq.svelte";

export interface Guided {
  /** the panel's tab in front */
  pane?: MakeEq["pane"];
  /** Automatic or Manual, and what Start from has */
  way?: "auto" | "hand";
  source?: string;
  /** Pasted filters' two boxes show, whatever Start from has */
  pasting?: boolean;
  /** Adjust, under the Target row */
  adjustOpen?: boolean;
  /** Your EQ app, by its key */
  app?: string;
  settingsOpen?: boolean;
  /** Revert to defaults looks usable, as with a custom value */
  revert?: boolean;
  /** the setting whose tag is "custom ↺", by its path */
  custom?: string;
  /** a calculation: its bar and its line */
  job?: Pick<Job, "running" | "done" | "total" | "line">;
  filtersOpen?: boolean;
  /** the EQ on the graphs, in the filters and in Your result, and what it does */
  eq?: { shown: ShownEq; numbers: Numbers | null };
  /** what Your result says it is, when it isn't an edit of yours (`line`: the words under its title) */
  run?: { run: Run; result: Result; line?: string };
  /** the target on the graph (dB) */
  target?: readonly number[];
  /** where the pointer is on the graph (Hz) */
  hz?: number;
  /** Listen's Play reads Stop: nothing plays */
  playing?: boolean;
  /** Listen's blind test, and the version heard */
  versions?: Pick<Versions, "order" | "revealed" | "said" | "active">;
}
