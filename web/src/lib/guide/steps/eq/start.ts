// Make an EQ's Guide (1.7.17's ui\guide_eq.py): the top bar's Guide starts it (lib\guide\MakeEq.svelte). Everything it
// shows is laid over the page (eq.guided and eq.staged): yours is there again when it ends, with the page where it was.

import { flushSync } from "svelte";
import type { MakeEq } from "../../../../screens/eq/layout/eq.svelte";
import { openGuide, type Guide, type GuideOptions } from "../../index";
import { eqSteps } from "./steps";

/** `more`: a test's own options. */
export default function start(eq: MakeEq, more: Partial<GuideOptions> = {}): Guide {
  const areas = [...document.querySelectorAll<HTMLElement>(".make-eq .stage, .make-eq .panel, .make-eq .strip")];
  const places = areas.map((el) => [el.scrollTop, el.scrollLeft]);
  return openGuide(eqSteps(eq), {
    host: ".make-eq",
    onend: () => {
      flushSync(() => {
        eq.guided = null;
        eq.staged = null;
      });
      areas.forEach((el, i) => ([el.scrollTop, el.scrollLeft] = places[i]));
    },
    ...more,
  });
}
