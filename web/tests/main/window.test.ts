// The main window's page (src\screens\main) with Rust and its screens stood in for: the top bar, the screens and the
// one saved, the banner and the compare bar, Make an EQ opening with its Guide waiting, the boxes said once, what a
// `nav` asks for, and the snapshot kept as the window hides. Ported from tests\ui\test_window.py,
// test_window_rules.py, test_window_eq_opening.py, test_fixes_kept.py and test_onoff_hotkey.py (names kept). What is
// laid out (the names that go in a narrow window) is tests\layout\main's; what Windows does, tests\e2e's.
// Not ported (plan T4: a page of its own process, nothing loaded ahead): the checks of Make an EQ made ahead and of its
// code's import.

import { afterEach, describe, expect, onTestFinished, test, vi } from "vitest";
import { cleanup, fireEvent, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { bubbleLayer, closeBubble } from "../../src/lib/ui";
import { StudioError } from "../../src/lib/api/errors";
import { on } from "../../src/lib/api/events";
import type { AppState } from "../../src/lib/api/types/AppState.gen";
import type { PageFault } from "../../src/lib/api/types/PageFault.gen";
import { openWindow } from "../../src/lib/api/windows";
import { EQ_AGAIN_MS, GUIDE_WAITS, LATE_MS, type EqPage } from "../../src/screens/main/shell.svelte";
import { newestLast } from "../../src/screens/main/newest";
import { screenCode, slotPath } from "../../src/screens/main/screens";
import { saving } from "../../src/screens/main/settings/saves";
import { also, called, cmdError, conventionProblems, redraws, useKit } from "../kit";
import { BANNERS, COMPARE, DEVICE_BANNER, LOG, RUST, appState, fromRust, open } from "./fixture";
import Broken from "./Broken.svelte";
import StandIn from "./StandIn.svelte";

useKit(RUST);
bubbleLayer();

afterEach(() => {
  closeBubble("say");
  cleanup();
  vi.useRealTimers();
});

/** What the page tells for app.log, from now on in this test. */
function faults(): PageFault[] {
  const told: PageFault[] = [];
  onTestFinished(on("page-fault", (f) => told.push(f)));
  return told;
}
const calls = (name: string) => called().filter((c) => c.name === name).map((c) => c.args);
const bubble = () => document.querySelector(".bubble .words")?.textContent?.trim() ?? "";
const words = (el: Element) => (el.textContent ?? "").replace(/\s+/g, " ").trim();

describe("the top bar", () => {
  test("window: the top bar has the screens, Guide and Help, and no Online button", async () => {
    const w = await open();
    await fireEvent.click(w.tab("Make an EQ"));
    const bar = w.q(".topbar");
    const seen = [...bar.querySelectorAll<HTMLElement>("button")].map((b) => b.ariaLabel ?? b.textContent?.trim());
    expect(seen).toEqual(["Make an EQ", "Devices", "Profiles", "Settings", "Guide", "Help", "Minimize", "Maximize", "Close"]);
    // (the kit takes a tab's words for its key, and a key has no space)
    expect(conventionProblems(w.c, { skip: "[role='tab']" })).toEqual([]);
  });

  test("window: Guide shows on Make an EQ only (it is its own), Help on every screen", async () => {
    const w = await open();
    const seen: Record<string, unknown> = {};
    for (const name of ["Make an EQ", "Devices", "Profiles", "Settings"]) {
      await fireEvent.click(w.tab(name));
      const lines = w.c.querySelectorAll(".end > .line").length;
      seen[name] = [!!w.q("[data-guide='guide']"), lines, !!w.q("[data-guide='help']")];
    }
    const no = [false, 0, true];
    expect(seen).toEqual({ "Make an EQ": [true, 2, true], Devices: no, Profiles: no, Settings: no });
  });

  test("window: Guide and Help have no tooltip", async () => {
    const w = await open();
    await fireEvent.click(w.tab("Make an EQ"));
    const tips: unknown[] = [];
    vi.useFakeTimers();
    for (const name of ["guide", "help"]) {
      await fireEvent.pointerEnter(w.q(`[data-guide='${name}']`));
      await fireEvent.pointerOver(w.q(`[data-guide='${name}']`));
      vi.advanceTimersByTime(3000);
      tips.push(document.querySelector("[data-tooltip]:not([hidden])")?.textContent || null);
      await fireEvent.pointerOut(w.q(`[data-guide='${name}']`));
    }
    expect(tips).toEqual([null, null]);
  });

  test("titlebar: Minimize, Maximize and Close ask Windows for it and leave the focus where it was; none is in the Tab order; Maximize looks pointed at and pressed as the window over it says", async () => {
    also({ win_caption: null });
    const w = await open();
    w.tab("Devices").focus();
    const caps = [...w.c.querySelectorAll<HTMLElement>(".captions button")];
    const kept = caps.map((b) => !fireEvent.mouseDown(b) || document.activeElement === w.tab("Devices"));
    for (const b of caps) await fireEvent.click(b);
    const look = async (m: string) => {
      await fromRust("max-button", m);
      return [caps[1].classList.contains("over"), caps[1].classList.contains("down")];
    };
    expect({
      asked: calls("win_caption"),
      kept,
      order: caps.map((b) => b.tabIndex),
      looks: [await look("over"), await look("down"), await look("out")],
      rect: calls("win_max_rect").length,
    }).toEqual({
      asked: [{ action: "minimize" }, { action: "maximize" }, { action: "close" }],
      kept: [true, true, true],
      order: [-1, -1, -1],
      looks: [[true, false], [true, true], [false, false]],
      rect: 1,
    });
  });

  test("window: Help opens Help, and says nothing when it can't", async () => {
    also({ help_open: "in front" });
    const w = await open();
    await fireEvent.click(w.q("[data-guide='help']"));
    expect(calls("help_open")).toEqual([{}]);
  });
});

describe("the screens", () => {
  test("window: a tab's click remembers the screen (saved) without telling the app's listeners, so no screen is drawn again (each click drew every screen again and read Equalizer APO's config file: under a busy thread the click took ~0.1 s)", async () => {
    const w = await open();
    await fireEvent.click(w.tab("Settings"));
    const before = called().length;
    const devices = w.q(".slot[data-screen='devices'] .screen");
    const r = await redraws(devices, () => fireEvent.click(w.tab("Devices")));
    const again = await redraws(w.q(".slot[data-screen='settings'] .screen"), () => fireEvent.click(w.tab("Devices")));
    const asked = called().slice(before).map((c) => [c.name, c.args]);
    expect({ shown: w.shown(), asked, drawn: [r.changes, again.changes] }).toEqual({
      shown: ["devices"],
      asked: [["app_set_ui", { key: "page", value: "devices" }]],
      // (the one shown again learns that it shows)
      drawn: [1, 0],
    });
  });

  test("window: it opens on the screen shown last, Make an EQ the first time, and saves nothing for it; each screen is made as it is first shown and stays", async () => {
    const seen: unknown[] = [];
    for (const page of ["profiles", "eq", "a page of a newer version"]) {
      also({ app_state: () => appState({ page }) });
      const w = await open();
      seen.push(w.shown());
      if (page === "profiles") {
        await fireEvent.click(w.tab("Devices"));
        seen.push([...w.c.querySelectorAll<HTMLElement>(".slot")].map((s) => s.dataset.screen));
      }
      cleanup();
    }
    expect({ seen, saved: calls("app_set_ui").length }).toEqual({
      seen: [["profiles"], ["profiles", "devices"], ["eq"], ["eq"]],
      saved: 1,
    });
  });

  test("window: the screen shown last is the one saved, however long each save takes: one save at a time, the newest last", async () => {
    const answers: (() => void)[] = [];
    also({ app_set_ui: () => new Promise<null>((r) => answers.push(() => r(null))) });
    const w = await open();
    const saves = () => calls("app_set_ui").map((a) => (a as { value: string }).value);
    for (const name of ["Profiles", "Settings", "Make an EQ", "Devices", "Settings"]) await fireEvent.click(w.tab(name));
    await new Promise((r) => setTimeout(r, 0));
    const held = saves();
    answers[0]();
    await waitFor(() => expect(answers).toHaveLength(2));
    // (back on the screen that is being saved: nothing more to save)
    await fireEvent.click(w.tab("Devices"));
    await fireEvent.click(w.tab("Settings"));
    answers[1]();
    await new Promise((r) => setTimeout(r, 0));
    const then = saves();
    await fireEvent.click(w.tab("Profiles"));
    answers[2]?.();
    expect([held, then, saves()]).toEqual([
      ["profiles"],
      ["profiles", "settings"],
      ["profiles", "settings", "profiles"],
    ]);
  });

  test("window: a value told as it changes: one call at a time, the newest last, a value passed over never sent, and one that is already there not sent again", async () => {
    const sent: number[] = [];
    const answers: (() => void)[] = [];
    const turn = () => new Promise((r) => setTimeout(r, 0));
    const tell = newestLast<number>((h) => (sent.push(h), new Promise<void>((r) => answers.push(r))), 0);
    for (const h of [0, 70, 160, 0, 90]) tell(h);
    const held = [...sent];
    answers[0]();
    await turn();
    const then = [...sent];
    // (another one and back while it is held)
    tell(5);
    tell(90);
    answers[1]();
    await turn();
    tell(90);
    tell(0);
    expect([held, then, sent]).toEqual([[70], [70, 90], [70, 90, 0]]);
    answers[2]();
  });

  test("window: the screen asked for last while it was hidden is the one it shows (the tray's Add a profile… showed Make an EQ when that had been asked for before)", async () => {
    // (a window made for a `nav` has it in what it was opened with; one that shows gets the event)
    also({
      app_state: () => appState({ page: "eq" }),
      win_args: { log: LOG, nav: { screen: "devices", device: "dev-2", profile: null } },
    });
    const w = await open();
    const first = [w.shown(), w.shell.takeGoal("profiles"), w.shell.takeGoal("devices"), w.shell.takeGoal("devices")];
    await fromRust("nav", { screen: "eq", device: null, profile: null });
    await fromRust("nav", { screen: "profiles", device: null, profile: "p-1" });
    expect({ first, then: w.shown(), goal: w.shell.takeGoal("profiles") }).toEqual({
      first: [["devices"], null, { screen: "devices", device: "dev-2", profile: null }, null],
      then: ["profiles"],
      goal: { screen: "profiles", device: null, profile: "p-1" },
    });
  });

  test("window: a change of the switcher, a hotkey's note or Offline shows at once; Equalizer APO's folder is tried only while the window shows, and again as it shows again", async () => {
    let state = appState();
    also({ app_state: () => state });
    const w = await open();
    state = appState({ compare: COMPARE });
    await fromRust("switcher", { what: "active", playing_changed: null, key: "k", error: null });
    await waitFor(() => expect(w.q("[data-bar='compare']")).toBeTruthy());
    await fromRust("offline", { offline: true });
    const offline = w.shell.app.offline;
    await fromRust("window-hiding");
    await fromRust("switcher", { what: "apo", playing_changed: null, key: null, error: null });
    await fireEvent(window, new Event("focus"));
    await fireEvent(window, new Event("focus"));
    expect([offline, calls("app_state")]).toEqual([
      true,
      [{ probe: true }, { probe: true }, { probe: false }, { probe: true }],
    ]);
  });

  test("window: the slots of the screens are where their units build them, and a screen that isn't built yet says so", async () => {
    const paths = (["eq", "devices", "profiles", "settings"] as const).map(slotPath);
    const w = await open({ code: async (s) => screenCode(s, { [slotPath("profiles")]: async () => ({ default: StandIn }) }) });
    await waitFor(() => expect(words(w.q(".slot"))).toBe('The screen "Devices" isn\'t built yet.'));
    await fireEvent.click(w.tab("Profiles"));
    await waitFor(() => expect(w.q(".slot[data-screen='profiles'] .screen")).toBeTruthy());
    expect(paths).toEqual([
      "../eq/layout/Screen.svelte",
      "./devices/Screen.svelte",
      "./profiles/Screen.svelte",
      "./settings/Screen.svelte",
    ]);
  });
});

describe("the window's start", () => {
  const caps = (w: { c: HTMLElement }) => [...w.c.querySelectorAll<HTMLElement>(".captions button")].map((b) => b.ariaLabel);
  const CAPS = ["Minimize", "Maximize", "Close"];

  test("window: the app's state can't be had at the start: the top bar shows with Minimize, Maximize and Close, what went wrong is said where the screen would be with its details in the log, and the window works once a state comes", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    also({
      win_caption: null,
      app_state: () => {
        throw cmdError("internal", "app_state: the settings went missing");
      },
    });
    const told = faults();
    const w = await open();
    await waitFor(() => expect(w.q("[role='alert']")).toBeTruthy());
    const said = w.q("[role='alert']").textContent;
    await fireEvent.click(w.q(".captions .x"));
    await waitFor(() => expect(told).toHaveLength(1));
    const failed = [caps(w), calls("win_caption"), told.map((f) => f.what), w.q(".slot")];
    also({ app_state: () => appState({ page: "profiles" }) });
    await fromRust("switcher", { what: "active", playing_changed: null, key: "k", error: null });
    await waitFor(() => expect(w.shown()).toEqual(["profiles"]));
    expect({ said, failed, then: [w.q("[role='alert']"), w.shell.eq] }).toEqual({
      said: `Couldn't open AutoEQ Studio: app_state: the settings went missing\nCheck ${LOG} for details.`,
      failed: [CAPS, [{ action: "close" }], ["Couldn't open AutoEQ Studio"], null],
      then: [null, "opening"],
    });
  });

  test("window: what it was opened with, or what the page before it kept, can't be read: the window opens all the same, on its screen, and the log has why", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    const fails = () => {
      throw cmdError("internal", "a fault");
    };
    also({ win_args: fails, session_load: fails });
    const told = faults();
    const w = await open();
    expect([caps(w), w.shown(), w.q("[role='alert']")]).toEqual([CAPS, ["devices"], null]);
    await waitFor(() =>
      expect(told.map((f) => f.what).sort()).toEqual([
        "Couldn't read what the page kept",
        "Couldn't read what the window was opened with",
      ]),
    );
    cleanup();
    // (all three: the log is named without its path)
    also({ app_state: fails });
    const v = await open();
    await waitFor(() => expect(v.q("[role='alert']")).toBeTruthy());
    expect([caps(v), v.q("[role='alert']").textContent]).toEqual([
      CAPS,
      "Couldn't open AutoEQ Studio: a fault\nCheck app.log for details.",
    ]);
  });

  test("window: a state that is long in coming: the top bar shows meanwhile, before Rust shows the window without its page; a screen chosen there stays", async () => {
    let give: ((s: AppState) => void) | undefined;
    also({ app_state: () => new Promise<AppState>((r) => (give = r)) });
    // (the page's own wait, the first that long, is held here and ends when the test says so; every other timer runs:
    // with a time factor of 3 waitFor's own is as long)
    const real = globalThis.setTimeout;
    let ends: (() => void) | undefined;
    vi.spyOn(globalThis, "setTimeout").mockImplementation(((f: () => void, ms?: number, ...rest: unknown[]) =>
      ms === LATE_MS && !ends ? real((ends = f) && (() => {}), 0) : real(f, ms, ...rest)) as typeof setTimeout);
    const opening = open();
    await waitFor(() => expect([ends, give]).not.toContain(undefined));
    const before = document.querySelector(".topbar");
    ends?.();
    const w = await opening;
    const late = [caps(w), w.q(".slot"), w.q("[role='alert']")];
    await fireEvent.click(w.tab("Settings"));
    give?.(appState({ page: "profiles" }));
    await waitFor(() => expect(w.shown()).toEqual(["settings"]));
    expect([before, late, LATE_MS < 5000]).toEqual([null, [CAPS, null, null], true]);
  });

  test("window: a change of the switcher while the window opens: its newer state shows, not the first one's late answer", async () => {
    const answers: ((s: AppState) => void)[] = [];
    let args: (() => void) | undefined;
    also({
      app_state: () => new Promise<AppState>((r) => answers.push(r)),
      win_args: () => new Promise((r) => (args = () => r({ log: LOG }))),
    });
    const opening = open();
    await waitFor(() => expect(answers).toHaveLength(1));
    await fromRust("switcher", { what: "active", playing_changed: null, key: "k", error: null });
    await waitFor(() => expect(answers).toHaveLength(2));
    answers[1](appState({ compare: COMPARE, version: "the newer" }));
    await new Promise((r) => setTimeout(r, 0));
    answers[0](appState({ version: "the older" }));
    await new Promise((r) => setTimeout(r, 0));
    args?.();
    const w = await opening;
    expect([w.shell.app.version, !!w.q("[data-bar='compare']")]).toEqual(["the newer", true]);
  });
});

describe("the bars", () => {
  test("window: the banner is Windows 11's warning bar (the warning sign in the warning colour, the words, the action), and the compare bar has the EQ sign in the accent's text colour and a symbol beside Enable it again", async () => {
    also({ app_state: () => appState({ banner: BANNERS.download, compare: COMPARE }) });
    const w = await open();
    const [banner, compare] = [w.q("[data-bar='banner']"), w.q("[data-bar='compare']")];
    const icons = (el: Element) => [...el.querySelectorAll<HTMLElement>("[data-icon]")].map((i) => i.dataset.icon);
    expect({
      bar: [banner.className, icons(banner), banner.querySelector("svg")?.getAttribute("aria-label")],
      words: [words(banner.querySelector("p")!), words(banner.querySelector("button")!)],
      compare: [icons(compare), words(compare.querySelector("strong")!), words(compare.querySelector("span")!)],
      back: words(compare.querySelector("button")!),
    }).toEqual({
      bar: ["infobar", ["warning", "download"], "Warning"],
      words: [BANNERS.download.words, "Get Equalizer APO"],
      compare: [["eq", "undo"], COMPARE.title, COMPARE.words],
      back: "Enable it again",
    });
  });

  test("window: the banner's Get Equalizer APO is plain, with its symbol (a notice's action), and stays on while offline: clicked, it says so in a bubble, nothing opened", async () => {
    let offline = true;
    also({
      app_state: () => appState({ banner: BANNERS.download, offline }),
      open_url: () => {
        if (offline) throw cmdError("offline", "Offline: untick Offline in Settings to open websites");
        return null;
      },
    });
    const w = await open();
    const b = w.q<HTMLButtonElement>("[data-guide='banner-action']");
    b.focus();
    await fireEvent.click(b);
    await waitFor(() => expect(bubble()).not.toBe(""));
    const said = bubble();
    offline = false;
    await fireEvent.click(b);
    expect({ said, on: !b.disabled, plain: b.className, asked: calls("open_url") }).toEqual({
      said: "Offline: untick Offline in Settings to open websites",
      on: true,
      plain: "btn",
      asked: [{ url: "https://sourceforge.net/projects/equalizerapo/" }, { url: "https://sourceforge.net/projects/equalizerapo/" }],
    });
  });

  test("window: the banner shows on Settings only when its own card doesn't say it, and on Make an EQ only its own (an EQ is on that can't play); its button opens Equalizer APO's folder, or the way to add AutoEQ Studio to it", async () => {
    const seen: Record<string, unknown> = {};
    also({ apo_open: null });
    for (const [name, banner] of Object.entries(BANNERS)) {
      also({ app_state: () => appState({ banner }) });
      const w = await open();
      const on: string[] = [];
      for (const tab of ["Make an EQ", "Devices", "Profiles", "Settings"]) {
        await fireEvent.click(w.tab(tab));
        if (w.q("[data-bar='banner']")) on.push(tab);
      }
      await fireEvent.click(w.tab("Devices"));
      if (name === "setup") w.shell.onSetUp(() => (seen.setUp = true));
      if (name !== "download") await fireEvent.click(w.q("[data-guide='banner-action']"));
      seen[name] = on;
      cleanup();
    }
    const all = ["Devices", "Profiles", "Settings"];
    expect({ ...seen, opened: calls("apo_open") }).toEqual({
      download: all,
      folder: all,
      setup: ["Devices", "Profiles"],
      setUp: true,
      opened: [{ what: "config" }],
    });
  });

  test("window: on Make an EQ the banner says that the EQ on can't play while Rust says so, and goes with it; its button opens APO's Configurator, or the way to add AutoEQ Studio", async () => {
    let state: Partial<AppState> = { page: "eq", eq_banner: DEVICE_BANNER };
    also({ apo_open: null, app_state: () => appState(state) });
    const w = await open();
    let setUp = 0;
    w.shell.onSetUp(() => setUp++);
    const now = () => w.q("[data-bar='banner'] p")?.textContent ?? null;
    const seen = [now()];
    await fireEvent.click(w.q("[data-guide='banner-action']"));
    // (the other screens: Devices says it on the device's card)
    await fireEvent.click(w.tab("Devices"));
    seen.push(now());
    await fireEvent.click(w.tab("Make an EQ"));
    state = { page: "eq", banner: BANNERS.setup, eq_banner: BANNERS.setup };
    await fromRust("switcher");
    await waitFor(() => expect(now()).toBe(BANNERS.setup.words));
    await fireEvent.click(w.q("[data-guide='banner-action']"));
    // (its EQ off to compare, say)
    state = { page: "eq", banner: BANNERS.setup, eq_banner: null };
    await fromRust("switcher");
    await waitFor(() => expect(now()).toBeNull());
    expect([seen, calls("apo_open"), setUp]).toEqual([[DEVICE_BANNER.words, null], [{ what: "configurator" }], 1]);
  });

  test("onoff: a bar at the window's top says a device's EQ is off for now on every screen; Enable it again turns it back on, and a refusal is said", async () => {
    also({
      app_state: () => appState({ compare: COMPARE }),
      sw_compare_toggle: () => {
        throw cmdError("words", "Couldn't write switcher.txt");
      },
    });
    const w = await open();
    const on: boolean[] = [];
    for (const tab of ["Make an EQ", "Devices", "Profiles", "Settings"]) {
      await fireEvent.click(w.tab(tab));
      on.push(!!w.q("[data-bar='compare']"));
    }
    await fireEvent.click(w.q("[data-guide='compare-back']"));
    await waitFor(() => expect(bubble()).toBe("Couldn't write switcher.txt"));
    expect([on, calls("sw_compare_toggle").length]).toEqual([[true, true, true, true], 1]);
  });
});

describe("the focus of a bar that goes", () => {
  test("onoff: Enable it again, which goes with its bar, gives the focus to the banner's button, or to the tab over it with no banner; one that goes by itself leaves the focus where you are", async () => {
    let state: Partial<AppState> = {};
    also({ app_state: () => appState(state), sw_compare_toggle: null });
    const w = await open();
    await fireEvent.click(w.tab("Devices"));
    const back = () => w.c.querySelector<HTMLElement>("[data-guide='compare-back']");
    const told = async (more: Partial<AppState>, there: boolean) => {
      state = more;
      await fromRust("switcher");
      await waitFor(() => expect(!!back()).toBe(there));
      await tick();
    };
    const goes = async (banner: AppState["banner"], from: () => HTMLElement) => {
      await told({ banner, compare: COMPARE }, true);
      from().focus();
      if (from() === back()) await fireEvent.click(back()!);
      await told({ banner }, false);
      const at = document.activeElement as HTMLElement;
      return at.dataset.guide ?? words(at);
    };
    expect([
      await goes(BANNERS.download, () => back()!),
      await goes(null, () => back()!),
      await goes(null, () => w.tab("Profiles")),
    ]).toEqual(["banner-action", "Devices", "Profiles"]);
  });
});

describe("Make an EQ opening", () => {
  const opened = (w: Awaited<ReturnType<typeof open>>) => words(w.q(".slot[data-screen='eq']"));

  test("window: Make an EQ clicked shows “Opening Make an EQ…” at once; the page takes its place when it says it is ready", async () => {
    let give: (() => void) | undefined;
    const code = async () => {
      await new Promise<void>((r) => (give = r));
      return StandIn;
    };
    also({ app_state: () => appState({ page: "eq" }) });
    const w = await open({ code });
    const loading = opened(w);
    give?.();
    await waitFor(() => expect(w.q(".box")).toBeTruthy());
    const making = [w.q(".middle").textContent, w.q(".box").inert, w.q(".box").classList.contains("unseen")];
    w.shell.eqReady({ guide: () => {} });
    await tick();
    expect({ loading, making, ready: [w.q(".middle"), w.q(".box").inert, w.q(".box").classList.contains("unseen")] }).toEqual({
      loading: "Opening Make an EQ…",
      making: ["Opening Make an EQ…", true, true],
      ready: [null, false, false],
    });
  });

  test("window: Make an EQ's code that can't be loaded (a damaged copy) is said where Make an EQ shows (“Couldn't open Make an EQ: …”, then the full path of the log), not “Opening Make an EQ…” for ever; nothing raises and the Guide doesn't wait", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    also({ app_state: () => appState({ page: "eq" }) });
    const told = faults();
    const w = await open({ code: () => Promise.reject(new Error("a part is missing")) });
    await waitFor(() => expect(w.shell.eq).toBe("failed"));
    await fireEvent.click(w.q("[data-guide='guide']"));
    await tick();
    expect([w.q(".middle").textContent, bubble()]).toEqual([
      `Couldn't open Make an EQ: a part is missing\nCheck ${LOG} for details.`,
      "",
    ]);
    // (what "for details" promises: the error with its stack, which Rust writes there)
    expect(told).toEqual([
      { window: "main", what: "Couldn't open Make an EQ", error: expect.stringMatching(/^Error: a part is missing\n\s+at /) },
    ]);
  });

  test("SH-WN-10: every screen that can't open says so where it would be and has its details in the log: one whose code can't be loaded, one that fails while it draws, and Make an EQ saying so itself", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    const told = faults();
    const w = await open({
      code: async (screen) => {
        if (screen === "devices") throw new Error("the code of Devices is missing");
        if (screen === "profiles") return Broken;
        return StandIn;
      },
    });
    await waitFor(() => expect(w.shell.errors.devices).toBeDefined());
    await fireEvent.click(w.tab("Profiles"));
    await waitFor(() => expect(w.shell.errors.profiles).toBeDefined());
    await fireEvent.click(w.tab("Make an EQ"));
    w.shell.eqFailed(new StudioError("words", "Couldn't read settings.json", "eq_open"));
    await waitFor(() => expect(told).toHaveLength(3));
    const said = [...w.c.querySelectorAll("[role='alert']")].map((p) => p.textContent?.split("\n")[0]);
    expect({ said: said.sort(), eq: w.shell.eq, told: told.map((f) => f.what) }).toEqual({
      said: [
        "Couldn't open Devices: the code of Devices is missing",
        "Couldn't open Make an EQ: Couldn't read settings.json",
        "Couldn't open Profiles: a fault while it draws",
      ],
      eq: "failed",
      told: ["Couldn't open Devices", "Couldn't open Profiles", "Couldn't open Make an EQ"],
    });
    expect([told[1].error, told[2].error]).toEqual([
      expect.stringMatching(/^Error: a fault while it draws\n\s+at [^]*Broken/),
      expect.stringMatching(/^StudioError: Couldn't read settings\.json\n[^]*\n\(the command eq_open\)$/),
    ]);
  });

  test("window: the Guide waits until Make an EQ is ready: while its code loads, while its page opens, and while a page built halfway (its controls there) isn't ready; then the Guide starts on the ready page", async () => {
    also({ app_state: () => appState({ page: "devices" }) });
    const w = await open();
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "performance"] });
    let started = 0;
    let shows = false;
    const page: EqPage = { guide: () => (started++, (shows = true)), guideShows: () => shows };
    w.shell.startGuide();
    w.shell.startGuide(); // (one at a time)
    await vi.advanceTimersByTimeAsync(0);
    const said = [w.shell.screen, bubble()];
    await vi.advanceTimersByTimeAsync(EQ_AGAIN_MS * 3);
    const waiting = started;
    w.shell.eqReady(page);
    await vi.advanceTimersByTimeAsync(EQ_AGAIN_MS);
    const then = started;
    w.shell.startGuide(); // (it shows: nothing more)
    const during = started;
    shows = false;
    w.shell.startGuide();
    expect({ said, waiting, then, during, after: started }).toEqual({
      said: ["eq", GUIDE_WAITS],
      waiting: 0,
      then: 1,
      during: 1,
      after: 2,
    });
  });

  test("window: the Guide asked for while Make an EQ opens is left when you go on to another screen (it started over that screen once the page was ready)", async () => {
    const w = await open();
    vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout", "performance"] });
    let started = 0;
    w.shell.startGuide();
    w.shell.show("profiles");
    await vi.advanceTimersByTimeAsync(EQ_AGAIN_MS);
    w.shell.eqReady({ guide: () => started++ });
    w.shell.show("eq");
    await vi.advanceTimersByTimeAsync(EQ_AGAIN_MS * 4);
    const left = started;
    w.shell.startGuide();
    expect([left, started]).toEqual([0, 1]);
  });
});

describe("what is kept and said", () => {
  test("window: as it hides, the page's parts are kept (session_save), one not made this time as it was; a page made again gets them back", async () => {
    also({ session_load: { eq: { run: 7 }, profiles: "as it was" } });
    vi.spyOn(console, "error").mockImplementation(() => {});
    const told = faults();
    const w = await open();
    const got = [w.shell.kept("eq"), w.shell.kept("devices")];
    w.shell.keep("eq", () => ({ run: 8 }));
    const out = w.shell.keep("devices", () => 1);
    w.shell.keep("settings", () => {
      throw new Error("a fault of its own");
    });
    out();
    await fromRust("window-hiding");
    expect([got, calls("session_save")]).toEqual([
      [{ run: 7 }, undefined],
      [{ eq: { run: 8 }, profiles: "as it was" }],
    ]);
    await waitFor(() => expect(told.map((f) => f.what)).toEqual(["Couldn't keep the part settings for the page made again"]));
  });

  test("window: what asked to run before it hides (a Guide that ends) runs before the page's parts are kept; one that fails is logged and holds nothing up, one taken out runs no more", async () => {
    vi.spyOn(console, "error").mockImplementation(() => {});
    const told = faults();
    const w = await open();
    let pane = "result";
    w.shell.keep("eq", () => ({ pane }));
    w.shell.beforeHiding(() => {
      throw new Error("a fault of its own");
    });
    const off = w.shell.beforeHiding(() => (pane = "choose"));
    await fromRust("window-hiding");
    off();
    pane = "result";
    await fromRust("window-hiding");
    expect(calls("session_save")).toEqual([{ eq: { pane: "choose" } }, { eq: { pane: "result" } }]);
    await waitFor(() => expect(told.map((f) => f.what)).toEqual(["Couldn't put the page back before it hides"]));
  });

  test("a quit waits for the page's saves: told once the last change is saved, also when a save fails", async () => {
    await open();
    const ended = vi.fn();
    onTestFinished(on("saves-done", ended));
    const answers: (() => void)[] = [];
    const sent: number[] = [];
    const save = newestLast<number>((v) => {
      sent.push(v);
      return new Promise<void>((r) => answers.push(r));
    }, 0);
    save(1);
    save(2);
    saving(Promise.reject(new Error("the disk is full")));
    await fromRust("quitting");
    const early = [ended.mock.calls.length, sent.length];
    answers[0]();
    await waitFor(() => expect(sent).toEqual([1, 2]));
    const between = ended.mock.calls.length;
    answers[1]();
    await waitFor(() => expect(ended).toHaveBeenCalledTimes(1));
    expect([early, between]).toEqual([[0, 1], 0]);
  });

  test("SH-ON-03: a screen's message shows at the button that asked, with Undo; Ctrl+Z does the same as Undo, once, and closes it", async () => {
    const w = await open();
    const undone = vi.fn();
    const b = w.q<HTMLButtonElement>(".slot:not([hidden]) .btn");
    for (const way of ["button", "key"]) {
      b.focus();
      await fireEvent.pointerDown(b);
      w.shell.say("Removed “EQ” from Headset (EarPods)", { undo: undone });
      await waitFor(() => expect(bubble()).toBe("Removed “EQ” from Headset (EarPods)"));
      if (way === "button") await fireEvent.click(document.querySelector(".bubble .undo") as HTMLElement);
      else await fireEvent.keyDown(document.activeElement ?? document.body, { key: "z", ctrlKey: true });
      await waitFor(() => expect(document.querySelector(".bubble .undo")).toBeNull());
    }
    await fireEvent.keyDown(document.activeElement ?? document.body, { key: "z", ctrlKey: true });
    expect(undone).toHaveBeenCalledTimes(2);
  });

  test("GH-B02: a message stays at least 6 s, 20 s with Undo, and longer when it has many words; a time asked for only makes it longer; with 0 it stays until the next one, and empty words close it", async () => {
    const w = await open();
    vi.useFakeTimers();
    const letters = "x".repeat(200);
    /** Shown until 1 ms before `ms`, gone at it? */
    const keeps = async (words: string, ms: number, o: Parameters<typeof w.shell.say>[1] = {}) => {
      w.shell.say(words, o);
      await vi.advanceTimersByTimeAsync(ms - 1);
      const before = bubble();
      await vi.advanceTimersByTimeAsync(1);
      return before === words && bubble() === "";
    };
    const seen = {
      short: await keeps("Saved.", 6000),
      "less asked for": await keeps("Saved.", 6000, { ms: 4000 }),
      "more asked for": await keeps("Saved.", 30000, { ms: 30000 }),
      undo: await keeps("Removed it.", 20000, { undo: () => {} }),
      "many words": await keeps(letters, 70 * 200),
    };
    w.shell.say("Until the next one.", { ms: 0 });
    await vi.advanceTimersByTimeAsync(60000);
    const stays = bubble();
    w.shell.say("");
    await vi.advanceTimersByTimeAsync(0);
    expect([seen, stays, bubble()]).toEqual([
      { short: true, "less asked for": true, "more asked for": true, undo: true, "many words": true },
      "Until the next one.",
      "",
    ]);
  });

  test("window: the settings' problem at the start and a file set aside later are each said once, in a box titled AutoEQ Studio with only OK, one after the other, with their words as they are", async () => {
    let waiting = ["Couldn't read settings.json. Backed it up as settings.json.bad.", "Two\nlines <b>x</b>"];
    also({
      notices_take: () => {
        const out = waiting;
        waiting = [];
        return out;
      },
    });
    const w = await open();
    const box = () => w.c.querySelector<HTMLDialogElement>("dialog");
    await waitFor(() => expect(box()).toBeTruthy());
    const seen: unknown[] = [];
    const read = () => [box()?.ariaLabel, box()?.querySelector(".words")?.textContent, words(box()!.querySelector(".win-foot")!)];
    seen.push(read());
    const names = conventionProblems(box()!);
    await fireEvent.click(box()!.querySelector("[data-guide='box-ok']")!);
    seen.push(read());
    await fireEvent(box()!, new Event("cancel", { cancelable: true }));
    seen.push(box());
    waiting = ["A file set aside"];
    await fromRust("set-aside", { words: "A file set aside" });
    await waitFor(() => expect(box()).toBeTruthy());
    seen.push(read()[1]);
    expect({ seen, names }).toEqual({
      seen: [
        ["AutoEQ Studio", "Couldn't read settings.json. Backed it up as settings.json.bad.", "OK"],
        ["AutoEQ Studio", "Two\nlines <b>x</b>", "OK"],
        null,
        "A file set aside",
      ],
      names: [],
    });
  });
});

test("windows: a window opened from a page: the keys typed there until it shows are dropped, then none (S6's rule 13)", async () => {
  let answer: (() => void) | undefined;
  also({ win_open: () => new Promise((r) => (answer = () => r("made"))) });
  const got: string[] = [];
  const hear = (e: KeyboardEvent) => got.push(e.key);
  window.addEventListener("keydown", hear);
  const opening = openWindow("find", { kind: "target" });
  await fireEvent.keyDown(document.body, { key: "a" });
  await waitFor(() => expect(answer).toBeTruthy());
  answer?.();
  const said = await opening;
  await fireEvent.keyDown(document.body, { key: "b" });
  window.removeEventListener("keydown", hear);
  expect([said, got, calls("win_open")]).toEqual(["made", ["b"], [{ label: "find", args: { kind: "target" } }]]);
});
