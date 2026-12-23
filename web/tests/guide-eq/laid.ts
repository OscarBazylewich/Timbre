// Make an EQ's Guide over its whole page as Edge lays it out, for tests\layout\guide\eq-*.test.ts: the page in each of
// its states (stand.ts), its Guide started by the default function that the Guide button runs.

import { emit } from "@tauri-apps/api/event";
import { fireEvent, waitFor } from "@testing-library/svelte";
import { commands, page } from "vitest/browser";
import { standIn, type Handlers } from "../../src/lib/api/mock";
import type { Guide, GuideOptions, Step } from "../../src/lib/guide";
import start from "../../src/lib/guide/steps/eq/start";
import { closeBubble } from "../../src/lib/ui/bubbles.svelte";
import { boxes } from "../../src/screens/main/boxes.svelte";
import { DEVICE_BANNER } from "../main/fixture";
import { FEATURES, openEq } from "../eq/fixture";
import { settle } from "../eq-method/settle";
import { atOnce, drawnAgain, putBack, until } from "../guide/laid";
import { allParts, bring, compared, features, GuideStudio, keeps, type Kind } from "./stand";

const guides: Guide[] = [];

/** A part of the page as text: the same for one made again (its ids are others, its attributes and classes in another
 * order). */
export function drawnAs(node: Node, without = ""): string {
  if (node instanceof Element && without && node.matches(without)) return "";
  if (!(node instanceof Element)) return node.nodeType === Node.TEXT_NODE ? (node.nodeValue ?? "") : "";
  const of = [...node.attributes].filter((a) => a.value !== "" && a.name !== "id" && a.name !== "for" && !/-\d+(-|$)/.test(a.value));
  const words = of.map((a) => `${a.name}=${a.name === "class" ? a.value.split(/\s+/).toSorted().join(" ") : a.value}`).toSorted();
  return `<${node.localName} ${words.join(" ")}>${[...node.childNodes].map((n) => drawnAs(n, without)).join("")}\n`;
}

export interface Shape {
  size?: readonly [number, number];
  shown?: readonly string[];
  studio?: GuideStudio;
  /** the warning bar over the page: the device that plays has an EQ on that can't play */
  bar?: boolean;
  /** settings of yours, by their path */
  settings?: Record<string, unknown>;
  /** others of Rust's answers */
  rust?: Handlers;
}

export async function eqWindow(kind: Kind, { size = [1200, 760], shown = FEATURES, studio = new GuideStudio(kind), settings = {}, rust = {}, bar = false }: Shape = {}) {
  studio.with(settings);
  allParts();
  boxes.clear();
  await commands.reducedMotion(false);
  await page.viewport(...(size as [number, number]));
  standIn({ ...studio.handlersNow({ ...features(shown), eq_banner: bar ? DEVICE_BANNER : null }), ...rust });
  const host = document.createElement("div");
  host.style.cssText = "position: fixed; inset: 0";
  document.body.append(host);
  const w = await openEq({ target: host });
  await waitFor(() => {
    if (!w.guide("settings-to-try") && !w.guide("hand-source")) throw new Error("no EQ method yet");
  });
  await settle();
  bring(w.eq, kind);
  await settle();
  await compared(w.eq).idle();
  await until(() => !w.eq.shown || w.eq.numbers, "the EQ's numbers");
  await drawnAgain();
  const { eq } = w;
  /** All that the page is: its parts, the values in its boxes, where it is scrolled, its state and the settings; once
   * Choose has measured its buttons' height, which it writes into the page a frame or more after they change. */
  const now = async (without = "") => {
    await until(footMeasured, "the height of Calculate's bar, measured");
    return state(without);
  };
  const footMeasured = () => {
    const foot = host.querySelector<HTMLElement>(".above + .foot");
    const above = foot?.previousElementSibling as HTMLElement | undefined;
    return !foot || above!.style.getPropertyValue("--foot") === `${foot.offsetHeight}px`;
  };
  const state = (without: string) => ({
    page: drawnAs(host, without),
    boxes: [...host.querySelectorAll<HTMLInputElement>("input, textarea")].map((b) => `${b.value} ${b.checked}`),
    scrolled: [...host.querySelectorAll("*")].map((el) => el.scrollTop).filter(Boolean),
    layers: document.querySelectorAll("[role='listbox'], [role='menu']").length,
    html: { ...document.documentElement.dataset },
    pane: eq.pane,
    guided: eq.guided,
    staged: eq.staged,
    view: eq.view,
    settings: JSON.stringify([studio.settings, eq.settings]),
    history: JSON.stringify([studio.history, eq.history]),
    shown: eq.shown,
    focus: document.activeElement?.getAttribute("data-guide"),
  });
  await emit("window-hiding", null);
  const kept = keeps();
  return {
    ...w,
    get eq() {
      return eq;
    },
    host,
    studio,
    now,
    kept,
    /** The Guide starts, its first step's demo not. */
    async begin(options: Partial<GuideOptions> = {}) {
      const guide = start(eq, options);
      guides.push(guide);
      await guide.settled;
      guide.stopDemo();
      return guide;
    },
  };
}
export type EqWindow = Awaited<ReturnType<typeof eqWindow>>;

export const key = (key: string) => void fireEvent.keyDown(document.activeElement ?? document.body, { key });
export const own = (name: string) => document.querySelector<HTMLButtonElement>(`.guide [data-guide='guide-${name}']`)!;
export const at = (guide: Guide, title: string) => guide.steps.findIndex((s) => s.title === title);
/** What the step that shows lights: its controls, or their stand-in. */
export const lit = (guide: Guide) => {
  const { target, alt } = guide.steps[guide.i];
  const seen = (of?: Step["target"]) =>
    [of?.()].flat().filter((el): el is HTMLElement => el instanceof HTMLElement && el.getBoundingClientRect().width > 0);
  const own = seen(target);
  return own.length ? own : seen(alt);
};
/** A part's words on one line. */
export const text = (el: Element | null | undefined) =>
  el instanceof HTMLElement ? el.innerText.replaceAll(/\s+/g, " ").trim() : null;
/** What isn't as it was: each part of now(), from where it differs. */
export function changes(before: object, now: object): string[] {
  const [was, is] = [before, now].map((o) => Object.fromEntries(Object.entries(o).map(([k, v]) => [k, JSON.stringify(v) ?? ""])));
  return Object.keys(was).flatMap((k) => {
    if (was[k] === is[k]) return [];
    let i = 0;
    while (was[k][i] === is[k][i]) i++;
    return [`${k}: …${was[k].slice(Math.max(0, i - 60), i + 120)} | now …${is[k].slice(Math.max(0, i - 60), i + 120)}`];
  });
}
export const card = () => document.querySelector<HTMLElement>(".guide-card")!;

/** Is there a place in the window where the card is off all that is lit? */
export function hasRoom(guide: Guide): boolean {
  const { width, height } = card().getBoundingClientRect();
  const free = (x: number, y: number) =>
    guide.holes.every((h) => x >= h.right || x + width <= h.left || y >= h.bottom || y + height <= h.top);
  for (let y = 8; y + height <= innerHeight - 8; y += 4) {
    for (let x = 8; x + width <= innerWidth - 8; x += 4) if (free(x, y)) return true;
  }
  return false;
}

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
  await until(() => !guide.playing, `the end of the demo of ${guide.steps[guide.i].title}`);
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
  for (const kind of ["say", "tell", "info"] as const) closeBubble(kind);
  await putBack();
}
