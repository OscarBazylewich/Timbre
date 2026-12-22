// The parts of Make an EQ that later units make, stood in for: a test gives its own, and one that shows nothing tells
// the page's state (in the Guide's place, so every test has it).

import type { MakeEq } from "../../src/screens/eq/layout/eq.svelte";
import { PARTS, type PartLoaders, type PartName } from "../../src/screens/eq/layout/slots";
import State from "./State.svelte";

export const stand: { eq: MakeEq | null; loaders: PartLoaders } = { eq: null, loaders: {} };

/** The parts of the next page made: only these are built. */
export function giveParts(parts: Partial<Record<PartName, PartLoaders[string]>> = {}): void {
  const state: PartLoaders[string] = async () => ({ default: State });
  const all: Partial<Record<PartName, PartLoaders[string]>> = { guide: state, ...parts };
  stand.eq = null;
  stand.loaders = Object.fromEntries(Object.entries(all).map(([name, load]) => [PARTS[name as PartName], load]));
}
giveParts();
