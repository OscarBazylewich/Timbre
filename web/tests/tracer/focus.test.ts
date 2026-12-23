// Where the tracer's focus goes: to the picture (so Space moves it and the letters act on it) with each new picture,
// at the end of an automatic read and when the window opens; not away from Open image… or Remove image when you went
// there meanwhile; to Open image… with no picture. Ported from tests\eq_screen\test_picture_wait.py. Real presses and
// Tabs in Edge: tests\layout\tracer.

import { fireEvent, waitFor } from "@testing-library/svelte";
import { beforeEach, expect, test } from "vitest";
import { STATES, sent, type Stand } from "./stand";
import { button, goTo, key, open, stage, stageSize } from "./page";

beforeEach(stageSize);

const READ = { ...STATES.opened, busy: "read", status: "Analyzing graph…" } as const;
const LOAD = { busy: "load", status: "Opening image…" } as const;
/** Another picture. */
const second = { ...STATES.opened, picture: 2, name: "Second" };

/** What has the focus: "picture", a button's name, or "" (nothing). */
function has(): string {
  const f = document.activeElement as HTMLElement;
  if (f === document.body) return "";
  return f.classList.contains("stage") ? "picture" : (f.getAttribute("aria-label") ?? f.textContent?.trim() ?? "");
}

/** The session changes, and the page shows it (the name of the picture or the status line tells). */
async function change(stand: Stand, to: Parameters<Stand["change"]>[0]): Promise<void> {
  stand.change(to);
  await fireEvent.focus(window);
  const s = stand.state;
  await waitFor(() => {
    expect(document.querySelector("h1")?.getAttribute("aria-label")).toBe(s.name);
    expect(button("Guide").disabled).toBe(Boolean(s.busy));
    expect(document.querySelector(".side > .status")?.textContent).toBe(s.status);
  });
  // (the focus is placed after the page is drawn)
  await new Promise((r) => setTimeout(r));
}

/** Space moves the picture now (it presses the button with the focus otherwise). */
async function spaceMoves(): Promise<boolean> {
  await key(" ");
  const grabs = stage().style.cursor === "grab";
  await fireEvent.keyUp(document.activeElement as Element, { key: " " });
  return grabs;
}

test("website flow: after the automatic read the picture has the focus, on each tab that the read shows (no control had it, or Open image… kept it), and Space moves the picture (it added the curve or opened the file window)", async () => {
  const seen: unknown[] = [];
  for (const tab of [0, 1, 2] as const) {
    const { stand, close } = await open(READ);
    button("Open image").focus();
    await change(stand, { busy: "", status: "Done", tab });
    seen.push([has(), await spaceMoves()]);
    close();
  }
  expect(seen).toEqual([["picture", true], ["picture", true], ["picture", true]]);
});

test("website flow: a control that the user selects during the automatic read (Remove image, Open image…) keeps the focus after the read (it went to the picture)", async () => {
  const seen: string[] = [];
  for (const name of ["Remove image", "Open image"]) {
    const { stand, close } = await open(READ);
    await goTo(button(name));
    await change(stand, { busy: "", status: "" });
    seen.push(has());
    close();
  }
  expect(seen).toEqual(["Remove image", "Open image"]);
});

test("website flow: a press of the mouse on Open image… or Remove image during the automatic read keeps the focus there after the read (it went to the picture)", async () => {
  const seen: string[] = [];
  for (const name of ["Remove image", "Open image"]) {
    const { stand, close } = await open(READ);
    await goTo(button(name), true);
    await change(stand, { busy: "", status: "" });
    seen.push(has());
    close();
  }
  expect(seen).toEqual(["Remove image", "Open image"]);
});

test("tracer: it opens with the focus on its picture in each way with a picture, and Space then moves the picture (Open image… had the focus, and Space opened the file window); a control selected while a picture loads keeps the focus", async () => {
  const first = await open(STATES.opened);
  const opened = [has(), await spaceMoves()];
  first.close();
  // (a picture that still loads as the window opens, and one that comes while it is open)
  const { stand } = await open({ ...STATES.empty, ...LOAD });
  await change(stand, { ...STATES.opened, status: "" });
  const came = [has(), await spaceMoves()];
  await change(stand, LOAD);
  await goTo(button("Remove image"));
  await change(stand, { ...second, status: "" });
  expect([opened, came, has()]).toEqual([["picture", true], ["picture", true], "Remove image"]);
});

test("tracer: a new picture that the user opens with a control selected while a read runs or a picture loads gets the focus, and Space moves it (Open image… or Remove image kept the focus, and Space opened the file window)", async () => {
  const seen: unknown[] = [];
  for (const busy of ["read", "load"] as const) {
    const { stand, close } = await open(STATES.opened);
    await change(stand, { busy, status: "…" });
    await goTo(button("Open image"));
    stand.on("trace_load", () => ({ ...second, status: "" }));
    await key("v", { ctrlKey: true });
    await waitFor(() => expect(has()).toBe("picture"));
    seen.push(await spaceMoves());
    close();
  }
  expect(seen).toEqual([true, true]);
});

test("tracer: Ctrl+V with the same picture during the read changes nothing, and Open image…, selected during the read, keeps the focus after the read (it went to the picture)", async () => {
  const { stand } = await open(READ);
  await goTo(button("Open image"));
  stand.on("trace_load", () => ({ status: "Image loaded · Analyzing graph…" }));
  await key("v", { ctrlKey: true });
  await waitFor(() => expect(document.querySelector(".side > .status")?.textContent).toContain("Image loaded"));
  const during = has();
  await change(stand, { busy: "", status: "" });
  expect([during, has()]).toEqual(["Open image", "Open image"]);
});

test("website flow: Trace a graph image… during the read keeps the selection of the user for the read's end: Remove image keeps the focus (it went to the picture)", async () => {
  const { stand } = await open(READ);
  await goTo(button("Remove image"));
  // (the window comes to the front again)
  await fireEvent.blur(window);
  await fireEvent.focus(window);
  await change(stand, { busy: "", status: "" });
  expect(has()).toBe("Remove image");
});

test("tracer: Trace a graph image… with the tracer open behind keeps the focus in the box that the user selected (it went to the picture); after a close, the picture gets it", async () => {
  const { close } = await open(STATES.opened);
  // (a box of the side, as steps\ has them)
  const box = document.createElement("input");
  document.querySelector(".step")?.append(box);
  box.focus();
  await fireEvent.blur(window);
  await fireEvent.focus(window);
  await waitFor(() => expect(sent()).toEqual([]));
  const behind = document.activeElement === box;
  close();
  await open(STATES.opened);
  expect([behind, has()]).toEqual([true, "picture"]);
});

test("tracer: a load that starts with the focus on Guide gives the focus to the new picture (Qt moved it to Open image…, and Open image… kept it)", async () => {
  const { stand } = await open(STATES.opened);
  await goTo(button("Guide"));
  await change(stand, LOAD);
  await change(stand, { ...second, status: "" });
  expect(has()).toBe("picture");
});

test("tracer: after Remove image, Open image… has the focus and Space opens the file window (Guide had it and Space started the Guide, or the empty picture kept it); a box of the user keeps the focus", async () => {
  const seen: string[] = [];
  for (const from of ["Remove image", "picture"]) {
    const { stand, close } = await open(STATES.opened);
    stand.on("trace_remove_image", () => ({ ...STATES.empty, status: "Image removed" }));
    if (from === "Remove image") await goTo(button(from), true);
    await fireEvent.click(button("Remove image"));
    await waitFor(() => expect(has()).toBe("Open image"));
    seen.push(has());
    close();
  }
  const { stand } = await open(STATES.opened);
  stand.on("trace_remove_image", () => ({ ...STATES.empty }));
  const box = document.createElement("input");
  document.querySelector(".steps")?.append(box);
  box.focus();
  await fireEvent.click(button("Remove image"));
  await waitFor(() => document.querySelector(".drop") ?? Promise.reject());
  await new Promise((r) => setTimeout(r));
  expect([seen, document.activeElement === box]).toEqual([["Open image", "Open image"], true]);
});

test("website flow: Remove image, selected while a better picture of the graph loads, keeps the focus after the automatic read that follows the load (it went to the picture)", async () => {
  const { stand } = await open(STATES.opened);
  await change(stand, LOAD);
  await goTo(button("Remove image"));
  await change(stand, { ...second, busy: "read", status: "Analyzing graph…" });
  const reading = has();
  await change(stand, { busy: "", status: "" });
  expect([reading, has()]).toEqual(["Remove image", "Remove image"]);
});

test("tracer: Remove image pushed with no focus during the read gives the focus to Open image… (no control had it)", async () => {
  const { stand } = await open(READ);
  stand.on("trace_remove_image", () => ({ ...STATES.empty }));
  (document.activeElement as HTMLElement).blur();
  await fireEvent.click(button("Remove image"));
  await waitFor(() => expect(has()).toBe("Open image"));
});

/** The window with a traced curve: Remove image asks, and this answers. */
async function asks(answer: "Yes" | "No", state = STATES.traced) {
  const w = await open(state);
  const ask = { title: "Remove image", words: "Remove this image and its traced curves?" };
  w.stand.on("trace_remove_image", ({ yes }) =>
    yes ? { ...STATES.empty, status: "Image removed" } : yes === false ? {} : { busy: "", status: "", says: { ask } },
  );
  const press = async () => {
    await fireEvent.click(button("Remove image"));
    await fireEvent.click(await waitFor(() => button(answer)));
    await waitFor(() => expect(sent().at(-1)).toEqual(["trace_remove_image", { yes: answer === "Yes" }]));
    await new Promise((r) => setTimeout(r));
  };
  return { ...w, press };
}

test("website flow: Remove image with the focus, then Yes while a box is the active window, gives the focus to Open image… when the tracer is the active window again; No keeps it on Remove image (Qt gave it to Guide)", async () => {
  const yes = await asks("Yes");
  await goTo(button("Remove image"), true);
  await yes.press();
  const removed = has();
  yes.close();
  const no = await asks("No");
  await goTo(button("Remove image"), true);
  await no.press();
  expect([removed, has(), document.querySelector("dialog")]).toEqual(["Open image", "Remove image", null]);
});

test("tracer: Remove image during the load of a large picture, then No: the picture has the focus (no control had it), and Remove image pushed with the mouse keeps it", async () => {
  const seen: string[] = [];
  for (const mouse of [false, true]) {
    const { stand, press, close } = await asks("No");
    await change(stand, LOAD);
    if (mouse) await goTo(button("Remove image"), true);
    await press();
    seen.push(has());
    close();
  }
  expect(seen).toEqual(["picture", "Remove image"]);
});

test("tracer: after Tab to Remove image during the load of a large picture, Space and No, Remove image keeps the focus after the same large picture again; the picture has it after a new open of the tracer, and after a load during which a screen reader moved it to Remove image (Remove image kept it: a record of the selection stayed)", async () => {
  const { stand, press, close } = await asks("No");
  await change(stand, LOAD);
  await goTo(button("Remove image"));
  await press();
  const no = has();
  // (the same large picture again: nothing changes)
  await change(stand, LOAD);
  await change(stand, { busy: "", status: "Image loaded" });
  const again = has();
  close();
  const { close: closed } = await open(STATES.traced);
  const opened = has();
  closed();
  // (a program that reads the screen moves the focus: no press, no Tab)
  const { stand: other } = await open(STATES.opened);
  await change(other, LOAD);
  button("Remove image").focus();
  await change(other, { busy: "", status: "" });
  expect([no, again, opened, has()]).toEqual(["Remove image", "Remove image", "picture", "picture"]);
});

test("website flow: after the same large picture again, the picture has the focus (no control had it), a control selected during the load keeps it, and the same small picture leaves the focus in the box of the user", async () => {
  const { stand } = await open(STATES.opened);
  const box = document.createElement("input");
  document.querySelector(".step")?.append(box);
  box.focus();
  await change(stand, LOAD);
  await change(stand, { busy: "", status: "Image loaded" });
  const large = has();
  await change(stand, LOAD);
  await goTo(button("Open image"));
  await change(stand, { busy: "", status: "Image loaded" });
  const chosen = has();
  box.focus();
  await change(stand, { status: "Image loaded " });
  expect([large, chosen, document.activeElement === box]).toEqual(["picture", "Open image", true]);
});

test("website flow: the same small picture during the load of a large picture gives the focus to the picture (no control had the focus after it)", async () => {
  const { stand } = await open(STATES.opened);
  await goTo(button("Guide"));
  await change(stand, LOAD);
  stand.on("trace_load", () => ({ busy: "", status: "Image loaded" }));
  await key("v", { ctrlKey: true });
  await waitFor(() => expect(button("Guide").disabled).toBe(false));
  await new Promise((r) => setTimeout(r));
  expect(has()).toBe("picture");
});

test("website flow: a load that does not change the picture keeps the focus on Open image… or Remove image when it had the focus at the start of the load (the picture took it)", async () => {
  const seen: string[] = [];
  for (const name of ["Open image", "Remove image"]) {
    for (const large of [false, true]) {
      const { stand, close } = await open(STATES.opened);
      await goTo(button(name));
      stand.on("trace_load", () => (large ? LOAD : { status: "Image loaded" }));
      await key("v", { ctrlKey: true });
      await waitFor(() => expect(document.querySelector(".side > .status")?.textContent).toBe(stand.state.status));
      if (large) await change(stand, { busy: "", status: "Image loaded" });
      await new Promise((r) => setTimeout(r));
      seen.push(has());
      close();
    }
  }
  expect(seen).toEqual(["Open image", "Open image", "Remove image", "Remove image"]);
});

test("website flow: Ctrl+V on Make an EQ with the same picture keeps the focus on Open image… or Remove image in the tracer (the picture took it)", async () => {
  const seen: string[] = [];
  for (const name of ["Open image", "Remove image"]) {
    const { stand, close } = await open(STATES.opened);
    await goTo(button(name));
    // (no step of this page: the window hears of it as it comes to the front)
    await change(stand, { status: "Image loaded" });
    seen.push(has());
    close();
  }
  expect(seen).toEqual(["Open image", "Remove image"]);
});

test("tracer: Remove image, then No: Remove image keeps the focus that it had, also during the load of a large picture; a focus that Qt moved gives way to the picture; and the status line is empty (not \"Opening image…\")", async () => {
  const { stand, press } = await asks("No");
  await goTo(button("Remove image"));
  await press();
  const still = has();
  await change(stand, LOAD);
  await press();
  expect([still, has(), document.querySelector(".side > .status")?.textContent]).toEqual(["Remove image", "Remove image", ""]);
});

test("tracer: a picture over traced curves, then No: the control that had the focus keeps it, and the next load places the focus as any other", async () => {
  const { stand } = await open(STATES.traced);
  const ask = { title: "Replace image", words: "Replace this image and its traced curves?" };
  stand.on("trace_load", () => ({ status: "", says: { ask } }));
  const no = async () => {
    await key("v", { ctrlKey: true });
    await fireEvent.click(await waitFor(() => button("No")));
    await waitFor(() => expect(document.querySelector("dialog")).toBe(null));
    await new Promise((r) => setTimeout(r));
    return has();
  };
  const picture = await no();
  await goTo(button("Open image"));
  const control = await no();
  // (a load from Make an EQ, and Remove image chosen during it)
  await change(stand, LOAD);
  await goTo(button("Remove image"));
  await change(stand, { ...second, status: "" });
  expect([picture, control, has()]).toEqual(["picture", "Open image", "Remove image"]);
});
