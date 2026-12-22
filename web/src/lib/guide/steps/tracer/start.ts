// The tracer's Guide (1.7.17's ui\guide_trace.py): its Guide button starts it (screens\tracer\Window.svelte). With no
// picture open it goes over Rust's sample graph, which closes at its end with the values, the settings and "The graph
// shows" of before (trace_keep, trace_sample, trace_put_back: rust\studio\src\tracer_session.rs, which puts them back by
// itself when the window goes first). With a picture of yours, nothing is asked of Rust.

import { flushSync } from "svelte";
import type { Tracer } from "../../../../screens/tracer/tracer.svelte";
import { openGuide, type Guide, type GuideOptions } from "../../index";
import { traceSteps } from "./steps";

/** The name that Rust gives the sample graph (SAMPLE_NAME). */
const SAMPLE = "Sample graph";

/** The sample graph of the Guide before closes. */
let closing: Promise<void> = Promise.resolve();

/** `more`: a test's own options. */
export default async function start(tracer: Tracer, more: Partial<GuideOptions> = {}): Promise<Guide> {
  // (a second start at once: the sample graph that still shows is no picture of yours)
  await closing;
  // (kept before the sample graph opens: a new picture takes the focus)
  const had = document.activeElement;
  const area = document.querySelector(".tracer .steps .scroll-area");
  const scrolled = area?.scrollTop ?? 0;
  tracer.staged = { yours: tracer.tab, tab: tracer.tab };
  const yours = () => {
    // (drawn at once: the focus may go back to a box of your tab)
    flushSync(() => (tracer.staged = null));
    if (area) area.scrollTop = scrolled;
  };
  let end: () => void | Promise<void> = yours;
  try {
    let sample = false;
    if (!tracer.hasPicture) {
      // (asked of Rust before anything is waited for: the window may be going)
      end = () => (closing = tracer.go("trace_put_back", {}).then(yours));
      if (!(await tracer.go("trace_keep", {}))) throw new Error("The tracer's values couldn't be kept");
      await tracer.go("trace_sample", {});
      if (!tracer.hasPicture) throw new Error("The sample graph didn't open");
      sample = tracer.state?.name === SAMPLE;
    }
    const guide = openGuide(traceSteps(tracer, sample), {
      host: ".tracer",
      focus: had instanceof HTMLElement && had !== document.body ? had : null,
      onend: () => end(),
      ...more,
    });
    guide.onfail = () => tracer.noGuide();
    return guide;
  } catch (e) {
    await end();
    throw e;
  }
}
