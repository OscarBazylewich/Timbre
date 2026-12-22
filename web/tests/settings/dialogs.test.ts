// Settings' dialogs with Rust and Windows' own dialogs stood in for: Set up, your files' folder (Change, and the move
// offered at Make an EQ's first opening) and backups. Ported from tests\ui\test_setup_dialog.py (names kept; what fits
// is tests\layout\settings') and, for what they ask and send, from your_files.py, settings_screen.py and
// setup_dialog.py.

import { afterEach, beforeEach, describe, expect, onTestFinished, test } from "vitest";
import { cleanup, fireEvent, waitFor } from "@testing-library/svelte";
import { tick } from "svelte";
import { on } from "../../src/lib/api/events";
import type { PageFault } from "../../src/lib/api/types/PageFault.gen";
import { bubbleLayer, closeBubble } from "../../src/lib/ui";
import { boxes } from "../../src/screens/main/boxes.svelte";
import { offerMove } from "../../src/screens/main/settings/folder";
import { savesDone, saving, savesWait } from "../../src/screens/main/settings/saves";
import { openSetUp } from "../../src/screens/main/settings/setup";
import { also, called, cmdError, conventionProblems, dialogs, useKit } from "../kit";
import { BANNERS, fromRust, open as openWindow } from "../main/fixture";
import { DOCUMENTS, FILES, Rust, SETUP, SETUP_FULL, apoState, settings } from "./fixture";

useKit();
bubbleLayer();

let rust: Rust;
beforeEach(() => {
  rust = new Rust();
  also(rust.handlers);
});
afterEach(async () => {
  closeBubble("say");
  boxes.clear();
  // (a dialog left open answers as Esc does: one at a time may be open)
  for (const d of document.querySelectorAll("dialog[open]")) await fireEvent(d, new Event("cancel", { cancelable: true }));
  await tick();
  cleanup();
  document.querySelectorAll("dialog").forEach((d) => d.parentElement?.remove());
});

const calls = (name: string) => called().filter((c) => c.name === name).map((c) => c.args);
const order = (...names: string[]) => called().map((c) => c.name as string).filter((n) => names.includes(n));
const words = (el: Element | null | undefined) => (el?.textContent ?? "").replace(/\s+/g, " ").trim();
const bubble = () => words(document.querySelector(".bubble .words"));
const dialog = () => [...document.querySelectorAll<HTMLDialogElement>("dialog[open]")].at(-1);
const paragraphs = () => [...(dialog()?.querySelectorAll(".win-body p") ?? [])].map((p) => p.textContent);
const foot = () => [...(dialog()?.querySelectorAll<HTMLButtonElement>(".win-foot button") ?? [])];
const asks = () => waitFor(() => expect(foot().some((b) => !b.disabled)).toBe(true));
const click = async (text: string) => {
  await asks();
  await fireEvent.click(foot().find((b) => words(b) === text)!);
  await tick();
};
const closed = () => waitFor(() => expect(dialog()).toBeUndefined());

describe("Set up", () => {
  const TITLE = "Add AutoEQ Studio to Equalizer APO";
  const open = async () => {
    const w = await settings();
    await fireEvent.click(w.ctl("apo-add"));
    await waitFor(() => expect(dialog()?.ariaLabel).toBe(TITLE));
    return w;
  };
  beforeEach(() => rust.put({ apo: apoState("not") }));

  test("set up: with nothing of yours in config.txt it only says what it adds; Cancel, ✕ and Esc add nothing, and the button has the focus again", async () => {
    const w = await settings();
    const [heads, texts]: [string[], (string | null | undefined)[]] = [[], []];
    for (const how of ["cancel", "x", "esc"]) {
      w.ctl("apo-add").focus();
      await fireEvent.click(w.ctl("apo-add"));
      await waitFor(() => expect(dialog()?.ariaLabel).toBe(TITLE));
      heads.push(...[...dialog()!.querySelectorAll("h3")].map(words));
      texts.push(words(dialog()!.querySelector(".win-body")));
      if (how === "cancel") await click("Cancel");
      else if (how === "x") await fireEvent.click(w.ctl("setup-close"));
      else await fireEvent(dialog()!, new Event("cancel", { cancelable: true }));
      await closed();
    }
    expect([heads, new Set(texts), calls("apo_add"), calls("apo_setup_info").length]).toEqual([
      [],
      new Set([
        "Adds one line to APO's config.txt to load your active EQ for each device. A backup (config.txt.autoeq-studio-backup) is saved first.",
      ]),
      [],
      3,
    ]);
  });

  test("set up: Set up is its main action (in the accent, Enter's), on Windows 11's band of buttons below the words", async () => {
    await open();
    const [cancel, add] = foot();
    expect([words(cancel), words(add), cancel.matches(".accent"), add.matches(".accent"), document.activeElement === add]).toEqual([
      "Cancel",
      "Add to APO",
      false,
      true,
      true,
    ]);
    // (Enter presses it from a tick box too; on Cancel, Enter is Cancel's)
    dialog()!.focus();
    await fireEvent.keyDown(dialog()!, { key: "Enter" });
    await closed();
    expect(calls("apo_add").length).toBe(1);
  });

  test("set up: its two lists have names a screen reader reads (the lines on in config.txt, the EQ files to add)", async () => {
    rust.setup = SETUP_FULL;
    await open();
    const lines = dialog()!.querySelector("[aria-label='Enabled lines in config.txt']")!;
    const files = dialog()!.querySelector("[aria-label='EQ files to add as profiles']")!;
    expect([[...lines.children].map((l) => l.textContent), [...files.querySelectorAll("label")].map(words)]).toEqual([
      SETUP_FULL.others,
      SETUP_FULL.files.map((f) => f.name),
    ]);
    expect(conventionProblems(dialog()!)).toEqual([]);
  });

  test("set up: each part shows with everything ticked, and what you leave ticked is what it asks for; then Remove AutoEQ Studio from APO has the focus", async () => {
    rust.setup = SETUP_FULL;
    const w = await open();
    const d = dialog()!;
    const heads = [...d.querySelectorAll("h3")].map(words);
    const boxesOf = [...d.querySelectorAll<HTMLInputElement>("input")];
    const start = boxesOf.every((b) => b.checked);
    const named = d.textContent!.includes("“Import EQ files” in Profiles");
    await fireEvent.click(w.ctl("setup-file-3"));
    await fireEvent.click(w.ctl("setup-file-1"));
    await fireEvent.click(w.ctl("setup-file-1"));
    await fireEvent.click(w.ctl("setup-switcher-quit"));
    await click("Add to APO");
    await closed();
    await waitFor(() => expect(document.activeElement).toBe(w.ctl("apo-remove")));
    expect([heads, start, named, calls("apo_add")]).toEqual([
      ["Lines in config.txt", "EQ files", "EQ Switcher"],
      true,
      true,
      [
        {
          turn_off: true,
          files: SETUP_FULL.files.filter((_, i) => i !== 2).map((f) => f.path),
          eq_switcher_autostart_off: true,
          eq_switcher_quit: false,
        },
      ],
    ]);
  });

  test("set up: with the lines left on, no line says that an EQ file becomes the active EQ; EQ Switcher's part shows only what there is of it", async () => {
    rust.setup = { ...SETUP, others: ["Preamp: -6 dB"], eq_switcher_running: true, playing_note: SETUP_FULL.playing_note };
    const w = await open();
    const says = () => dialog()!.textContent!.includes(SETUP_FULL.playing_note!);
    const before = says();
    await fireEvent.click(w.ctl("setup-disable"));
    const after = says();
    const ticks = [...dialog()!.querySelectorAll("section:last-of-type label")].map(words);
    await click("Add to APO");
    await closed();
    expect([before, after, ticks, calls("apo_add")]).toEqual([
      true,
      false,
      ["Close EQ Switcher (it is open, and two apps that change EQs can cause problems)"],
      [{ turn_off: false, files: [], eq_switcher_autostart_off: false, eq_switcher_quit: true }],
    ]);
  });

  test("set up: a config.txt that can't be written is said in a box over it, and it stays open; what else went wrong is said after it is added", async () => {
    also({
      apo_add: () => {
        throw cmdError("words", "Couldn't update config.txt: access denied");
      },
    });
    const w = await open();
    await click("Add to APO");
    await waitFor(() => expect(boxes.shown).toEqual({ title: "Add AutoEQ Studio to APO", words: "Couldn't update config.txt: access denied" }));
    boxes.closed();
    await tick();
    const still = dialog()?.ariaLabel;
    also({
      apo_add: () => {
        rust.put({ apo: apoState("linked") });
        return { problems: ["old.txt: not an EQ file"], words: "old.txt: not an EQ file" };
      },
    });
    await click("Add to APO");
    await waitFor(() => expect(boxes.shown?.words).toBe("old.txt: not an EQ file"));
    boxes.closed();
    await waitFor(() => expect(document.activeElement).toBe(w.ctl("apo-remove")));
    expect([still, dialog()]).toEqual([TITLE, undefined]);
  });

  test("set up: a config.txt that can't be read is said in a box, and no dialog opens; clicked twice, one opens", async () => {
    const w = await settings();
    also({
      apo_setup_info: () => {
        throw cmdError("words", "Couldn't read config.txt");
      },
    });
    await fireEvent.click(w.ctl("apo-add"));
    await waitFor(() => expect(boxes.shown).toEqual({ title: "Add AutoEQ Studio to APO", words: "Couldn't read config.txt" }));
    boxes.clear();
    also({ apo_setup_info: SETUP });
    w.ctl("apo-add").click();
    w.ctl("apo-add").click();
    await waitFor(() => expect(dialog()?.ariaLabel).toBe(TITLE));
    expect([document.querySelectorAll("dialog").length, calls("apo_setup_info").length]).toEqual([1, 2]);
  });

  test("set up: given to the shell as the window opens, the banner's button on Devices opens it before Settings was ever shown", async () => {
    rust.put({ page: "devices", banner: BANNERS.setup });
    const w = await openWindow();
    w.shell.onSetUp(() => void openSetUp(w.shell));
    await fireEvent.click(w.q(".infobar .btn"));
    await waitFor(() => expect(dialog()?.ariaLabel).toBe(TITLE));
    const at = [w.shown(), w.c.querySelectorAll(".slot[data-screen='settings']").length];
    await click("Add to APO");
    await closed();
    expect([at, w.shown(), w.c.querySelectorAll(".infobar").length]).toEqual([[["devices"], 0], ["devices"], 0]);
  });

  test("set up: the banner's button on Devices opens it over that screen once Settings has been shown", async () => {
    rust.put({ banner: BANNERS.setup });
    const w = await settings();
    await fireEvent.click(w.tab("Devices"));
    await fireEvent.click(w.c.querySelector(".infobar .btn")!);
    await waitFor(() => expect(dialog()?.ariaLabel).toBe(TITLE));
    const at = w.shown();
    await click("Add to APO");
    await closed();
    expect([at, w.shown(), w.c.querySelectorAll(".infobar").length]).toEqual([["devices"], ["devices"], 0]);
  });
});

describe("your files' folder", () => {
  const NEW = "D:\\Music\\EQs";
  const TITLE = "Your AutoEQ Studio files";
  const PICK = "Select a folder for your AutoEQ Studio files";
  const change = async () => {
    const w = await settings();
    await fireEvent.click(w.ctl("files-change"));
    return w;
  };
  beforeEach(() =>
    also({
      files_folder_check: null,
      files_folder_count: { same: false, count: 3 },
      files_folder_change: ({ folder, move }) => ({
        moved: { moved: move ? 3 : 0, renamed: move ? 1 : 0, highest: move ? 2 : 0 },
        folder,
        restart: true,
      }),
      app_restart: null,
    }),
  );

  test("your files: Change's folder dialog cancelled, or the folder in use chosen, changes nothing", async () => {
    await change();
    await waitFor(() => expect(dialogs.asked).toEqual([["folder", PICK]]));
    dialogs.answer("folder", FILES);
    also({ files_folder_count: { same: true, count: 0 } });
    const w = await settings();
    await fireEvent.click(w.ctl("files-change"));
    await waitFor(() => expect(calls("files_folder_count")).toEqual([{ folder: FILES }]));
    await tick();
    expect([dialog(), calls("files_folder_change"), calls("app_restart")]).toEqual([undefined, [], []]);
  });

  test("your files: a folder that can't hold them is said in a box, then the folder dialog comes again", async () => {
    dialogs.answer("folder", "C:\\Program Files\\AutoEQ Studio");
    also({ files_folder_check: ({ folder }) => (folder === NEW ? null : "That folder is inside your Targets folder.") });
    await change();
    await asks();
    const said = [dialog()?.ariaLabel, paragraphs()];
    dialogs.answer("folder", NEW);
    await click("OK");
    await waitFor(() => expect(paragraphs()[0]).toBe(`Move 3 files to ${NEW}?`));
    expect([said, dialogs.asked.map(([k]) => k)]).toEqual([
      [TITLE, ["That folder is inside your Targets folder."]],
      ["folder", "dialog", "folder", "dialog"],
    ]);
  });

  test("your files: with files to move, Move and start again moves them, says what moved, and the app starts again; the box stays over the page until then", async () => {
    dialogs.answer("folder", NEW);
    const saved: string[] = [];
    onTestFinished(savesWait(() => saved.push(`before ${calls("files_folder_change").length} changes`)));
    await change();
    await asks();
    const asked = [paragraphs(), foot().map(words), words(document.activeElement)];
    await click("Move and start again");
    await asks();
    const moved = paragraphs();
    await click("OK");
    await waitFor(() => expect(calls("app_restart").length).toBe(1));
    await fireEvent(dialog()!, new Event("cancel", { cancelable: true }));
    expect({ asked, moved, change: calls("files_folder_change"), saved, still: [dialog()?.ariaLabel, foot().map((b) => b.disabled)] }).toEqual({
      asked: [
        [`Move 3 files to ${NEW}?`, "Existing files won't be overwritten. AutoEQ Studio will restart to apply the change."],
        ["Cancel", "Use it and do not move them", "Move and start again"],
        "Move and start again",
      ],
      moved: [`Moved 3 files to ${NEW}.\n\n1 had duplicate names and was renamed with (2) to keep both copies.`],
      change: [{ folder: NEW, move: true }],
      saved: ["before 0 changes"],
      still: [TITLE, [true]],
    });
  });

  test("your files: Use it and do not move them only changes the folder; without files to move the question is Yes or No; Cancel and No change nothing", async () => {
    dialogs.answer("folder", NEW);
    const w = await change();
    await click("Cancel");
    await closed();
    also({ files_folder_count: { same: false, count: 0 } });
    await fireEvent.click(w.ctl("files-change"));
    await asks();
    const none = [paragraphs(), foot().map(words)];
    await click("No");
    await closed();
    const before = calls("files_folder_change").length;
    await fireEvent.click(w.ctl("files-change"));
    await click("Yes");
    await waitFor(() => expect(calls("app_restart").length).toBe(1));
    expect([none, before, calls("files_folder_change")]).toEqual([
      [[`Use ${NEW} for your files? AutoEQ Studio will restart to apply the change.`], ["No", "Yes"]],
      0,
      [{ folder: NEW, move: false }],
    ]);
  });

  test("your files: a move that fails says that the folder in use stays, and nothing starts again", async () => {
    dialogs.answer("folder", NEW);
    const why = `Couldn't move all files (a file is in use). Still using ${FILES}; files already moved are in ${NEW}.`;
    also({
      files_folder_change: () => {
        throw cmdError("words", why);
      },
    });
    await change();
    await click("Move and start again");
    await asks();
    expect(paragraphs()).toEqual([why]);
    await click("OK");
    await closed();
    expect(calls("app_restart")).toEqual([]);
  });

  test("your files: a restart that couldn't be asked for is said, and OK asks again", async () => {
    dialogs.answer("folder", NEW);
    let times = 0;
    also({
      app_restart: () => {
        if (++times === 1) throw cmdError("words", "Couldn't start again");
        return null;
      },
    });
    await change();
    await click("Use it and do not move them");
    await asks();
    expect(paragraphs()).toEqual(["Couldn't start again"]);
    await click("OK");
    await waitFor(() => expect(times).toBe(2));
  });

  describe("the move offered at Make an EQ's first opening", () => {
    const PLACES = ["C:\\AutoEQ Studio\\inputs\\target", "C:\\Users\\you\\Documents\\AutoEQ"];
    beforeEach(() =>
      also({
        files_old_places: { offer: true, folder: FILES, places: PLACES, count: 2 },
        files_move_old: ({ folder }) => ({ folder: folder ?? FILES, moved: 2, renamed: 0, highest: 0 }),
      }),
    );

    test("your files: with no files of an older copy, nothing is asked and Make an EQ opens", async () => {
      also({ files_old_places: { offer: false, folder: FILES, places: [], count: 0 } });
      expect([await offerMove(DOCUMENTS), dialogs.asked]).toEqual([true, []]);
    });

    test("your files: Move them is the main answer: they move, what moved is said, and Make an EQ opens; Not at this time moves nothing", async () => {
      const opened = offerMove(DOCUMENTS);
      await asks();
      const asked = [dialog()?.ariaLabel, paragraphs(), foot().map(words), words(document.activeElement)];
      await click("Move them");
      await asks();
      const moved = paragraphs();
      await click("OK");
      expect(await opened).toBe(true);
      const later = offerMove(DOCUMENTS);
      await click("Not at this time");
      expect([await later, asked, moved, calls("files_move_old"), calls("app_restart")]).toEqual([
        true,
        [
          TITLE,
          [
            "Your targets, measurements, and saved EQs are stored in:",
            `${FILES}\n\nFound 2 files from a previous version in:\n${PLACES.join("\n")}\n\nMove them to the current folder? Existing files won't be overwritten.`,
          ],
          ["Not at this time", "Select a different folder", "Move them"],
          "Move them",
        ],
        [`Moved 2 files to ${FILES}.`],
        [{ choice: "move" }],
        [],
      ]);
    });

    test("your files: Select a different folder makes it your files' folder, moves them there, and the app starts again; its dialog cancelled, nothing moves", async () => {
      const cancelled = offerMove(DOCUMENTS);
      await click("Select a different folder");
      const first = [await cancelled, calls("files_move_old").length];
      dialogs.answer("folder", NEW);
      const opened = offerMove(DOCUMENTS);
      await click("Select a different folder");
      await click("OK");
      expect(await opened).toBe(false);
      expect([first, order("files_folder_change", "files_move_old", "app_restart"), calls("files_folder_change"), calls("files_move_old")]).toEqual([
        [true, 0],
        ["files_folder_change", "files_move_old", "app_restart"],
        [{ folder: NEW, move: false }],
        [{ choice: "move", folder: NEW }],
      ]);
    });

    test("your files: the main window closed while they move, or at the box that says what moved, starts the app again once they have moved", async () => {
      dialogs.answer("folder", NEW);
      const seen: unknown[] = [];
      for (const when of ["while they move", "at the box"]) {
        let moved!: () => void;
        also({
          files_move_old: () =>
            new Promise((r) => {
              moved = () => r({ folder: NEW, moved: 2, renamed: 0, highest: 0 });
            }),
        });
        const [asked, moves] = [calls("app_restart").length, calls("files_move_old").length];
        const opened = offerMove(DOCUMENTS);
        await click("Select a different folder");
        await waitFor(() => expect(calls("files_move_old").length).toBe(moves + 1));
        if (when === "while they move") await fromRust("window-hiding");
        const early = calls("app_restart").length - asked;
        moved();
        if (when === "at the box") {
          await asks();
          await fromRust("window-hiding");
        }
        seen.push([when, early, await opened, calls("app_restart").length - asked]);
        // (the talk's box stays until the copy ends)
        document.querySelectorAll("dialog").forEach((d) => d.parentElement?.remove());
      }
      expect(seen).toEqual([
        ["while they move", 0, false, 1],
        ["at the box", 0, false, 1],
      ]);
    });

    test("your files: an offered move that fails says that the rest is asked about at the next start, and Make an EQ opens", async () => {
      also({
        files_move_old: () => {
          throw cmdError("words", "a file is in use");
        },
      });
      const opened = offerMove(DOCUMENTS);
      await click("Move them");
      await asks();
      const said = paragraphs();
      await click("OK");
      expect([await opened, said]).toEqual([
        true,
        ["Couldn't move all files (a file is in use). You'll be prompted for the remaining files next time AutoEQ Studio starts."],
      ]);
    });
  });
});

describe("backups", () => {
  const ZIP = `${DOCUMENTS}\\AutoEQ Studio backup 2026-12-21.zip`;
  const QUESTION =
    "Restore backup from 2026-12-20 (12 files, 1 profile)?\n\nThis replaces your current settings, History, profiles, " +
    "and matching files (other files are kept). Your current data is backed up first, then the app restarts.";
  const RESTORED = "Restored 12 files. Your previous data was backed up to C:\\kept.zip.\n\nAutoEQ Studio will now restart.";
  beforeEach(() =>
    also({
      backup_save: ({ path }) => ({ words: `Saved 12 files (1 profile) to ${path}`, made: "", files: 12, profiles: 1 }),
      backup_read: { question: QUESTION, made: "2026-12-20", files: 12, profiles: 1 },
      backup_restore: { words: RESTORED, files: 12, kept: "C:\\kept.zip", profiles: 1, skipped: [], no_apo: [] },
      app_restart: null,
    }),
  );

  test("backup: Save a backup asks where, saves what still waits first, and says what is in it; cancelled, it saves nothing", async () => {
    const w = await settings();
    await fireEvent.click(w.ctl("backup-save"));
    await waitFor(() => expect(dialogs.asked).toEqual([["save", "Save a backup"]]));
    await tick();
    const none = calls("backup_save").length;
    dialogs.answer("save", ZIP);
    let saved = 0;
    onTestFinished(savesWait(() => (saved += calls("backup_save").length === 0 ? 1 : 100)));
    await fireEvent.click(w.ctl("backup-save"));
    await waitFor(() => expect(bubble()).toBe(`Saved 12 files (1 profile) to ${ZIP}`));
    expect([none, calls("backup_save"), saved]).toEqual([0, [{ path: ZIP }], 1]);
  });

  test("backup: one that can't be saved, or a file that is no backup, is said in a box", async () => {
    dialogs.answer("save", ZIP);
    dialogs.answer("open", ZIP);
    const no = (words: string) => () => {
      throw cmdError("words", words);
    };
    also({ backup_save: no("Couldn't save backup: the disk is full"), backup_read: no("Not a backup of AutoEQ Studio") });
    const w = await settings();
    await fireEvent.click(w.ctl("backup-save"));
    await waitFor(() => expect(boxes.shown).toEqual({ title: "Backup", words: "Couldn't save backup: the disk is full" }));
    boxes.clear();
    await fireEvent.click(w.ctl("backup-load"));
    await waitFor(() => expect(boxes.shown).toEqual({ title: "Load a backup", words: "Not a backup of AutoEQ Studio" }));
    expect(calls("backup_restore")).toEqual([]);
  });

  test("backup: Load a backup asks first; No restores nothing", async () => {
    dialogs.answer("open", ZIP);
    const w = await settings();
    await fireEvent.click(w.ctl("backup-load"));
    await asks();
    const asked = [dialog()?.ariaLabel, paragraphs().join("\n\n"), foot().map(words)];
    await click("No");
    await closed();
    expect([asked, calls("backup_restore"), dialogs.asked[0]]).toEqual([
      ["Load a backup", QUESTION, ["No", "Yes"]],
      [],
      ["open", "Load a backup"],
    ]);
  });

  test("backup: Yes saves what still waits, then restores; the box stays over the page from Yes until the app starts again", async () => {
    dialogs.answer("open", ZIP);
    const done: string[] = [];
    let restored!: () => void;
    onTestFinished(
      savesWait(async () => {
        await Promise.resolve();
        done.push("saved");
      }),
    );
    also({
      backup_restore: () =>
        new Promise((r) => {
          done.push("restored");
          restored = () => r({ words: RESTORED, files: 12, kept: "C:\\kept.zip", profiles: 1, skipped: [], no_apo: [] });
        }),
    });
    const w = await settings();
    await fireEvent.click(w.ctl("backup-load"));
    await click("Yes");
    await waitFor(() => expect(done).toEqual(["saved", "restored"]));
    await fireEvent(dialog()!, new Event("cancel", { cancelable: true }));
    const working = [dialog()?.ariaLabel, foot().every((b) => b.disabled)];
    restored();
    await asks();
    const said = paragraphs();
    await click("OK");
    await waitFor(() => expect(calls("app_restart").length).toBe(1));
    expect([working, said, dialog()?.ariaLabel, foot().map((b) => b.disabled)]).toEqual([
      ["Load a backup", true],
      [RESTORED],
      "Load a backup",
      [true],
    ]);
  });

  test("backup: one that couldn't be restored is said, and nothing starts again", async () => {
    dialogs.answer("open", ZIP);
    also({
      backup_restore: () => {
        throw cmdError("words", "Couldn't restore backup: a file is in use");
      },
    });
    const w = await settings();
    await fireEvent.click(w.ctl("backup-load"));
    await click("Yes");
    await asks();
    expect(paragraphs()).toEqual(["Couldn't restore backup: a file is in use"]);
    await click("OK");
    await closed();
    expect(calls("app_restart")).toEqual([]);
  });

  test("a save that begins while the others end is waited for too", async () => {
    const order: string[] = [];
    let end = () => {};
    saving(
      Promise.resolve().then(() => {
        saving(new Promise<void>((done) => (end = done)).then(() => void order.push("second")));
        order.push("first");
      }),
    );
    const all = savesDone().then(() => order.push("done"));
    await new Promise((r) => setTimeout(r, 20));
    end();
    await all;
    expect(order).toEqual(["first", "second", "done"]);
  });

  test("backup: a waiting save that fails is logged and holds up nothing; a part that is gone is not asked", async () => {
    const told: PageFault[] = [];
    onTestFinished(on("page-fault", (f) => told.push(f)));
    const asked: string[] = [];
    const gone = savesWait(() => asked.push("gone"));
    onTestFinished(
      savesWait(() => {
        throw new Error("the disk is full");
      }),
    );
    onTestFinished(savesWait(() => asked.push("here")));
    gone();
    await savesDone();
    await waitFor(() => expect(told.length).toBe(1));
    expect([asked, told[0].what.includes("Couldn't save what waited")]).toEqual([["here"], true]);
  });
});

