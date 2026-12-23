// Devices (src\screens\main\devices) over a stand-in switcher: the list and the card, the EQ chosen, Rename, Remove and
// a profile's ✕ with their Undo, Add a profile, Equalizer APO's line with Check again, when it draws again and what
// keeps the focus. Ported from tests\ui\test_devices_screen.py, test_window_rules.py, test_screens_layout.py,
// test_screens_fit.py and test_onoff_hotkey.py (names kept, with 1.7.17's names of the controls in them: Examine again
// is Check again, and no control's name ends in "…" any more). What is laid out or needs real keys is
// tests\layout\devices'; what the switcher does, Rust's tests' and tests\e2e\devices.test.mts's.
// Not ported: "devices: Windows 11's symbols beside Rename…, Add a profile and Check again (their words unchanged), …"
// (demo I's words have no symbols beside them), and the checks of which answers of Equalizer APO's are kept and asked
// again, and of the line's words (rust\studio, rust\switcher).

import { cleanup, fireEvent, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import type { CheckLine } from "../../src/lib/api/types/CheckLine.gen";
import { bubbleLayer, closeBubble } from "../../src/lib/ui";
import { CHECKING, nextPlace } from "../../src/screens/main/devices/devices.svelte";
import { also, called, cmdError, conventionProblems, dialogs, useKit } from "../kit";
import { COMPARE, RUST, fromRust } from "../main/fixture";
import { stubLayout } from "../ui/stub-layout";
import { bubble, message, openScreen, undo } from "./open";
import { BAD, GOOD, NO_APO, Stand } from "./stand";

useKit(RUST);
bubbleLayer();

const KEY = "Headset|EarPods";
const AWAY = "Headphones|Buds";
let stand: Stand;

beforeEach(() => {
  stubLayout();
  stand = new Stand();
});
afterEach(() => {
  closeBubble("say");
  closeBubble("tell");
  cleanup();
  vi.restoreAllMocks();
});

type Screen = Awaited<ReturnType<typeof openScreen>>;
const calls = (name: string) => called().filter((c) => c.name === name).map((c) => c.args);
const open = () => openScreen("devices", stand);
const click = (el: Element) => fireEvent.click(el);
/** The page once `ok` holds (an answer of Rust's is in, and drawn). */
const until = (ok: () => unknown) =>
  waitFor(() => {
    if (!ok()) throw new Error("not so yet");
  });
const line = (w: Screen) => w.q(".check > p")?.textContent?.trim() ?? null;
const warned = (w: Screen) => w.q(".check")?.classList.contains("infobar") ?? null;
/** Equalizer APO answers when the test lets it. */
function slow() {
  const answers: ((l: CheckLine) => void)[] = [];
  stand.check = () => new Promise((r) => answers.push(r));
  return answers;
}
async function choose(w: Screen, name: string) {
  await click(w.all(".list-row").find((r) => r.querySelector(".name")!.textContent === name)!);
  await until(() => w.q("h2")?.textContent === name);
}
async function dialog(title: string): Promise<HTMLDialogElement> {
  await until(() => document.querySelector(`dialog[open][aria-label="${title}"]`));
  return document.querySelector(`dialog[open][aria-label="${title}"]`)!;
}
const press = (d: HTMLElement, words: string) =>
  click([...d.querySelectorAll("button")].find((b) => b.textContent?.trim() === words)!);

describe("the list and the card", () => {
  test("window: the device playing is chosen, and APO missing on it is said", async () => {
    stand.devices[0].apo = false;
    const w = await open();
    expect([w.chosen(), w.q("h2").textContent, w.q(".no-apo p").textContent]).toEqual(["Headset (EarPods)", "Headset (EarPods)", NO_APO]);
  });

  test("devices: a row has the device's name, then where it is and its EQ; its dot says playing, connected or not connected", async () => {
    const w = await open();
    expect(w.rows()).toEqual([
      ["Headset (EarPods)", "Active · EQ: EarPods"],
      ["Speakers (Realtek(R) Audio)", "Connected · EQ off"],
      ["Headphones (Buds)", "Not connected · EQ: Buds"],
    ]);
    expect(w.all(".list-row .dot").map((d) => ["playing", "connected", "away"].filter((k) => d.classList.contains(k)))).toEqual([
      ["playing"],
      ["connected"],
      ["away"],
    ]);
  });

  test("devices: a device whose EQ can't play says so in its row, with a dot of its own", async () => {
    stand.devices[0].blocked = true;
    const w = await open();
    expect([w.rows()[0], w.q(".list-row .dot").className.split(" ").includes("blocked")]).toEqual([["Headset (EarPods)", "Active · EQ not playing"], true]);
  });

  test("window: the device's choices are Off and its profile, the profile on", async () => {
    stand.devices[0].profiles = ["p1"];
    const w = await open();
    expect([w.eqs(), w.on()]).toEqual([["Off", "EarPods"], "dev-profile:p1"]);
  });

  test("devices: a click or ↑ ↓ Home End in the list choose a device, and its card shows; the choice stays when the list is drawn again, and goes to the first row when its device goes", async () => {
    const w = await open();
    await choose(w, "Headphones (Buds)");
    const seen = [w.chosen()];
    for (const key of ["ArrowUp", "ArrowUp", "ArrowUp", "End", "Home", "ArrowDown"]) {
      await fireEvent.keyDown(w.by("dev-list"), { key });
      seen.push(w.chosen());
    }
    await until(() => w.q("h2").textContent === "Speakers (Realtek(R) Audio)");
    await stand.tell("devices");
    await tick();
    seen.push(w.chosen());
    stand.devices.splice(1, 1);
    await stand.tell("devices");
    await until(() => w.rows().length === 2);
    seen.push(w.chosen());
    const [a, b, c] = ["Headset (EarPods)", "Speakers (Realtek(R) Audio)", "Headphones (Buds)"];
    expect(seen).toEqual([c, b, a, a, c, a, b, b, a]);
  });

  test("devices: an empty device list shows one gray line in its middle that tells the next step (UI-RULES 21), and the panel beside it does not say it again", async () => {
    stand.devices = [];
    const w = await open();
    expect([w.rows(), w.q("[data-empty]").textContent, w.q(".details").textContent!.trim(), w.c.textContent!.split("No playback").length]).toEqual([
      [],
      "No playback devices found. Connect one.",
      "",
      2,
    ]);
    // (the first one that comes is chosen)
    stand.devices = new Stand().devices.slice(1);
    await stand.tell("devices");
    await until(() => w.chosen() === "Speakers (Realtek(R) Audio)");
  });

  test("devices: a device's name with tags shows as its characters, in the card and in its tooltip", async () => {
    const name = '<b>Bold</b><img src="file://attacker.example/share/a.png">';
    stand.devices[0].label = name;
    const w = await open();
    expect([w.q("h2").textContent, w.c.querySelector("img, h2 b"), w.q(".list-row").getAttribute("aria-description")]).toEqual([
      name,
      null,
      `${name}\nActive · EQ: EarPods`,
    ]);
  });

  test("devices: the Make an EQ row has no tooltip; the card's last line has the hotkeys that are set", async () => {
    const w = await open();
    const last = () => w.q(".last").textContent;
    const lines = [last()];
    for (const [hotkey, onoff] of [["Ctrl+Alt+E", ""], ["", ""]]) {
      Object.assign(stand, { hotkey, onoff });
      await stand.tell("settings");
      const was = lines.at(-1);
      await until(() => last() !== was);
      lines.push(last());
    }
    await click(w.by("dev-add"));
    const make = [...document.querySelectorAll("[role='menuitem']")].find((r) => r.textContent?.trim() === "Make an EQ")!;
    expect([make.getAttribute("aria-description"), lines]).toEqual([
      null,
      [
        "Switch profiles in the tray menu or with Ctrl+Alt+E while active. Ctrl+Alt+Space: EQ off/on.",
        "Switch profiles in the tray menu or with Ctrl+Alt+E while active.",
        "Switch profiles in the tray menu.",
      ],
    ]);
  });

  test("onoff: a bar at the window's top says a device's EQ is off for now (how, the key, Switch it back on), and Devices its line, with no APO check meanwhile; Switch it back on ends it", async () => {
    stand.compare = KEY;
    const w = await openScreen("devices", stand, { state: { compare: COMPARE } });
    await tick();
    const off = [w.rows()[0][1], w.q("[data-bar='compare'] strong").textContent, w.by("dev-check"), calls("sw_check")];
    stand.compare = null;
    await stand.tell("active", KEY);
    await until(() => line(w) === GOOD.words);
    expect([off, w.rows()[0][1]]).toEqual([["Active · Compare: EQ off", COMPARE.title, null, []], "Active · EQ: EarPods"]);
  });

  test("off: Devices says under Off the pre-amp that it plays for the loudness of the device's last EQ, and the tray “same level”; with an EQ on, or Match loudness when EQ is off unticked, no line and a plain “EQ off”", async () => {
    const words = "Pre-amp -4.2 dB, for the same loudness as “EarPods”";
    stand.offNote = words;
    const w = await open();
    const under = () => w.by("dev-off").closest("label")!.querySelector(".sub")?.textContent ?? null;
    const seen = [under()];
    await click(w.by("dev-off"));
    await until(() => under() !== null);
    seen.push(under());
    stand.offNote = null;
    await stand.tell("settings");
    await until(() => under() === null);
    expect(seen).toEqual([null, words]);
  });

  test("access: on Devices, every control has a name of its own for the Guide and a Help entry where it has a key", async () => {
    stand.devices[0].apo = false;
    const w = await open();
    await until(() => line(w) === GOOD.words);
    expect(conventionProblems(w.q(".devices"))).toEqual([]);
    const names = w.all(".devices button").map((b) => b.ariaLabel ?? b.textContent?.trim());
    expect(names).toEqual([
      "Rename Headset (EarPods)",
      "Remove Headset (EarPods) from Devices",
      "Open APO's Configurator",
      "Rename EarPods",
      "Remove EarPods from this device",
      "Rename Samson",
      "Remove Samson from this device",
      "Add a profile",
      "Check again",
    ]);
  });

  test("devices: Remove is in the device's card, on for a connected device too (UI-RULES 25: a disabled button cannot be reached with the keyboard), with one tooltip; its name for a screen reader names the device; F1 opens its Help", async () => {
    const w = await open();
    const look = () => {
      const b = w.by("dev-remove") as HTMLButtonElement;
      return [b.disabled, b.getAttribute("aria-description"), b.ariaLabel, b.dataset.help];
    };
    const first = look();
    await choose(w, "Headphones (Buds)");
    const tip = "Its profiles stay in Profiles";
    expect([first, look()]).toEqual([
      [false, tip, "Remove Headset (EarPods) from Devices", "#dev-remove"],
      [false, tip, "Remove Headphones (Buds) from Devices", "#dev-remove"],
    ]);
  });

  test("devices: Rename… shows no tooltip and keeps its name and F1 tag; Examine again keeps its own tooltip, which a screen reader reads after its name; the line about Equalizer APO keeps its name and its tag for F1, and a screen reader reads its tooltip", async () => {
    stand.check = () => BAD;
    const w = await open();
    await until(() => line(w) === BAD.words);
    const [ren, again, words] = [w.by("dev-rename"), w.by("dev-check"), w.q(".check > p")];
    expect([
      [ren.getAttribute("aria-description"), ren.dataset.help],
      [again.textContent!.trim(), again.getAttribute("aria-description"), again.closest<HTMLElement>("[data-help]")!.dataset.help],
      [words.getAttribute("aria-description"), words.closest<HTMLElement>("[data-help]")!.dataset.help],
    ]).toEqual([
      [null, "#dev-rename"],
      ["Check again", "Run Equalizer APO's read-only Benchmark again and show full results", "#dev-check"],
      [BAD.answer, "#dev-check"],
    ]);
  });

  test("devices: the devices can't be read as the screen opens: it says why where they would be, and shows them once they can", async () => {
    let works = false;
    const answers = stand.handlers();
    stand.handlers = () => ({
      ...answers,
      sw_devices: ({ key }) => {
        if (!works) throw cmdError("internal", "sw_devices: a fault");
        return stand.view(key);
      },
    });
    const opened = open();
    await until(() => document.querySelector("[data-screen='devices'] [role='alert']"));
    const said = document.querySelector("[data-screen='devices'] [role='alert']")!.textContent;
    works = true;
    await stand.tell("devices");
    const w = await opened;
    expect([said!.split("\n")[0], w.rows().length]).toEqual(["Couldn't open Devices: sw_devices: a fault", 3]);
  });
});

describe("a device's EQ", () => {
  test("window: choosing Off switches the EQ off", async () => {
    const w = await open();
    await click(w.by("dev-off"));
    await until(() => w.rows()[0][1] === "Active · EQ off");
    expect([calls("sw_set_active"), w.on(), stand.device(KEY)?.on]).toEqual([[{ key: KEY }], "dev-off", undefined]);
  });

  test("window: one device panel at a time (the old one's parts are gone at once)", async () => {
    const w = await open();
    await click(w.by("dev-off"));
    await choose(w, "Headphones (Buds)");
    expect([w.eqs(), w.all("h2").length]).toEqual([["Off", "Buds"], 1]);
  });

  test("devices: EQs chosen quickly one after the other: the last one stays on, and the round button never goes back to one before", async () => {
    stand.devices[0].profiles = ["p1", "p2", "p3"];
    const w = await open();
    const { sw_set_active } = stand.handlers() as { sw_set_active: (a: unknown) => Promise<boolean> };
    const go: (() => void)[] = [];
    also({ sw_set_active: (a) => new Promise((r) => go.push(() => void sw_set_active(a).then(r))) });
    const seen: (string | null)[] = [];
    for (const name of ["dev-off", "dev-profile:p2", "dev-profile:p3"]) {
      await click(w.by(name));
      seen.push(w.on());
    }
    go[0]();
    await until(() => go.length === 2);
    seen.push(w.on());
    go[1]();
    await until(() => w.rows()[0][1] === "Active · EQ: Buds");
    seen.push(w.on());
    // (the one in the middle was passed by before its turn)
    expect([seen, calls("sw_set_active")]).toEqual([
      ["dev-off", "dev-profile:p2", "dev-profile:p3", "dev-profile:p3", "dev-profile:p3"],
      [{ key: KEY }, { key: KEY, profile: "p3" }],
    ]);
  });

  test("devices: an EQ that can't be set is said, and the round button of the one that is on is chosen again", async () => {
    const w = await open();
    also({
      sw_set_active: () => {
        throw cmdError("internal", "Couldn't write switcher.txt: access is denied");
      },
    });
    await click(w.by("dev-profile:p2"));
    await until(() => message());
    await until(() => w.on() === "dev-profile:p1");
    expect(message()).toBe("Couldn't write switcher.txt: access is denied");
  });
});

describe("its name", () => {
  test("window: a device's own name (Rename…) shown in the list, kept, Windows' name under it; empty: Windows' name again", async () => {
    const w = await open();
    const seen: unknown[] = [];
    for (const typed of ["  Dongle – KZ  ", ""]) {
      await click(w.by("dev-rename"));
      const d = await dialog("Rename the device");
      const box = d.querySelector("input")!;
      seen.push([box.value, box.placeholder, d.querySelector(".label")!.textContent, d.querySelector("p")!.textContent]);
      await fireEvent.input(box, { target: { value: typed } });
      await press(d, "Rename");
      const want = typed.trim() || "Headset (EarPods)";
      await until(() => w.chosen() === want && w.q("h2").textContent === want);
      seen.push(w.q(".who p").textContent);
    }
    expect([seen, calls("sw_rename_device")]).toEqual([
      [
        ["", "Headset (EarPods)", "Your name for this device", "Leave blank to use the Windows name"],
        "Active · Windows name: Headset (EarPods)",
        ["Dongle – KZ", "Headset (EarPods)", "Your name for this device", "Leave blank to use the Windows name"],
        "Active",
      ],
      [{ key: KEY, name: "  Dongle – KZ  " }, { key: KEY, name: "" }],
    ]);
  });

  test("devices: a change while a name is typed leaves the box and its words as they are; Cancel changes nothing", async () => {
    const w = await open();
    await click(w.by("dev-rename"));
    const d = await dialog("Rename the device");
    const box = d.querySelector("input")!;
    await fireEvent.input(box, { target: { value: "Half a na" } });
    stand.devices[0].on = "p2";
    await stand.tell("active", KEY);
    await until(() => w.on() === "dev-profile:p2");
    const kept = [box.isConnected, box.value, document.activeElement === box];
    await press(d, "Cancel");
    expect([kept, calls("sw_rename_device")]).toEqual([[true, "Half a na", true], []]);
  });

  test("devices: each profile's row on a device's card has Rename… (its symbol, with its name, tooltip and Help entry); it asks as Profiles' Rename… does", async () => {
    const w = await open();
    const b = w.by("dev-eq-rename:p2");
    const look = [b.ariaLabel, b.querySelector("svg")?.dataset.icon, b.getAttribute("aria-description"), b.dataset.help];
    await click(b);
    const d = await dialog("Rename the profile");
    const asked = [d.querySelector(".label")!.textContent, d.querySelector("input")!.value, d.querySelector(".accent")!.textContent];
    await press(d, "Cancel");
    expect([look, asked]).toEqual([
      ["Rename Samson", "rename", "Rename", "#dev-eq-rename"],
      ["Its name", "Samson", "Rename"],
    ]);
  });

  test("devices: the answer renames the profile and its file, and the card shows the new name", async () => {
    const w = await open();
    await click(w.by("dev-eq-rename:p2"));
    const d = await dialog("Rename the profile");
    await fireEvent.input(d.querySelector("input")!, { target: { value: "Night" } });
    await press(d, "Rename");
    await until(() => w.eqs().includes("Night"));
    expect([calls("sw_rename_profile"), w.by("dev-eq-rename:p2").ariaLabel]).toEqual([[{ id: "p2", name: "Night" }], "Rename Night"]);
  });
});

describe("Remove", () => {
  test("devices: a click on Remove for a connected device removes nothing, the device stays selected, and a bubble at Remove tells why; the same for a device that was connected after the last poll (its row then shows it connected)", async () => {
    const w = await open();
    const seen: unknown[] = [];
    for (const name of ["Headset (EarPods)", "Headphones (Buds)"]) {
      if (name !== w.chosen()) await choose(w, name);
      if (name === "Headphones (Buds)") stand.device(AWAY)!.dot = "connected"; // (plugged in, not polled yet)
      await click(w.by("dev-remove"));
      await until(() => bubble());
      seen.push([w.chosen(), w.rows().length, w.q(".selected .sub").textContent!.split(" · ")[0], bubble(), message()]);
      closeBubble("tell");
      await tick();
    }
    const why = "Disconnect this device before removing it";
    expect(seen).toEqual([
      ["Headset (EarPods)", 3, "Active", why, ""],
      ["Headphones (Buds)", 3, "Connected", why, ""],
    ]);
  });

  test("devices: a click on Remove removes the device (its profile stays in Profiles) and selects the row at the same place, with the keyboard in the list; the message names it, tells that it shows again when you connect it, and has Undo; Undo puts it back as it was and selects it", async () => {
    stand.device(AWAY)!.nickname = "My buds";
    const w = await open();
    await choose(w, "My buds");
    const before = w.rows();
    w.by("dev-remove").focus();
    await click(w.by("dev-remove"));
    await until(() => message());
    const off = [w.rows().length, w.chosen(), message(), !!undo(), w.focus(), stand.table().some((p) => p.name === "Buds")];
    await click(undo()!);
    await until(() => w.rows().length === 3);
    expect([off, w.rows(), w.chosen(), message()]).toEqual([
      [2, "Speakers (Realtek(R) Audio)", "Removed “My buds” from Devices. It will reappear when reconnected.", true, "dev-list", true],
      before,
      "My buds",
      "",
    ]);
  });

  test("devices: after a removal the list selects the row at the same place (or the last row) and the panel shows it; a device that Windows does not list shows no more (the message has no more words for it)", async () => {
    stand.devices.push({ key: "Old|1", label: "Headset (Old)", dot: "away", gone: true, apo: true, profiles: ["p2"] });
    const w = await open();
    const chosen: (string | null)[] = [];
    // (no other row chosen in between, though the event of the change comes before the command's answer)
    const watch = new MutationObserver(() => chosen.at(-1) !== w.chosen() && chosen.push(w.chosen()));
    await choose(w, "Headphones (Buds)");
    watch.observe(w.by("dev-list"), { subtree: true, childList: true, attributes: true });
    await click(w.by("dev-remove"));
    await until(() => message().includes("Buds"));
    const middle = [w.rows().map((r) => r[0]), w.q("h2").textContent];
    await click(w.by("dev-remove"));
    await until(() => message().includes("Old"));
    watch.disconnect();
    expect([middle, chosen, w.q("h2").textContent, message()]).toEqual([
      [["Headset (EarPods)", "Speakers (Realtek(R) Audio)", "Headset (Old)"], "Headset (Old)"],
      ["Headset (Old)", "Speakers (Realtek(R) Audio)"],
      "Speakers (Realtek(R) Audio)",
      "Removed “Headset (Old)” from Devices.",
    ]);
  });

  test("devices: Undo after the device was connected again (a new device) changes nothing and tells why; the list selects that device (its row, not only the panel)", async () => {
    const w = await open();
    await choose(w, "Headphones (Buds)");
    await click(w.by("dev-remove"));
    await until(() => message());
    stand.devices.push({ key: AWAY, label: "Headphones (Buds)", dot: "connected", apo: true, profiles: [] });
    await stand.tell("devices");
    await click(undo()!);
    await until(() => message().startsWith("Can't undo"));
    expect([message(), !!undo(), w.chosen(), w.eqs()]).toEqual(["Can't undo: “Headphones (Buds)” was reconnected", false, "Headphones (Buds)", ["Off"]]);
  });

  test("devices: Ctrl+Z puts a removed device back while the message shows", async () => {
    const w = await open();
    await choose(w, "Headphones (Buds)");
    await click(w.by("dev-remove"));
    await until(() => message());
    await fireEvent.keyDown(w.by("dev-list"), { key: "z", code: "KeyZ", ctrlKey: true });
    await until(() => w.rows().length === 3);
    expect([w.chosen(), message()]).toEqual(["Headphones (Buds)", ""]);
  });
});

describe("its profiles", () => {
  test("devices: a profile's ✕ removes it from the device and says so with Undo in a bubble; Undo puts it back in its place, the device's EQ as it was (Off stays off); deleted meanwhile, Undo says so", async () => {
    stand.devices[0].on = undefined;
    const w = await open();
    await click(w.by("dev-eq-remove:p1"));
    await until(() => message());
    const off = [w.eqs(), message(), !!undo()];
    await click(undo()!);
    await until(() => w.eqs().length === 3);
    const back = [w.eqs(), w.on(), message()];
    await click(w.by("dev-eq-remove:p2"));
    await until(() => message());
    stand.profiles = stand.profiles.filter((p) => p.id !== "p2");
    await click(undo()!);
    await until(() => message().startsWith("Can't"));
    expect([off, back, message()]).toEqual([
      [["Off", "Samson"], "Removed “EarPods” from Headset (EarPods)", true],
      [["Off", "EarPods", "Samson"], "dev-off", ""],
      "Can't undo: “Samson” was deleted from Profiles",
    ]);
  });

  test("devices: the menu of Add a profile sorts the profiles A to Z with numbers as numbers (EQ 2 before EQ 10)", async () => {
    const w = await open();
    await click(w.by("dev-add"));
    const rows = [...document.querySelectorAll(".menu [role='menuitem'], .menu [role='separator']")].map((r) => r.textContent!.trim() || "|");
    // (ends with Import EQ files and Make an EQ, after a line)
    expect(rows).toEqual(["Buds", "EQ 2", "EQ 10", "|", "Import EQ files", "Make an EQ"]);
  });

  /** A row of Add a profile's menu chosen. */
  async function add(w: Screen, words: string) {
    await click(w.by("dev-add"));
    await click([...document.querySelectorAll("[role='menuitem']")].find((r) => r.textContent?.trim() === words)!);
  }

  test("devices: a profile added goes at the end of the device's EQs and is on; Make an EQ shows Make an EQ", async () => {
    const w = await open();
    await add(w, "Buds");
    await until(() => w.eqs().length === 4);
    const seen = [w.eqs(), w.on(), calls("sw_add_to_device")];
    await add(w, "Make an EQ");
    expect([seen, w.shell.screen]).toEqual([
      [["Off", "EarPods", "Samson", "Buds"], "dev-profile:p3", [{ key: KEY, id: "p3", switch_on: true }]],
      "eq",
    ]);
  });

  test("devices: Import EQ files in Add a profile puts the files on this device, the first switched on; the files refused are in one box", async () => {
    const w = await open();
    const paths = ["C:\\EQs\\One.txt", "C:\\EQs\\bad 1.txt", "C:\\EQs\\Two.txt", "C:\\EQs\\bad 2.txt"];
    dialogs.answer("open many", paths);
    await add(w, "Import EQ files");
    const box = await dialog("Import EQ files");
    const why = "No Equalizer APO filters, pre-amp, or GraphicEQ found";
    expect([w.eqs(), w.on(), box.querySelector(".words")!.textContent, calls("sw_import_profiles")]).toEqual([
      ["Off", "EarPods", "Samson", "One", "Two"],
      "dev-profile:new-One.txt",
      `bad 1.txt: ${why}\n\nbad 2.txt: ${why}`,
      [{ paths, device: KEY }],
    ]);
  });

  test("devices: Open APO's Configurator opens it; what went wrong is said", async () => {
    stand.devices[0].apo = false;
    const w = await open();
    also({
      apo_open: () => {
        throw cmdError("internal", "Couldn't open APO Configurator: it isn't there");
      },
    });
    await click(w.by("dev-configurator"));
    await until(() => message());
    const said = [calls("apo_open"), message()];
    stand.configurator = false;
    await stand.tell("apo");
    await until(() => !w.by("dev-configurator"));
    expect([said, w.q(".no-apo p").textContent]).toEqual([
      [[{ what: "configurator" }], "Couldn't open APO Configurator: it isn't there"],
      NO_APO,
    ]);
  });
});

describe("does the EQ apply?", () => {
  test("window: Check again asks APO for the device's endpoint and says all it found in a bubble at Examine again (its EQ applies, but APO isn't on the device); the device's line shows the rest, not a second warning bar", async () => {
    stand.devices[0].apo = false;
    const w = await open();
    await until(() => line(w) === GOOD.words);
    const rest: CheckLine = {
      words: "“EarPods” will apply when APO is enabled on this device",
      look: "muted",
      answer: "APO is using “EarPods”: device section found and EQ file loaded. But Equalizer APO isn't installed on this device",
    };
    stand.check = () => rest;
    await click(w.by("dev-check"));
    await until(() => bubble());
    expect([calls("sw_check").at(-1), bubble(), line(w), w.q(".check > p").className.includes("muted"), warned(w), w.all(".infobar").length]).toEqual([
      { key: KEY, force: true },
      rest.answer,
      rest.words,
      true,
      false,
      1,
    ]);
  });

  test("window: Check again asks APO for the device's endpoint and says all it found in a bubble at the Examine again that shows (the profile is selected, but APO isn't loading its file); the device's line says it too, as a warning bar in the line's place", async () => {
    const w = await open();
    await until(() => line(w) === GOOD.words);
    const good = [w.q(".check > p").classList.contains("good"), warned(w)];
    stand.check = () => BAD;
    await click(w.by("dev-check"));
    await until(() => bubble());
    expect([good, bubble(), line(w), warned(w), w.q(".check svg[data-icon='warning']")?.getAttribute("aria-label")]).toEqual([
      [true, false],
      BAD.answer,
      BAD.words,
      true,
      "Warning",
    ]);
  });

  test("devices: Examine again shows no message while it waits; the line says “Checking Equalizer APO…”, then a bubble at Examine again shows the result", async () => {
    const w = await open();
    await until(() => line(w) === GOOD.words);
    const answers = slow();
    await click(w.by("dev-check"));
    const wait = [line(w), message(), bubble()];
    answers[0](BAD);
    await until(() => bubble());
    expect([wait, bubble(), message()]).toEqual([[CHECKING, "", ""], BAD.answer, ""]);
  });

  test("devices: while Equalizer APO is asked again after a bad answer, “Checking Equalizer APO…” is in a note's gray, not in the warning's colour", async () => {
    stand.check = () => BAD;
    const w = await open();
    await until(() => warned(w));
    slow();
    await click(w.by("dev-check"));
    expect([line(w), warned(w), w.q(".check > p").className.includes("muted")]).toEqual([CHECKING, false, true]);
  });

  test("devices: an answer of Examine again that comes with the device's card out of sight is the window's message, with the device's name, not a bubble at a hidden button", async () => {
    const w = await open();
    await until(() => line(w) === GOOD.words);
    const answers = slow();
    const seen: unknown[] = [];
    // (another screen shown meanwhile; then another device chosen)
    await click(w.by("dev-check"));
    await click(w.tab("Settings"));
    answers.pop()!(BAD);
    await until(() => message());
    seen.push([message(), bubble()]);
    closeBubble("say");
    await click(w.tab("Devices"));
    await click(w.by("dev-check"));
    const mine = answers.pop()!;
    await choose(w, "Headphones (Buds)");
    mine(BAD);
    await until(() => message());
    seen.push([message(), bubble(), line(w) === BAD.words]);
    expect(seen).toEqual([
      [`Headset (EarPods): ${BAD.answer}`, ""],
      [`Headset (EarPods): ${BAD.answer}`, "", false],
    ]);
  });

  test("devices: Check again for a device that Windows doesn't have says to connect it, and the line says so too", async () => {
    const w = await open();
    await until(() => line(w) === GOOD.words);
    const off: CheckLine = { words: "Not connected: connect this device to check its EQ", look: "muted", answer: "Not connected: connect this device to check its EQ" };
    also({
      sw_check: ({ force }) => {
        if (force) throw cmdError("internal", "Device not found in Windows. Connect it first.");
        return off;
      },
    });
    await click(w.by("dev-check"));
    await until(() => bubble() && line(w) === off.words);
    // (a tooltip that says no more than the line isn't shown)
    expect([bubble(), w.q(".check > p").getAttribute("aria-description")]).toEqual(["Device not found in Windows. Connect it first.", null]);
  });

  test("devices: an answer that Rust kept comes without “Checking Equalizer APO…”; one that takes longer says it, and an older answer never takes the place of a newer one", async () => {
    const w = await open();
    await until(() => line(w) === GOOD.words);
    const answers = slow();
    vi.useFakeTimers();
    try {
      const seen: unknown[] = [];
      await stand.tell("active", KEY);
      await vi.advanceTimersByTimeAsync(20);
      seen.push(line(w));
      await vi.advanceTimersByTimeAsync(200);
      seen.push(line(w));
      await stand.tell("active", KEY);
      await vi.advanceTimersByTimeAsync(20);
      answers[1](BAD);
      await vi.advanceTimersByTimeAsync(1);
      answers[0](GOOD);
      await vi.advanceTimersByTimeAsync(300);
      seen.push(line(w));
      expect(seen).toEqual([GOOD.words, CHECKING, BAD.words]);
    } finally {
      vi.useRealTimers();
    }
  });

  test("devices: Equalizer APO is asked only for the line in sight: not while another screen shows or the window is hidden, and again when Devices shows", async () => {
    const w = await open();
    await until(() => line(w) === GOOD.words);
    const n = () => calls("sw_check").length;
    const seen = [n()];
    await click(w.tab("Settings"));
    await stand.tell("active", KEY);
    await until(() => calls("sw_devices").length === 2);
    await tick();
    seen.push(n());
    await click(w.tab("Devices"));
    await until(() => n() === 2);
    also({ session_save: null });
    await fromRust("window-hiding");
    await stand.tell("apo");
    await until(() => calls("sw_devices").length === 3);
    await tick();
    seen.push(n());
    expect(seen).toEqual([1, 1, 2]);
  });
});

describe("drawn again", () => {
  test("devices: a change draws the screen while the window shows; hidden, only a change of the profiles or of Equalizer APO does, and the window shown again draws it once", async () => {
    const w = await open();
    const n = () => calls("sw_devices").length;
    const seen: number[] = [n()];
    for (const what of ["devices", "profiles", "active", "settings", "apo"] as const) await stand.tell(what);
    seen.push(n());
    await fromRust("window-hiding");
    for (const what of ["devices", "active", "settings"] as const) await stand.tell(what);
    seen.push(n());
    for (const what of ["profiles", "apo"] as const) await stand.tell(what);
    seen.push(n());
    stand.devices[0].on = "p2";
    await fireEvent.focus(window);
    await fireEvent.focus(window);
    await until(() => w.on() === "dev-profile:p2");
    seen.push(n());
    expect(seen).toEqual([1, 6, 6, 8, 9]);
  });

  test("tray: Add a profile…, under the playing device, asks for Devices on that device, and Devices then shows it, not the device clicked last", async () => {
    const w = await open();
    await choose(w, "Headphones (Buds)");
    await click(w.tab("Profiles"));
    await fromRust("nav", { screen: "devices", device: KEY, profile: null });
    await until(() => w.q("h2")?.textContent === "Headset (EarPods)");
    expect([w.shown(), w.chosen(), w.shell.goal]).toEqual([["devices"], "Headset (EarPods)", null]);
  });

  test("devices: the page made again shows the device chosen before, and keeps the width of the list", async () => {
    also({ session_load: { devices: { chosen: AWAY, width: 300 } } });
    const w = await open();
    also({ session_save: null });
    await fromRust("window-hiding");
    expect([w.chosen(), w.q(".devices").style.getPropertyValue("--list"), calls("session_save").at(-1)]).toEqual([
      "Headphones (Buds)",
      "300px",
      { devices: { chosen: AWAY, width: 300 } },
    ]);
  });
});

describe("the focus", () => {
  test("devices: the card made again keeps the focus on Rename…, Remove and Open APO's Configurator", async () => {
    stand.devices[0].apo = false;
    const w = await open();
    const seen: (string | null)[] = [];
    for (const name of ["dev-rename", "dev-remove", "dev-configurator"]) {
      w.by(name).focus();
      const n = calls("sw_devices").length;
      stand.profiles[1].name += "!";
      await stand.tell("profiles");
      await until(() => calls("sw_devices").length > n && w.eqs()[2] === stand.profiles[1].name);
      seen.push(w.focus());
    }
    expect(seen).toEqual(["dev-rename", "dev-remove", "dev-configurator"]);
  });

  test("devices: the device list keeps the focus when the card is made again (the card's panel took it)", async () => {
    const w = await open();
    w.by("dev-list").focus();
    stand.devices[0].profiles = [];
    await stand.tell("active", KEY);
    await until(() => w.eqs().length === 1);
    expect(w.focus()).toBe("dev-list");
  });

  test("devices: after a profile selected with the keyboard, the focus moved to Off stays on Off when the card is made again for another reason (the selection before gave the focus to that profile)", async () => {
    const w = await open();
    w.by("dev-profile:p2").focus();
    await click(w.by("dev-profile:p2"));
    await until(() => w.rows()[0][1].endsWith("Samson"));
    const after = w.focus();
    w.by("dev-off").focus();
    stand.profiles[0].name = "Pods";
    await stand.tell("profiles");
    await until(() => w.eqs().includes("Pods"));
    expect([after, w.focus()]).toEqual(["dev-profile:p2", "dev-off"]);
  });

  test("devices: when a row goes, the focus goes to the row now in its place, else the last one, else Add a profile; a control that goes gives it to Add a profile", async () => {
    stand.devices[0].apo = false;
    stand.devices[0].profiles = ["p1", "p2", "p3"];
    const w = await open();
    const seen: (string | null)[] = [];
    // (taken off elsewhere: in Profiles, or by Undo)
    for (const [name, gone] of [["dev-eq-rename:p2", "p2"], ["dev-profile:p3", "p3"], ["dev-eq-remove:p1", "p1"]]) {
      w.by(name).focus();
      stand.devices[0].profiles = stand.devices[0].profiles.filter((p) => p !== gone);
      await stand.tell("active", KEY);
      await until(() => !w.by(name));
      await tick();
      seen.push(w.focus());
    }
    w.by("dev-configurator").focus();
    stand.devices[0].apo = true;
    await stand.tell("devices");
    await until(() => !w.by("dev-configurator"));
    await tick();
    seen.push(w.focus());
    expect(seen).toEqual(["dev-eq-rename:p3", "dev-profile:p1", "dev-add", "dev-add"]);
    expect(nextPlace("dev-rename", [], [])).toBe("dev-add");
  });

  test("devices: a click on Examine again in the device's card keeps the focus on the Examine again that shows, while Equalizer APO is asked and after its answer, and the next Space asks again: with the warning bar or the line at the start, and a bad or a good new answer (the part that hid gave the focus to the window's Make an EQ button, where the next Space opened Make an EQ)", async () => {
    const seen: Record<string, unknown> = {};
    const want: Record<string, unknown> = {};
    for (const start of [BAD, GOOD]) {
      for (const next of [BAD, GOOD]) {
        stand.check = () => start;
        const w = await open();
        await until(() => line(w) === start.words);
        const answers = slow();
        const again = w.by("dev-check");
        again.focus();
        await click(again);
        const wait = [w.focus(), warned(w)];
        answers[0](next);
        await until(() => line(w) === next.words);
        await click(document.activeElement!);
        const name = `${start.look}, then ${next.look}`;
        seen[name] = [wait, w.focus(), w.by("dev-check") === again, answers.length];
        want[name] = [["dev-check", false], "dev-check", true, 2];
        cleanup();
      }
    }
    expect(seen).toEqual(want);
  });

  test("devices: Examine again keeps the focus when the EQ hotkey changes the device's EQ while Examine again in the warning bar has the focus: on the Examine again of the line while Equalizer APO is asked again, then on the one of the warning bar (the focus went to Add a profile)", async () => {
    stand.check = () => BAD;
    const w = await open();
    await until(() => warned(w));
    w.by("dev-check").focus();
    const answers = slow();
    stand.devices[0].on = "p2";
    await stand.tell("active", KEY);
    await until(() => line(w) === CHECKING);
    const wait = [w.focus(), warned(w)];
    answers.at(-1)!(BAD);
    await until(() => warned(w));
    expect([wait, w.focus()]).toEqual([["dev-check", false], "dev-check"]);
  });
});
