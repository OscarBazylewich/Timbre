// The main window for its pictures (tests\pictures.mjs), with Rust and its screens stood in for:
// ?page=devices&bar=setup|folder|download|compare|both&eq=opening|failed&start=failed. A test page: never in the
// app's own build.

import "../../src/theme/tokens.css";
import "../../src/theme/base.css";
import "../../src/theme/controls.css";
import "../../src/theme/focus.css";
import { cmdError, standIn } from "../../src/lib/api/mock";
import { bubbleLayer } from "../../src/lib/ui";
import type { Component } from "svelte";
import type { ScreenProps } from "../../src/screens/main/screens";
import { BANNERS, COMPARE, RUST, appState, open } from "./fixture";
import StandIn from "./StandIn.svelte";

const asked = new URLSearchParams(location.search);
const bar = asked.get("bar") ?? "";
const page = asked.get("page") ?? "devices";
const state = appState({
  page,
  banner: bar === "both" ? BANNERS.setup : (BANNERS[bar as keyof typeof BANNERS] ?? null),
  compare: bar === "compare" || bar === "both" ? COMPARE : null,
});
standIn({
  ...RUST,
  help_hover: null,
  app_state: () => {
    if (asked.get("start") === "failed") throw cmdError("internal", "app_state: a fault");
    return state;
  },
});
bubbleLayer();
const failing = asked.get("eq") === "failed";
const w = await open({
  target: document.body,
  code: async (): Promise<Component<ScreenProps>> => {
    if (failing) throw new Error("Failed to fetch dynamically imported module");
    return StandIn;
  },
});
if (page === "eq" && !asked.has("eq")) w.shell.eqReady({ guide: () => {} });
document.documentElement.dataset.ready = "";
