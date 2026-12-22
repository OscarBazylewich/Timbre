// Find and Sources for their pictures (tests\find\pictures.mjs), with Rust stood in for: ?state=<below>. A test page:
// never in the app's own build.

import "../../src/theme/tokens.css";
import "../../src/theme/base.css";
import "../../src/theme/controls.css";
import "../../src/theme/focus.css";
import { mount } from "svelte";
import { standIn } from "../../src/lib/api/mock";
import { bubbleLayer } from "../../src/lib/ui";
import Find from "../../src/screens/find/Window.svelte";
import Sources from "../../src/screens/sources/Window.svelte";
import { SourcesStand } from "../sources/stand";
import { FindStand, GATE, SUPER } from "./stand";

const state = new URLSearchParams(location.search).get("state") ?? "";
const is = (...names: string[]) => names.includes(state);
const q = <T extends HTMLElement = HTMLElement>(s: string) => document.querySelector<T>(s);
const guide = (name: string) => q(`[data-guide="${name}"]`);
const frame = () => new Promise((r) => requestAnimationFrame(r));
async function there<T>(find: () => T | null | undefined): Promise<T> {
  for (;;) {
    const found = find();
    if (found) return found;
    await frame();
  }
}
const settled = async () => {
  for (let i = 0; i < 8; i++) await frame();
};
const press = async (find: () => HTMLElement | null | undefined) => {
  (await there(find)).click();
  await settled();
};
const type = async (name: string, words: string) => {
  const box = (await there(() => guide(name))) as HTMLInputElement;
  box.value = words;
  box.dispatchEvent(new Event("input", { bubbles: true }));
  await settled();
};
const named = (name: string) => () => [...document.querySelectorAll<HTMLElement>("button")].find((b) => b.getAttribute("aria-label") === name);
const item = (words: string) => () =>
  [...document.querySelectorAll<HTMLElement>("[role='menuitem']")].find((m) => m.textContent?.trim() === words);
const rowOf = (words: string) => [...document.querySelectorAll<HTMLElement>(".f-row")].find((r) => r.textContent?.includes(words));

async function find(): Promise<void> {
  const stand = new FindStand({
    offline: is("offline", "error"),
    loading: is("loading"),
    refuses: new Set(is("refused") ? [SUPER] : []),
  });
  if (is("busy")) stand.held.set("files_use", new Promise(() => {}));
  standIn(stand.handlers({ kind: is("target") ? "target" : "measurement", previews: is("chosen") ? [`app:${GATE}`] : [] }));
  mount(Find, { target: document.body });
  await there(() => q(".f-row"));
  if (is("none", "loading")) await type("find-search", "zzzz");
  else if (is("refused")) await type("find-search", "super gate");
  else if (!is("target", "app", "pc", "db", "files", "moved")) await type("find-search", "gate");
  const tab = ["all", "app", "pc", "db"].indexOf(state);
  if (tab > 0) await press(() => document.querySelectorAll<HTMLElement>(".tab")[tab]);
  if (is("chosen")) await press(() => rowOf("oratory1990")?.querySelector<HTMLElement>("b"));
  if (is("files", "menu", "delete", "moved")) await press(named(`More actions for ${GATE}`));
  if (is("files", "moved")) await press(item("Show files"));
  if (is("delete")) await press(item("Delete"));
  if (is("moved")) {
    await press(named(`More actions for ${GATE} L.txt`));
    await press(item("Move to Target"));
  }
  if (is("filter")) await press(() => guide("find-rig"));
  if (is("filtered")) await press(() => guide("find-known-rig"));
  if (is("busy", "error")) await press(() => rowOf("Fahryst")?.querySelector<HTMLElement>(".f-use"));
  if (is("refused")) await press(() => rowOf(SUPER)?.querySelector<HTMLElement>("[data-guide^='find-preview']"));
}

async function sources(): Promise<void> {
  const stand = new SourcesStand({ offline: is("sources-add-offline") });
  const mine = ["https://a-website-with-a-long-name.example.org/headphones/graphs/", "https://mine.example.org/"];
  const folders = [
    "D:\\Music\\Measurements",
    "C:\\Users\\you\\OneDrive - A company with a very long name\\Documents\\Music and headphones\\Measurements of every year",
    "%USERPROFILE%\\Curves",
    "E:\\Old",
    "F:\\Older",
  ];
  if (!is("sources")) {
    stand.settings = {
      databases: { off: ["https://squig.link/hp/"], extra: mine, extra_off: [mine[1]] },
      library: { folders },
    };
    stand.curves = { [folders[0]]: 1204, [folders[1]]: 12 };
  }
  standIn({ ...stand.handlers(), ...(is("sources-add-loading") ? { db_directory: () => new Promise(() => {}) } : {}) });
  mount(Sources, { target: document.body });
  await there(() => q(".s-row"));
  if (is("sources-none")) await type("sources-search", "zzzz");
  if (is("sources-undo")) await press(named("mine.example.org"));
  if (state.startsWith("sources-add")) await press(() => guide("sources-add-database"));
  if (is("sources-add")) await press(() => q(".one"));
  if (is("sources-add-refused")) {
    await type("sources-add-url", "https://squig.link/");
    await press(() => guide("sources-add-button"));
  }
}

bubbleLayer();
await (state.startsWith("sources") ? sources() : find());
await settled();
document.documentElement.dataset.ready = "";
