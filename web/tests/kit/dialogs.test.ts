// Dialogs answered by themselves (tests\kit\dialogs.ts; TS-A088 rebuilt): Windows' dialogs answer at once and are
// recorded, a test gives its own answer, the page's own dialogs are recorded as they open and never wait for a click.
// Ported from tests\infra\test_dialogs.py. Two checks are renamed because the new page has no input dialogs of
// Windows' (a name is asked in the page's own dialog) and its own dialogs block nothing:
//   "dialogs: input and file dialogs are cancelled at once and recorded"
//   "dialogs: exec() of a dialog, a message box and a menu returns at once (closed, nothing chosen) and is recorded
//    with its kind and title"
// are the fourth and fifth checks below.
// The last two checks, of questions whose buttons have words of their own, are this kit's own.

import { expect, test } from "vitest";
import { ask, confirm, message, open, save } from "@tauri-apps/plugin-dialog";
import { askText } from "../../src/lib/ui/dialog";
import { dialogs, useKit } from "./index";

useKit();

test("dialogs: message boxes answer at once (OK; Yes to a question) and are recorded with their words", async () => {
  const got = [
    await message("an information", { title: "T" }),
    await message("a warning", { title: "T", kind: "warning" }),
    await ask("a question?", "T"),
    await confirm("sure?", "T"),
  ];
  expect({ got, asked: dialogs.asked }).toEqual({
    got: ["Ok", "Ok", true, true],
    asked: [
      ["message", "an information"],
      ["message", "a warning"],
      ["ask", "a question?"],
      ["confirm", "sure?"],
    ],
  });
});

test("dialogs: a test gives its own answer (No), kept until the test ends", async () => {
  dialogs.answer("ask", "No");
  expect([await ask("first?", "T"), await ask("second?", "T")]).toEqual([false, false]);
});

test("dialogs: each test starts with nothing asked and the usual answers", async () => {
  const before = [...dialogs.asked];
  expect({ before, answer: await ask("again?", "T") }).toEqual({ before: [], answer: true });
});

test("dialogs: file dialogs are cancelled at once and recorded with their titles", async () => {
  const got = [
    await open({ title: "Open one" }),
    await open({ title: "Open some", multiple: true }),
    await open({ title: "Select a folder for your AutoEQ Studio files", directory: true }),
    await save({ title: "Save as" }),
  ];
  expect({ got, asked: dialogs.asked }).toEqual({
    got: [null, null, null, null],
    asked: [
      ["open", "Open one"],
      ["open many", "Open some"],
      ["folder", "Select a folder for your AutoEQ Studio files"],
      ["save", "Save as"],
    ],
  });
});

test(
  "dialogs: the page's own dialog is recorded with its title as it opens, and stays open for the test; a test's " +
    "answer presses that button at once, so nothing waits for a click",
  async () => {
    // (at once: before the page's next turn, however slow the PC is)
    const atOnce = (answer: Promise<string | null>) =>
      Promise.race([answer, new Promise((r) => setTimeout(() => r("not at once"), 0))]);
    dialogs.answer("dialog:Save as a target", "Cancel");
    const cancelled = await atOnce(askText({ title: "Save as a target", label: "Name of your target", verb: "Save" }));
    dialogs.answer("dialog", "Rename");
    const renamed = await atOnce(askText({ title: "Rename the device", label: "Name", text: "Speakers", verb: "Rename" }));
    dialogs.answer("dialog", undefined);
    const left = askText({ title: "Name of the EQ", label: "Name", verb: "Save" });
    await new Promise((r) => setTimeout(r, 0));
    const open = document.querySelector<HTMLDialogElement>("dialog[aria-label='Name of the EQ']");
    const stillOpen = open?.hasAttribute("open");
    [...(open?.querySelectorAll("button") ?? [])].find((b) => b.textContent === "Cancel")?.click();
    expect({ cancelled, renamed, stillOpen, left: await left, asked: dialogs.asked }).toEqual({
      cancelled: null,
      renamed: "Speakers",
      stillOpen: true,
      left: null,
      asked: [
        ["dialog", "Save as a target"],
        ["dialog", "Rename the device"],
        ["dialog", "Name of the EQ"],
      ],
    });
  },
);

test(
  "dialogs: a question whose buttons have words of their own (ask or confirm with okLabel or cancelLabel, a message " +
    "box with its own buttons) answers with those words, as Windows does: its first button (Yes, OK) unless the test " +
    "says otherwise; recorded as ask or confirm by the function that asked",
  async () => {
    const got = [
      await ask("Move them?", { title: "T", okLabel: "Move them", cancelLabel: "Not at this time" }),
      await ask("Delete it?", { okLabel: "Delete", cancelLabel: "Cancel" }),
      await ask("Keep it?", { cancelLabel: "Remove it" }),
      await confirm("Delete it?", { okLabel: "Delete", cancelLabel: "Cancel" }),
      await confirm("Replace it?", { okLabel: "Replace" }),
      await message("Saved.", { okLabel: "Got it" }),
      await message("Keep the old one?", { buttons: { yes: "Keep", no: "Replace", cancel: "Cancel" } }),
      await message("Keep the old one?", { buttons: "YesNoCancel" }),
    ];
    expect({ got, asked: dialogs.asked }).toEqual({
      got: [true, true, true, true, true, "Got it", "Keep", "Yes"],
      asked: [
        ["ask", "Move them?"],
        ["ask", "Delete it?"],
        ["ask", "Keep it?"],
        ["confirm", "Delete it?"],
        ["confirm", "Replace it?"],
        ["message", "Saved."],
        ["ask", "Keep the old one?"],
        ["ask", "Keep the old one?"],
      ],
    });
  },
);

test(
  "dialogs: a test's answer to ask or confirm (No, Cancel, or a button's own words) reaches the questions with words " +
    "of their own too; an answer that names no button of the question fails",
  async () => {
    dialogs.answer("ask", "No");
    const no = [
      await ask("Move them?", { okLabel: "Move them", cancelLabel: "Not at this time" }),
      await ask("Delete it?", { okLabel: "Delete", cancelLabel: "Cancel" }),
      await ask("Plain?", "T"),
      await message("Keep the old one?", { buttons: { yes: "Keep", no: "Replace", cancel: "Cancel" } }),
    ];
    dialogs.answer("confirm", "Cancel");
    const cancel = [await confirm("Delete it?", { okLabel: "Delete", cancelLabel: "Cancel" }), await confirm("Plain?", "T")];
    dialogs.answer("confirm", "Delete");
    const own = await confirm("Delete it?", { okLabel: "Delete", cancelLabel: "Cancel" });
    dialogs.answer("confirm", "Yes");
    const wrong = await confirm("Delete it?", { okLabel: "Delete", cancelLabel: "Cancel" }).catch((e: Error) => e.message);
    expect({ no, cancel, own, wrong }).toEqual({
      no: [false, false, false, "Replace"],
      cancel: [false, false],
      own: true,
      wrong: 'the confirm "Delete it?" has no button "Yes" (its buttons: Delete, Cancel)',
    });
  },
);
