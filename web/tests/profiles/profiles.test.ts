// Profiles (src\screens\main\profiles) over a stand-in switcher: the table, a name typed in its place, Rename, Delete
// with its question, Edit in Make an EQ, Import EQ files and Open the profiles folder, and what a change keeps. Ported
// from tests\ui\test_profiles_screen.py, test_window_rules.py, test_screens_layout.py and test_fixes_kept.py (names
// kept). Renamed because Edit, Rename and Delete are each row's symbols now (demo I), not the chosen row's buttons
// above the table: "profiles: Edit in Make an EQ, Rename… and Delete… are off until a profile is chosen …", "profiles:
// Edit in Make an EQ has the tooltip of the text survey …", "profiles: Import EQ files… and Open the profiles folder
// first, a line, then …" and "profiles: Delete… asks first, … No its default …" (its buttons are Delete and Cancel).
// How wide the columns are is tests\layout\profiles'; the files, Rust's tests' and tests\e2e\devices.test.mts's.

import { cleanup, fireEvent, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { bubbleLayer, closeBubble } from "../../src/lib/ui";
import { OPENING } from "../../src/screens/main/profiles/profiles.svelte";
import { message, openScreen } from "../devices/open";
import { Stand } from "../devices/stand";
import { also, called, cmdError, conventionProblems, dialogs, useKit } from "../kit";
import { RUST, fromRust } from "../main/fixture";
import { stubLayout } from "../ui/stub-layout";

useKit(RUST);
bubbleLayer();

let stand: Stand;
beforeEach(() => {
  stubLayout();
  stand = new Stand();
});
afterEach(() => {
  closeBubble("say");
  cleanup();
  vi.restoreAllMocks();
});

type Screen = Awaited<ReturnType<typeof openScreen>>;
const calls = (name: string) => called().filter((c) => c.name === name).map((c) => c.args);
const open = () => openScreen("profiles", stand);
const click = (el: Element) => fireEvent.click(el);
const until = (ok: () => unknown) =>
  waitFor(() => {
    if (!ok()) throw new Error("not so yet");
  });
const row = (w: Screen, name: string) => w.all("tbody tr").find((r) => r.querySelector("td")!.textContent!.trim() === name)!;
const chosen = (w: Screen) => w.q("tbody tr.selected td")?.textContent?.trim() ?? null;
const box = (w: Screen) => w.by("prof-name") as HTMLInputElement | null;
async function dialog(title: string): Promise<HTMLDialogElement> {
  const at = `dialog[open][aria-label="${title}"]`;
  await until(() => document.querySelector(at));
  return document.querySelector(at)!;
}
const press = (d: HTMLElement, words: string) =>
  click([...d.querySelectorAll("button")].find((b) => b.textContent?.trim() === words)!);

describe("the table", () => {
  test("window: the profiles list", async () => {
    stand.profiles = stand.profiles.slice(0, 2);
    const w = await open();
    expect(w.names()).toEqual(["EarPods", "Samson"]);
  });

  test("profiles: no gray line above the table tells how to rename", async () => {
    const w = await open();
    expect(w.c.textContent).not.toContain("Double-click");
  });

  test("profiles: the profiles table sorts the names A to Z with numbers as numbers (EQ 2 before EQ 10)", async () => {
    // (Rust sorts them; the table keeps its order)
    const w = await open();
    expect(w.names()).toEqual(["Buds", "EarPods", "EQ 2", "EQ 10", "Samson"]);
  });

  test("profiles: a row has the profile's name, its EQ, the devices that have it and the file it came from, that one with its full path as its tooltip", async () => {
    stand.devices[1].profiles = ["p1"];
    stand.profiles[1].missing = true;
    const w = await open();
    const cells = (name: string) => [...row(w, name).querySelectorAll("td")].slice(0, 4).map((c) => c.textContent!.trim());
    expect([
      w.all("th").map((h) => h.textContent),
      cells("EarPods"),
      cells("Samson")[1].replace(/\s+/g, " "),
      cells("EQ 2")[2],
      row(w, "EarPods").querySelector("td:nth-child(4) .cut")!.getAttribute("aria-description"),
    ]).toEqual([
      ["Name", "EQ", "Used by", "From", ""],
      ["EarPods", "5 filters, pre-amp -4.1 dB", "Headset (EarPods), Speakers (Realtek(R) Audio)", "EarPods.txt"],
      "5 filters, pre-amp -4.1 dB (file missing)",
      "–",
      "C:\\Users\\you\\Documents\\AutoEQ Studio\\Saved EQs\\EarPods.txt",
    ]);
  });

  test("profiles: Import EQ files and Open the profiles folder above the table; an empty table tells the next step in one gray line", async () => {
    stand.profiles = [];
    const w = await open();
    expect([w.all(".bar button").map((b) => b.textContent!.trim()), w.names(), w.q("[data-empty]").textContent]).toEqual([
      ["Import EQ files", "Open the profiles folder"],
      [],
      "No profiles yet. Click Import EQ files, or create one in Make an EQ and click Use on device.",
    ]);
  });

  test("profiles: a click, or ↑ ↓ Home End, chooses a row; the chosen profile stays chosen when the table is drawn again, and when the page is made again", async () => {
    const w = await open();
    const seen = [chosen(w)];
    await click(row(w, "EQ 2").querySelector("td:nth-child(2)")!);
    seen.push(chosen(w));
    for (const key of ["ArrowDown", "End", "ArrowDown", "Home", "ArrowUp", "ArrowDown"]) {
      await fireEvent.keyDown(w.by("prof-table"), { key });
      seen.push(chosen(w));
    }
    stand.profiles.push({ id: "p0", name: "A new one" });
    await stand.tell("profiles");
    await until(() => w.names().length === 6);
    seen.push(chosen(w));
    also({ session_save: null });
    await fromRust("window-hiding");
    expect([seen, calls("session_save").at(-1)]).toEqual([
      [null, "EQ 2", "EQ 10", "Samson", "Samson", "Buds", "Buds", "EarPods", "EarPods"],
      { profiles: "p1" },
    ]);
  });

  test("access: on Profiles, every control has a name of its own for the Guide and a screen reader", async () => {
    stand.profiles = stand.profiles.slice(0, 2);
    const w = await open();
    expect([conventionProblems(w.q(".profiles")), w.all(".profiles button").map((b) => b.ariaLabel ?? b.textContent?.trim())]).toEqual([
      [],
      [
        "Import EQ files",
        "Open the profiles folder",
        ...["EarPods", "Samson"].flatMap((n) => [`Edit ${n} in Make an EQ`, `Rename ${n}`, `Delete ${n}`]),
      ],
    ]);
  });

  test("profiles: the profiles can't be read as the screen opens: it says why where they would be, and shows them once they can", async () => {
    let works = false;
    const answers = stand.handlers();
    stand.handlers = () => ({
      ...answers,
      sw_profiles: () => {
        if (!works) throw cmdError("internal", "sw_profiles: a fault");
        return stand.table();
      },
    });
    const opened = open();
    await until(() => document.querySelector("[data-screen='profiles'] [role='alert']"));
    const said = document.querySelector("[data-screen='profiles'] [role='alert']")!.textContent!.split("\n")[0];
    works = true;
    await stand.tell("profiles");
    expect([said, (await opened).names().length]).toEqual(["Couldn't open Profiles: sw_profiles: a fault", 5]);
  });
});

describe("its name", () => {
  test("window: Rename in Profiles asks for the name in the app's own window (its box, the profile's name in it, the button Rename) and gives the profile the name typed", async () => {
    const w = await open();
    await click(w.by("prof-rename:p2"));
    const d = await dialog("Rename the profile");
    const input = d.querySelector("input")!;
    const asked = [d.querySelector(".label")!.textContent, input.value, d.querySelector(".accent")!.textContent];
    await fireEvent.input(input, { target: { value: "Evening" } });
    await press(d, "Rename");
    await until(() => w.names().includes("Evening"));
    expect([asked, calls("sw_rename_profile")]).toEqual([["Its name", "Samson", "Rename"], [{ id: "p2", name: "Evening" }]]);
  });

  test("profiles: a double-click on a name, or F2, types it in its place: Enter keeps it (sent once), Esc doesn't, the focus elsewhere does; the table then has the focus", async () => {
    const w = await open();
    const type = async (words: string) => {
      expect([document.activeElement === box(w), box(w)!.selectionEnd]).toEqual([true, box(w)!.value.length]);
      await fireEvent.input(box(w)!, { target: { value: words } });
    };
    // (elsewhere in the row it is only chosen)
    await fireEvent.dblClick(row(w, "Samson").querySelector("td:nth-child(2)")!);
    const none = box(w);
    await fireEvent.dblClick(row(w, "Samson").querySelector("[data-name]")!);
    await type("Night");
    await fireEvent.keyDown(box(w)!, { key: "Enter" });
    await until(() => !box(w));
    const seen = [w.names().includes("Night"), chosen(w), w.focus()];
    await fireEvent.keyDown(w.by("prof-table"), { key: "F2" });
    await type("Not this");
    await fireEvent.keyDown(box(w)!, { key: "Escape" });
    await until(() => !box(w));
    seen.push(w.names().includes("Night"), w.focus());
    await fireEvent.keyDown(w.by("prof-table"), { key: "F2" });
    await type("Day");
    w.by("prof-import").focus();
    await until(() => !box(w));
    seen.push(w.names().includes("Day"), w.focus());
    // (the same name isn't sent)
    await fireEvent.dblClick(row(w, "Day").querySelector("[data-name]")!);
    await fireEvent.keyDown(box(w)!, { key: "Enter" });
    await until(() => !box(w));
    expect([none, seen, calls("sw_rename_profile")]).toEqual([
      null,
      [true, "Night", "prof-table", true, "prof-table", true, "prof-import"],
      [{ id: "p2", name: "Night" }, { id: "p2", name: "Day" }],
    ]);
  });

  test("profiles: a name that is refused puts the row back", async () => {
    const w = await open();
    await click(row(w, "Samson"));
    await fireEvent.keyDown(w.by("prof-table"), { key: "F2" });
    await fireEvent.input(box(w)!, { target: { value: "   " } });
    await fireEvent.keyDown(box(w)!, { key: "Enter" });
    await until(() => !box(w));
    expect([w.names().includes("Samson"), w.focus()]).toEqual([true, "prof-table"]);
  });

  test("profiles: a change while a name is typed in the table leaves the box, its words and the focus as they are; the box goes when its profile does", async () => {
    const w = await open();
    await click(row(w, "Samson"));
    await fireEvent.keyDown(w.by("prof-table"), { key: "F2" });
    await fireEvent.input(box(w)!, { target: { value: "Half a na" } });
    const first = box(w);
    stand.profiles.push({ id: "p0", name: "A new one" });
    await stand.tell("profiles");
    await until(() => w.names().length === 6);
    const kept = [box(w) === first, box(w)!.value, document.activeElement === first];
    stand.profiles = stand.profiles.filter((p) => p.id !== "p2");
    await stand.tell("profiles");
    await until(() => w.names().length === 5);
    await tick();
    expect([kept, box(w), w.focus(), calls("sw_rename_profile")]).toEqual([[true, "Half a na", true], null, "prof-table", []]);
  });
});

describe("Delete", () => {
  test("profiles: Delete asks first, the question titled by its command and Cancel its default (the file goes for good); Cancel keeps the profile", async () => {
    const w = await open();
    await click(w.by("prof-delete:p1"));
    const d = await dialog("Delete");
    const words = [...d.querySelectorAll("p")].map((p) => p.textContent);
    const look = [d.querySelector(".accent")!.textContent!.trim(), document.activeElement?.textContent?.trim()];
    await press(d, "Cancel");
    const kept = [calls("sw_delete_profile"), w.names().includes("EarPods")];
    await click(w.by("prof-delete:p4"));
    const alone = [...(await dialog("Delete")).querySelectorAll("p")].map((p) => p.textContent);
    expect([words, look, kept, alone]).toEqual([
      ["Delete “EarPods” and its file?", "This also removes it from Headset (EarPods)."],
      ["Cancel", "Cancel"],
      [[], true],
      ["Delete “EQ 10” and its file?"],
    ]);
  });

  test("profiles: Delete in the question deletes the profile, and the table has the focus; what went wrong is said", async () => {
    const w = await open();
    await click(w.by("prof-delete:p1"));
    await press(await dialog("Delete"), "Delete");
    await until(() => !w.names().includes("EarPods"));
    await until(() => w.focus() === "prof-table");
    also({
      sw_delete_profile: () => {
        throw cmdError("internal", "Couldn't delete the file: access is denied");
      },
    });
    await click(w.by("prof-delete:p2"));
    await press(await dialog("Delete"), "Delete");
    await until(() => message());
    expect([calls("sw_delete_profile"), message(), w.names().includes("Samson")]).toEqual([
      [{ id: "p1" }, { id: "p2" }],
      "Couldn't delete the file: access is denied",
      true,
    ]);
  });
});

describe("a message with Undo from before", () => {
  test("profiles: deleting a profile closes it, so that its Undo isn't taken for the delete's, and Ctrl+Z does nothing", async () => {
    const w = await open();
    let undone = 0;
    w.shell.say("Removed “Samson” from Headset (EarPods)", { undo: () => undone++ });
    await until(() => message());
    await click(w.by("prof-delete:p1"));
    await press(await dialog("Delete"), "Delete");
    await until(() => !w.names().includes("EarPods"));
    await until(() => w.focus() === "prof-table");
    await fireEvent.keyDown(document.activeElement!, { key: "z", code: "KeyZ", ctrlKey: true });
    expect([message(), undone]).toEqual(["", 0]);
  });
});

describe("Edit in Make an EQ", () => {
  test("profiles: Edit in Make an EQ is on each row while the feature shows it, with the survey's line in its tooltip and its Help entry; it shows Make an EQ, and the message while Make an EQ opens is the survey's", async () => {
    const w = await open();
    const b = w.by("prof-edit:p2");
    const look = [b.querySelector("svg")?.dataset.icon, b.getAttribute("aria-description"), b.dataset.help];
    const waits = vi.spyOn(w.shell, "whenEqOpens");
    await click(b);
    expect([look, w.shell.screen, waits.mock.calls[0][1], w.shell.goal]).toEqual([
      ["edit", "Edit in Make an EQ\nSave changes back with Use on device › Update", "#prof-edit"],
      "eq",
      OPENING,
      { screen: "eq", device: null, profile: "p2" },
    ]);
    expect(OPENING).toBe("Opening profile in Make an EQ…");
    // (given up: Make an EQ doesn't open it later)
    waits.mock.calls[0][2]!();
    expect(w.shell.goal).toBeNull();
  });

  test("profiles: without the feature “Edit in Make an EQ” no row has Edit", async () => {
    const w = await openScreen("profiles", stand, { state: { features: { mode: "basic", on: [], defaults: true, shown: [] } } });
    expect([w.all("[data-guide^='prof-edit']").length, w.all("[data-guide^='prof-rename']").length]).toEqual([0, 5]);
  });
});

describe("the files", () => {
  test("profiles: Import EQ files asks Windows for several EQ files, from the folder Rust gives; the files refused are in one box, a blank line between; cancelled, nothing is asked", async () => {
    const w = await openScreen("profiles", stand, { state: { import_folder: "C:\\Saved EQs" } });
    dialogs.answer("open many", null);
    await click(w.by("prof-import"));
    await tick();
    const paths = ["C:\\EQs\\One.txt", "C:\\EQs\\bad 1.txt", "C:\\EQs\\bad 2.txt"];
    dialogs.answer("open many", paths);
    await click(w.by("prof-import"));
    const d = await dialog("Import EQ files");
    const why = "No Equalizer APO filters, pre-amp, or GraphicEQ found";
    expect([w.names().includes("One"), d.querySelector(".words")!.textContent, calls("sw_import_profiles")]).toEqual([
      true,
      `bad 1.txt: ${why}\n\nbad 2.txt: ${why}`,
      [{ paths }],
    ]);
    expect(JSON.stringify(dialogs.asked)).toContain("EQ files");
  });

  test("profiles: Open the profiles folder opens it; a folder that isn't there is said in a box", async () => {
    const w = await open();
    also({ apo_open: null });
    await click(w.by("prof-folder"));
    also({
      apo_open: () => {
        throw cmdError("internal", "Folder not found: C:\\APO\\profiles");
      },
    });
    await click(w.by("prof-folder"));
    const d = await dialog("Open the folder");
    expect([calls("apo_open"), d.querySelector(".words")!.textContent]).toEqual([
      [{ what: "profiles" }, { what: "profiles" }],
      "Folder not found: C:\\APO\\profiles",
    ]);
  });
});
