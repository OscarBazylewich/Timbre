// The page of the pictures of Make an EQ's Guide (pictures.html, served by Vite while pictures.mjs takes them): the
// real Guide over the whole page, a step's demo held at one of its lines.

import "../../src/theme/tokens.css";
import "../../src/theme/base.css";
import "../../src/theme/controls.css";
import "../../src/theme/focus.css";
import { waitFor } from "@testing-library/svelte";
import start from "../../src/lib/guide/steps/eq/start";
import { standIn } from "../../src/lib/api/mock";
import { bubbleLayer } from "../../src/lib/ui";
import { openEq } from "../eq/fixture";
import { settle } from "../eq-method/settle";
import { allParts, bring, features, GuideStudio, type Kind } from "./stand";

export interface Look {
  /** its number, from 1 */
  step: number;
  kind?: Kind;
  /** which of the words that the demo says (from 1), and how long it has (ms); left out: before the demo */
  line?: number;
  after?: number;
}

const pause = (ms: number) => new Promise((r) => setTimeout(r, ms));

async function show({ step, kind = "result", line, after = 0 }: Look): Promise<string> {
  allParts();
  standIn(new GuideStudio(kind).handlersNow(features()));
  const host = document.createElement("div");
  host.style.cssText = "position: fixed; inset: 0";
  document.body.append(host);
  const { eq } = await openEq({ target: host });
  bubbleLayer();
  await document.fonts.ready;
  await waitFor(() => {
    if (!document.querySelector("[data-guide='settings-to-try']")) throw new Error("no EQ method yet");
  });
  await settle();
  bring(eq, kind);
  await pause(300);
  const guide = start(eq);
  await guide.settled;
  guide.stopDemo();
  await guide.go(step - 1);
  if (line === undefined || !guide.glide) await pause(900);
  if (line === undefined && guide.playing) guide.stopDemo();
  if (line !== undefined && guide.glide) {
    guide.setSpeed(4);
    guide.play();
    let [said, told] = [0, ""];
    while (guide.playing && said < line) {
      if (guide.said && guide.said !== told) [said, told] = [said + 1, guide.said];
      if (said < line) await pause(5);
    }
    guide.setSpeed(2);
    await pause(after);
    guide.pause();
  }
  await pause(250);
  return guide.errors.join("; ");
}
Object.assign(window, { show });
document.documentElement.dataset.ready = "";
