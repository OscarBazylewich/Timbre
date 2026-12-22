// The main window on Devices or Profiles for their pictures (pictures.mjs), over the tests' stand-in for Rust:
// ?page=devices|profiles&show=none|one|usual|many&check=good|bad|asking|failed&off&bar=compare. Never in the app's
// own build.

import "../../src/theme/tokens.css";
import "../../src/theme/base.css";
import "../../src/theme/controls.css";
import "../../src/theme/focus.css";
import { focusRing } from "../../src/lib/api/focus-ring";
import { standIn } from "../../src/lib/api/mock";
import { bubbleLayer } from "../../src/lib/ui";
import { screenCode } from "../../src/screens/main/screens";
import { COMPARE, RUST, appState, open } from "../main/fixture";
import { BAD, GOOD, Stand, type Device } from "./stand";

const asked = new URLSearchParams(location.search);
const page = asked.get("page") ?? "devices";
const show = asked.get("show") ?? "usual";
const stand = new Stand();
const gate = (name: string, target: string) => `Truthear ${name} (${target})`;

// (the names of the demos' pictures)
stand.profiles = [
  { id: "p1", name: gate("GATe", "Diffuse field"), source: "C:\\Users\\you\\Documents\\my eq.txt" },
  { id: "p2", name: gate("GATe", "HMS II.3"), source: "C:\\Users\\you\\Documents\\my eq.txt" },
  { id: "p3", name: "Galaxy Buds2 Pro (Harman)", source: "C:\\Users\\you\\Documents\\my eq.txt" },
];
const ka17: Device = { key: "Headphones|KA17", label: "Headphones (FiiO KA17)", dot: "playing", apo: true, profiles: ["p1", "p2"], on: "p1" };
stand.devices = [
  ka17,
  { key: "Speakers|Realtek", label: "Speakers (Realtek(R) Audio)", dot: "connected", profiles: [] },
  { key: "Headphones|Buds", label: "Headphones (Galaxy Buds2 Pro)", dot: "away", apo: true, profiles: ["p3"], on: "p3" },
];
if (show === "none") [stand.devices, stand.profiles] = [[], []];
if (show === "one") {
  stand.devices = [{ ...ka17, profiles: ["p1"] }];
  stand.profiles = stand.profiles.slice(0, 1);
}
if (show === "many") {
  const LONG = "A very long name of a profile for a headphone, its target and the date it was made (2026-12-21)";
  stand.profiles.push({ id: "long", name: LONG, line: "10 filters, pre-amp -12.65 dB", missing: true, source: `D:\\EQ files\\${LONG}.txt` });
  for (let i = 1; i <= 24; i++) stand.profiles.push({ id: `m${i}`, name: `EQ ${i}`, line: i % 5 ? `${i + 1} filters, pre-amp -${i / 4} dB` : "GraphicEQ, pre-amp -6 dB" });
  ka17.nickname = "Dongle – KZ, the one with a long name for the width of the card";
  ka17.profiles = ["p1", "long", ...stand.profiles.slice(4, 18).map((p) => p.id)];
  stand.devices[1].profiles = ["long", "p1"];
  for (let i = 1; i <= 16; i++) stand.devices.push({ key: `Old|${i}`, label: `Headset (Old dongle ${i})`, dot: "away", gone: true, apo: true, profiles: ["p2"] });
}
if (asked.has("off")) {
  ka17.on = undefined;
  stand.offNote = `Pre-amp -4.2 dB, for the same loudness as “${gate("GATe", "Diffuse field")}”`;
}
if (asked.get("bar") === "compare") stand.compare = ka17.key;
const name = stand.profile("p1")?.name;
const words = (s: string) => s.replace("EarPods", name ?? "");
const said = (l: typeof GOOD) => ({ ...l, words: words(l.words), answer: words(l.answer) });
const check = asked.get("check") ?? "good";
stand.check = () => {
  if (check === "asking") return new Promise(() => {});
  if (check === "failed") {
    const why = "Couldn't read Equalizer APO status";
    return { words: why, look: "muted", answer: `${why}: Benchmark tool not found. Install Equalizer APO 1.3 or newer.` };
  }
  return said(check === "bad" ? BAD : GOOD);
};

standIn({
  ...RUST,
  help_hover: null,
  app_state: () =>
    appState({
      page,
      compare: asked.get("bar") === "compare" ? COMPARE : null,
      features: { mode: "advanced", on: [], defaults: true, shown: ["edit_profile"] },
    }),
  ...stand.handlers(),
});
bubbleLayer();
focusRing();
const w = await open({ target: document.body, code: screenCode });
const device = asked.get("device");
if (device) w.shell.show("devices", { device });
document.documentElement.dataset.ready = "";
