// The tracer's Guide over its window as Edge lays it out, for tests\layout\guide\tracer-steps.test.ts: the window over
// the stand-in session (session.ts), its Guide started by the default function that the Guide button runs.

import { emit } from "@tauri-apps/api/event";
import { fireEvent } from "@testing-library/svelte";
import { commands } from "vitest/browser";
import { called } from "../../src/lib/api/mock";
import type { TraceState } from "../../src/lib/api/types/TraceState.gen";
import type { Guide, GuideOptions } from "../../src/lib/guide";
import start from "../../src/lib/guide/steps/tracer/start";
import { closeBubble } from "../../src/lib/ui/bubbles.svelte";
import { Tracer } from "../../src/screens/tracer/tracer.svelte";
import { atOnce, drawnAgain, putBack, until } from "../guide/laid";
import { open, tenth, USUAL } from "../layout/tracer/open";
import { STATES } from "../tracer/stand";
import { withSample } from "./session";

export type Kind = keyof typeof STATES;
/** What the Guide is started over: no picture (the sample graph), and pictures of yours: just opened, traced, and one
 * from a website with a target line. */
export const KINDS = Object.keys(STATES) as Kind[];

const guides: Guide[] = [];
const tracers: Tracer[] = [];
const begins = Tracer.prototype.start;
Tracer.prototype.start = function (this: Tracer) {
  tracers.push(this);
  return begins.call(this);
};

/** A part of the page as text: the same for one made again (its ids are others, its attributes in another order). */
function drawnAs(node: Node): string {
  if (!(node instanceof Element)) return node.nodeType === Node.TEXT_NODE ? (node.nodeValue ?? "") : "";
  const of = [...node.attributes].filter((a) => a.value !== "" && a.name !== "id" && a.name !== "for" && !/-\d+$/.test(a.value));
  const words = of.map((a) => `${a.name}=${a.value}`).toSorted();
  return `<${node.localName} ${words.join(" ")}>${[...node.childNodes].map(drawnAs).join("")}\n`;
}

/** (the website's picture with no pixels drawn: its size isn't the stand-in's) */
const small = (state: TraceState) => (state.picture ? tenth(state) : state);

export async function tracerWindow(of: Kind, { size = USUAL, change = {} as Partial<TraceState> } = {}) {
  await commands.reducedMotion(false);
  const w = await open({ ...small(STATES[of]), ...change }, size);
  withSample(w.stand, tenth);
  w.stand.pixels = () => Array(120 * 72 * 4).fill(250);
  await drawnAgain();
  const tracer = tracers.at(-1)!;
  /** All that the window is, what is typed in it, the session, and what was asked of it. */
  const now = () => {
    const { rev: _, traces_rev: __, ...state } = w.stand.state;
    return {
      page: drawnAs(w.host),
      boxes: [...w.host.querySelectorAll<HTMLInputElement>("input")].map((b) => `${b.value} ${b.checked}`),
      scrolled: [...w.host.querySelectorAll("*")].map((el) => el.scrollTop).filter(Boolean),
      state,
      staged: tracer.staged,
      view: tracer.hasPicture && [tracer.view.s, tracer.view.ox, tracer.view.oy],
      focus: document.activeElement?.getAttribute("data-guide"),
    };
  };
  return {
    ...w,
    tracer,
    now,
    asked: () => called().map((c) => c.name),
    /** Until the page shows the session as it is. */
    follows: () => until(() => tracer.state?.rev === w.stand.state.rev, "the page shows the session's state"),
    /** The Guide starts, its first step's demo not. */
    async begin(options: Partial<GuideOptions> = {}) {
      const guide = await start(tracer, options);
      guides.push(guide);
      await guide.settled;
      guide.stopDemo();
      return guide;
    },
  };
}
export type TracerWindow = Awaited<ReturnType<typeof tracerWindow>>;

export const key = (key: string) => void fireEvent.keyDown(document.activeElement ?? document.body, { key });
export const own = (name: string) => document.querySelector<HTMLButtonElement>(`.guide [data-guide='guide-${name}']`)!;
export const card = () => document.querySelector<HTMLElement>(".guide-card")!;

/** Step i, its demo not started. */
export async function goTo(guide: Guide, i: number): Promise<void> {
  await guide.go(i);
  guide.stopDemo();
  await drawnAgain(1);
}

/** The demo of the step that shows, whole, as fast as the page draws. */
export async function playsWhole(guide: Guide): Promise<void> {
  atOnce(guide);
  guide.play();
  await until(() => !guide.playing, "the demo's end");
  guide.setSpeed(2);
}

/** The ways out of a demo. */
export const ENDS: Record<string, (g: Guide) => void> = {
  Esc: () => key("Escape"),
  Next: () => key("ArrowRight"),
  "Stop demo": () => own("stop").click(),
  "a step of the list": (g) => {
    g.openList();
    document.querySelector<HTMLElement>("#guide-step-4")!.click();
  },
  "the window hides": () => void emit("window-hiding", null),
  "the page goes": () => void window.dispatchEvent(new Event("pagehide")),
};

export async function allBack(): Promise<void> {
  for (const g of guides.splice(0)) {
    g.setAll(false);
    g.setSpeed(2);
    await g.end();
  }
  tracers.length = 0;
  closeBubble("say");
  await putBack();
}
