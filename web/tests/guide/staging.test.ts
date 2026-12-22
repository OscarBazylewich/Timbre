// What a step or a demo changes and its way back, whatever fails or comes late.

import { expect, test, vi } from "vitest";
import { Stopped } from "../../src/lib/guide/clock";
import { after, Stage } from "../../src/lib/guide/staging";

test("everything goes back, the last first, each once", () => {
  const seen: string[] = [];
  const stage = new Stage();
  for (const name of ["a", "b", "c"]) stage.undo(() => void seen.push(name));
  expect(stage.putBack()).toBeUndefined();
  void stage.putBack();
  expect(seen).toEqual(["c", "b", "a"]);
  expect(() => stage.undo(() => {})).toThrow(Stopped);
  expect(() => stage.stage(() => 1, () => {}, 2)).toThrow(Stopped);
});

test("an undo that fails doesn't keep the others from theirs", async () => {
  const log = vi.spyOn(console, "error").mockImplementation(() => {});
  const seen: string[] = [];
  const stage = new Stage();
  stage.undo(() => void seen.push("first"));
  stage.undo(() => Promise.reject(new Error("Rust said no")));
  stage.undo(() => {
    throw new Error("a fault");
  });
  await stage.putBack();
  expect(seen).toEqual(["first"]);
  expect(log).toHaveBeenCalledTimes(2);
  log.mockRestore();
});

test("an undo that waits is waited for; when the window goes, none is", async () => {
  const seen: string[] = [];
  let give!: () => void;
  const make = () => {
    const stage = new Stage();
    stage.undo(() => void seen.push("first"));
    stage.undo(() => (seen.push("asked"), new Promise<void>((r) => (give = r))));
    return stage;
  };
  const back = make().putBack();
  await Promise.resolve();
  expect(seen).toEqual(["asked"]);
  give();
  await back;
  expect(seen).toEqual(["asked", "first"]);
  seen.length = 0;
  const stage = make();
  expect(stage.putBack(true)).toBeUndefined();
  expect(seen).toEqual(["asked", "first"]);
});

test("a staged value goes back, but not over one that the app gave meanwhile; two stagings of one value go back in turn", () => {
  let v = 1;
  const put = (n: number) => (v = n);
  let stage = new Stage();
  stage.stage(() => v, put, 2);
  stage.stage(() => v, put, 3);
  expect(v).toBe(3);
  void stage.putBack();
  expect(v).toBe(1);
  stage = new Stage();
  stage.stage(() => v, put, 2);
  v = 7;
  void stage.putBack();
  expect(v).toBe(7);
  // (a value that the app rounds as it takes it)
  const round = (n: number) => (v = Math.round(n));
  stage = new Stage();
  stage.stage(() => v, round, 2.4);
  void stage.putBack();
  expect(v).toBe(7);
});

test("words, a tick, a box's value and a slider's: shown without an event, then as before", () => {
  document.body.innerHTML = `<button id="b"><svg></svg> <span>Harman 2018</span></button>
    <div id="s"><span class="t">Flat</span><span class="t shown">Harman 2018</span></div>
    <label id="l"><input type="checkbox" checked></label>
    <input id="t" value="1.5"><input id="r" type="range" min="0" max="10" value="4" style="--v: 40%;">`;
  const el = <T extends HTMLElement>(id: string) => document.getElementById(id) as T;
  let heard = 0;
  for (const e of ["input", "change", "click"]) document.body.addEventListener(e, () => heard++);
  const before = document.body.innerHTML;
  const stage = new Stage();
  stage.stageWords(el("b"), "Flat");
  stage.stageWords(el("s"), "A target");
  stage.stageTicked(el("l"), false);
  stage.stageValue(el("t"), "3");
  stage.stageValue(el("r"), "8");
  const now = () => [
    el("b").textContent!.trim(),
    el("s").querySelector(".shown")!.textContent,
    el("l").querySelector("input")!.checked,
    el<HTMLInputElement>("t").value,
    el<HTMLInputElement>("r").value,
    el("r").style.getPropertyValue("--v"),
  ];
  expect(now()).toEqual(["Flat", "A target", false, "3", "8", "80%"]);
  void stage.putBack();
  expect(now()).toEqual(["Harman 2018", "Harman 2018", true, "1.5", "4", "40%"]);
  expect([document.body.innerHTML, heard]).toEqual([before, 0]);
  // (nothing there: nothing happens)
  const none = new Stage();
  none.stageWords(null, "x");
  none.stageTicked(null, true);
  none.stageValue(null, "x");
  document.body.innerHTML = "";
});

test("a round button staged on or off: afterwards the one of its group that was on is on again, and no other group changes", () => {
  document.body.innerHTML = `<input type="radio" name="g" id="a" checked><label id="l"><input type="radio" name="g" id="b"></label>
    <input type="radio" name="g" id="c"><form><input type="radio" name="g" id="other" checked></form>
    <input type="radio" name="none" id="n"><input type="radio" id="alone">`;
  const box = (id: string) => document.getElementById(id) as HTMLInputElement;
  const on = () => [...document.querySelectorAll<HTMLInputElement>("input")].filter((r) => r.checked).map((r) => r.id);
  const staged = (...all: [string, boolean][]) => {
    const stage = new Stage();
    for (const [id, to] of all) stage.stageTicked(box(id), to);
    return { stage, now: on() };
  };
  const seen: string[][] = [];
  for (const all of [[["l", true]], [["l", true], ["c", true]], [["a", false]], [["c", false]], [["n", true]], [["alone", true]]] as [string, boolean][][]) {
    const { stage, now } = staged(...all);
    seen.push(now);
    void stage.putBack();
    expect(on(), String(all)).toEqual(["a", "other"]);
  }
  expect(seen).toEqual([["b", "other"], ["c", "other"], ["other"], ["a", "other"], ["a", "other", "n"], ["a", "other", "alone"]]);
  // (the app turned another on meanwhile: that stays)
  const { stage } = staged(["l", true]);
  box("c").checked = true;
  void stage.putBack();
  expect(on()).toEqual(["c", "other"]);
  document.body.innerHTML = "";
});

test("after: at once with nothing to wait for, else then", async () => {
  const seen: string[] = [];
  void after(undefined, () => void seen.push("at once"));
  expect(seen).toEqual(["at once"]);
  await after(Promise.resolve(), () => void seen.push("then"));
  expect(seen).toEqual(["at once", "then"]);
});
