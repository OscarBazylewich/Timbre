// The page of Listen's pictures (pictures.html, served by Vite while pictures.mjs takes them).

import "../../src/theme/tokens.css";
import "../../src/theme/base.css";
import "../../src/theme/controls.css";
import "../../src/theme/focus.css";
import { mount, tick } from "svelte";
import { standIn } from "../../src/lib/api/mock";
import { bubbleLayer } from "../../src/lib/ui";
import { Shell } from "../../src/screens/main/shell.svelte";
import Window from "../../src/screens/main/Window.svelte";
import { stand } from "../eq/parts";
import WithParts from "../eq/WithParts.svelte";
import { given, pins, Player, prepare, type Open } from "./fixture";

export interface Look {
  /** how many EQs to compare */
  pins?: number;
  eq?: boolean;
  source?: "music" | "pink" | "white" | "sweep" | "tone" | "file";
  /** your audio file is read */
  file?: string;
  playing?: boolean;
  chosen?: string;
  /** the blind test: running, or after this many picks */
  blind?: number;
  /** the playing device has an EQ of its own on */
  device?: boolean;
  result?: boolean;
}

async function show(look: Look): Promise<void> {
  bubbleLayer();
  const player = new Player(pins(look.pins ?? 0));
  if (look.device) {
    const words =
      "Headphones (USB DAC) has “HD 600 for games” active, which also affects the sound you hear in Listen. Disable it while comparing.";
    player.device = { key: "k", device: "Headphones (USB DAC)", words, off_words: "" };
  }
  const o: Open = { player, ...(look.eq === false && { filters: null }) };
  prepare(standIn, o);
  const shell = new Shell();
  mount(Window, { target: document.body, props: { shell, code: async (screen) => (screen === "eq" ? WithParts : null) } });
  while (shell.eq !== "ready") await new Promise((r) => setTimeout(r, 10));
  const eq = stand.eq!;
  const listen = await given(eq, o);
  const { sound, versions } = listen;
  if (look.source) sound.setSource(look.source);
  if (look.file) [sound.line, sound.read] = [look.file, true];
  await tick();
  if (look.chosen) versions.choose(look.chosen);
  if (look.playing) sound.play();
  await sound.idle();
  if (look.blind !== undefined) {
    versions.beginBlind();
    for (let i = 0; i < look.blind; i++) {
      if (versions.revealed) versions.again();
      versions.choose(["a", "a", "sel"][i % 3]);
      versions.pick();
    }
  }
  if (look.result) eq.pane = "result";
  await tick();
  await document.fonts.ready;
}
Object.assign(window, { show });
document.documentElement.dataset.ready = "";
