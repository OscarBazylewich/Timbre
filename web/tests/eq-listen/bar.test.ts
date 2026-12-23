// Listen's bar: the versions and Play, the sounds, the volume, Same level, the tone and its marker, your audio file, the
// device's own EQ, the keys 1 to 9, and what is kept of its choices. Ported from tests\listen\test_listen_card.py,
// test_listen_keeps_the_focus.py and tests\eq_screen\test_help_tags.py (names kept). What only shows on the screen is
// in tests\layout\eq\listen-*.test.ts; no test opens a sound card.

import { cleanup, fireEvent, waitFor } from "@testing-library/svelte";
import { emit } from "@tauri-apps/api/event";
import { tick } from "svelte";
import { beforeEach, describe, expect, test } from "vitest";
import type { DeviceEq } from "../../src/lib/api/types/DeviceEq.gen";
import { helpKeyOf } from "../../src/lib/api/conventions";
import { bubbleWords, closeBubble } from "../../src/lib/ui/bubbles.svelte";
import Filters from "../../src/screens/eq/filters/Filters.svelte";
import { boxes } from "../../src/screens/main/boxes.svelte";
import { savesDone } from "../../src/screens/main/settings/saves";
import { argsOf, count, held, key } from "../eq/fixture";
import { also, cmdError, conventionProblems, dialogs } from "../kit";
import { FILTERS, focused, marker, openListen, Player, pins, state, type Page } from "./fixture";

beforeEach(() => {
  boxes.clear();
  closeBubble("say");
});

/** How to get a second version. */
const SECOND = "To compare versions, calculate an EQ or add EQs to compare.";
const tipOf = (el: Element | null | undefined) => el?.getAttribute("aria-description") ?? "";
const play = (w: Page) => w.guide("listen-play")!;
const boxSays = (words: string) =>
  waitFor(() => expect(document.querySelector("dialog[open][aria-label='Listen']")?.textContent).toContain(words));
const said = (words: string) => waitFor(() => expect(document.querySelector(".bubble")?.textContent).toContain(words));

describe("the versions", () => {
  test("listen: the versions are EQ off, the selected EQ, then the EQs to compare; Play plays the selected EQ", async () => {
    const w = await openListen(also, { list: pins(2) });
    expect(w.texts()).toEqual(["1 EQ off", "2 Selected EQ (#1)", "3 Crinacle's EQ", "4 oratory1990"]);
    await w.click("listen-play");
    const sent = w.player.last("play")!;
    expect(sent).toMatchObject({ source: "music", chosen: "sel", volume: -24, same_level: true });
    expect(sent.versions!.map((v) => v.key)).toEqual(["off", "sel", "a", "b"]);
    expect(sent.versions![0].filters).toEqual([]);
    expect(sent.versions![1].filters).toEqual(FILTERS);
  });

  test("listen: one gray line of help at the top (the IEM, no keys in it, no word about the volume); Same level then Blind test in the row of how you compare; the version buttons say their keys in their tooltips; no ABX test, no ears and no Hide the names", async () => {
    // (demo I has no line there: the IEM is in the title's tooltip, as the graph's title shows it already)
    const w = await openListen(also);
    expect([w.note(), w.about()]).toEqual([null, "Listen with HD 600."]);
    const names = [...w.bar().querySelectorAll("[data-guide]")].map((el) => el.getAttribute("data-guide")!);
    expect(names.indexOf("listen-blind")).toBe(names.indexOf("listen-same-level") + 1);
    expect([1, 2].map((n) => tipOf(w.version(n)))).toEqual(["Key 1", "Key 2"]);
    expect(w.bar().textContent).not.toMatch(/ABX|Ears|Hide the names/);
  });

  test("listen: with no measurement the gray line has no “Listen with …” words: hidden with 2 versions, the sentence about a second version alone with 1; with the measurement again its name", async () => {
    const w = await openListen(also);
    const { curves } = w.eq;
    w.eq.curves = null;
    await tick();
    expect([w.note(), w.about()]).toEqual([null, ""]);
    w.eq.curves = curves;
    w.eq.showEq(null);
    await w.done();
    expect([w.note(), w.about()]).toEqual([SECOND, "Listen with HD 600."]);
    w.eq.showEq({ id: "x", filters: FILTERS });
    await tick();
    expect([w.note(), w.about()]).toEqual([null, "Listen with HD 600."]);
  });

  test("listen: with EQ off as the only version, the gray line at the top also tells how to get a second version; with two versions it does not", async () => {
    const w = await openListen(also, { filters: null });
    expect(w.texts()).toEqual(["1 EQ off"]);
    expect(w.active()).toBe("off");
    expect(w.note()).toBe(SECOND);
    w.eq.showEq({ id: "x", filters: FILTERS });
    await tick();
    expect(w.note()).toBeNull();
    expect(w.active()).toBe("sel");
  });

  test("the selected EQ is named by its number, as made by hand, and as edited", async () => {
    const w = await openListen(also, { card: null, parts: { filters: async () => ({ default: Filters }) } });
    const name = () => w.texts()[1];
    expect(name()).toBe("2 Selected EQ");
    w.eq.showEq({ id: "manual#1", filters: FILTERS });
    await tick();
    expect(name()).toBe("2 Selected EQ (manual)");
    w.listen.card = () => ({ n: 3, mode: "best_fit", edited: true });
    await tick();
    expect(name()).toBe("2 Selected EQ (#3, edited)");
  });

  test("an EQ made by hand is “manual” also after its first filter, so its button stays as wide (“edited” made the bar jump to two lines)", async () => {
    const w = await openListen(also, { card: { n: 2, mode: "manual", edited: true } });
    expect(w.texts()[1]).toBe("2 Selected EQ (manual)");
  });

  test("listen: keys 1 and 2 switch to EQ off and the selected EQ", async () => {
    const w = await openListen(also);
    key("1");
    await tick();
    expect(w.active()).toBe("off");
    key("2");
    await tick();
    expect(w.active()).toBe("sel");
    key("3"); // (there is no third)
    await tick();
    expect(w.active()).toBe("sel");
  });

  test("the keys 1 to 9 are for typing in a box, and nothing is chosen with Ctrl, in another screen or under a dialog", async () => {
    const w = await openListen(also, { list: pins(1) });
    w.eq.pane = "result";
    await tick();
    w.guide("compare-name:1")!.focus();
    key("1");
    expect(w.active()).toBe("sel");
    (document.activeElement as HTMLElement).blur();
    key("1", { ctrlKey: true });
    key("1", { repeat: true });
    await tick();
    expect(w.active()).toBe("sel");
    await w.click("compare-add-paste");
    key("1");
    await tick();
    expect(w.active()).toBe("sel");
    await w.click("listen-paste-cancel");
    (document.activeElement as HTMLElement).blur();
    w.shell.show("devices");
    key("1");
    await tick();
    expect(w.active()).toBe("sel");
  });

  test("a version chosen while it plays is sent at once, alone; an EQ to compare taken away leaves the selected EQ", async () => {
    const w = await openListen(also, { list: pins(1) });
    await w.click("listen-play");
    const before = w.player.asked.length;
    key("3");
    await w.done();
    expect(w.player.asked.slice(before)).toEqual([["set", { chosen: "a" }]]);
    w.eq.pane = "result";
    await w.click("compare-remove:1");
    expect(w.active()).toBe("sel");
    expect(w.player.last("set")).toMatchObject({ chosen: "sel" });
    expect(w.player.last("set")!.versions!.map((v) => v.key)).toEqual(["off", "sel"]);
  });

  test("a version you picked stays the one heard with a new result; before you pick one it is the selected EQ", async () => {
    const w = await openListen(also, { filters: null, list: pins(1) });
    expect(w.active()).toBe("off");
    w.eq.showEq({ id: "x", filters: FILTERS });
    await tick();
    expect(w.active()).toBe("sel");
    key("1");
    w.eq.showEq(null);
    await tick();
    w.eq.showEq({ id: "y", filters: FILTERS });
    await tick();
    expect(w.active()).toBe("off");
  });

  test("each version's level is in its tooltip once Listen has played, and follows an edit once it rests", async () => {
    const w = await openListen(also);
    await w.click("listen-play");
    expect(tipOf(w.version(2))).toBe("Key 2 · Level -6.0 dB");
    expect(tipOf(w.version(1))).toBe("Key 1 · Level 0.0 dB");
    w.eq.edit(FILTERS.map((f) => ({ ...f, gain: 2 })));
    await waitFor(() => expect(tipOf(w.version(2))).toBe("Key 2 · Level -2.0 dB"));
  });
});

describe("the versions keep the focus", () => {
  test("listen: a calculation that ends while a version's button that is not lit has the focus keeps the focus on that version's button, and selects no other version (the focus went to Ears)", async () => {
    const w = await openListen(also, { list: pins(1) });
    w.version(1).focus();
    w.eq.showEq({ id: "new", filters: FILTERS.slice(1) });
    await w.done();
    expect([focused(), w.active()]).toEqual(["listen-version:off", "sel"]);
  });

  test("listen: the Right key on the lit version's button selects the next version and gives its button the focus, and the next Right selects the version after it (the first Right gave the focus to Ears, and the second Right selected no version); then Tab goes to Same level, the next control, and Shift+Tab back to the lit version's button; with Same level and the versions' buttons all in sight before the keys, the page does not move", async () => {
    const w = await openListen(also, { list: pins(2) });
    w.version(2).focus();
    for (const lit of ["a", "b", "b"]) {
      key("ArrowRight");
      await w.done();
      expect([focused(), w.active()]).toEqual([`listen-version:${lit}`, lit]);
    }
    key("ArrowLeft");
    await w.done();
    expect(w.active()).toBe("a");
    // (one stop for Tab: the lit one. Demo I has the sound after the versions)
    const stops = [...w.bar().querySelectorAll<HTMLElement>("[data-guide]")].filter((el) => el.tabIndex >= 0);
    const at = stops.indexOf(w.version(3));
    expect(stops.slice(at - 1, at + 2).map((el) => el.dataset.guide)).toEqual([
      "listen-play",
      "listen-version:a",
      "listen-sound",
    ]);
  });

  test("listen: the key 1 while a version's button has the focus selects version 1 and gives its button the focus (the focus went to Ears)", async () => {
    const w = await openListen(also);
    w.version(2).focus();
    key("1");
    await w.done();
    expect([focused(), w.active()]).toEqual(["listen-version:off", "off"]);
  });
});

describe("Play and Stop", () => {
  test("listen: Play and Stop show Windows 11's symbol beside their word, whoever sets it (the Guide's demo too); the button keeps its width while the music is prepared", async () => {
    const w = await openListen(also);
    const words = () => [play(w).textContent!.trim(), play(w).querySelector("svg")?.dataset.icon ?? null];
    const first = held<void>();
    also({ audio_play: (a) => first.answer.then(() => w.player.play(a)) as never });
    expect(words()[0]).toBe("Play");
    play(w).click();
    await tick();
    expect(words()[0]).toBe("In progress…");
    first.give();
    await w.done();
    expect(words()[0]).toBe("Stop");
    play(w).click();
    await tick();
    expect(words()[0]).toBe("Play"); // (at once: Rust fades the sound out)
    await w.done();
    expect(w.player.playing).toBe(false);
    // (the music is made once)
    also({ audio_play: () => new Promise(() => {}) });
    play(w).click();
    await tick();
    expect(words()[0]).toBe("Stop");
  });

  test("a play that fails says why, and Play is there again", async () => {
    const w = await openListen(also);
    w.player.refuses = cmdError("words", "Couldn't open playback device: no device");
    await w.click("listen-play");
    await boxSays("Couldn't open playback device: no device");
    expect(play(w).textContent!.trim()).toBe("Play");
  });

  test("a sound that stops by itself, or as the window hides, gives Play back and takes the mark off the graph", async () => {
    const w = await openListen(also);
    await w.sound("sweep");
    await w.click("listen-play");
    await marker(440);
    expect(w.eq.marker).toBe(440);
    await state(false);
    expect([play(w).textContent!.trim(), w.eq.marker]).toEqual(["Play", null]);
  });

  test("clicks while the sound starts are done in their order: the last one counts", async () => {
    const w = await openListen(also);
    play(w).click();
    play(w).click();
    await w.done();
    expect(w.player.asked.map(([what]) => what)).toEqual(["play", "stop"]);
    expect(play(w).textContent!.trim()).toBe("Play");
  });

  test("another sound chosen while it plays starts at once; before Play nothing is asked of the sound card", async () => {
    const w = await openListen(also);
    await w.sound("pink");
    await w.slide("listen-volume", -10);
    key("1");
    await w.done();
    expect(w.player.asked).toEqual([]);
    await w.click("listen-play");
    expect(w.player.last("play")).toMatchObject({ source: "pink", volume: -10, chosen: "off" });
    await w.sound("white");
    expect(w.player.last("play")).toMatchObject({ source: "white" });
    expect(w.player.count("play")).toBe(2);
  });

  test("with the measurement and the EQ gone the bar goes, and the sound with it", async () => {
    const w = await openListen(also);
    await w.click("listen-play");
    w.eq.curves = null;
    w.eq.showEq(null);
    await w.done();
    expect(w.guide("listen-play")).toBeNull();
    expect(w.player.playing).toBe(false);
  });
});

describe("the choices", () => {
  test("Sound lists the six sounds from A to Z", async () => {
    const w = await openListen(also);
    w.guide("listen-sound")!.click();
    await tick();
    expect([...document.querySelectorAll("[role='option']")].map((o) => o.textContent!.trim())).toEqual([
      "Music (short loop)",
      "Pink noise",
      "Sweep 20 Hz-20 kHz",
      "Tone (select a frequency)",
      "White noise",
      "Your audio file",
    ]);
  });

  test("the choices are as you left them, and each change is kept: one save at a time, with only what changed", async () => {
    const choices = { src: "pink", vol: -12, lm: false, tone: 0.25, tone_from: 100, tone_to: 1000 };
    const w = await openListen(also, { choices });
    const { sound } = w.listen;
    expect([sound.source, sound.volume, sound.sameLevel, sound.place, sound.from, sound.to]).toEqual(Object.values(choices));
    expect(w.guide<HTMLInputElement>("listen-volume")!.value).toBe("-12");
    expect(w.guide<HTMLInputElement>("listen-same-level")!.checked).toBe(false);
    await w.slide("listen-volume", -30);
    await w.click("listen-same-level");
    await w.sound("tone");
    await w.slide("listen-tone", 5000);
    await savesDone();
    const kept = argsOf("app_set_ui").filter((a) => a.key === "listen").map((a) => a.value);
    expect(Object.assign({}, ...(kept as object[]))).toEqual({ vol: -30, lm: true, src: "tone", tone: 0.5 });
    expect(kept[0]).toEqual({ vol: -30 });
  });

  test("a saved choice that isn't one (another program's edit) is the usual one", async () => {
    const w = await openListen(also, { choices: { src: "file", vol: NaN, tone: 7, tone_from: 5, tone_to: 1e9 } });
    const { sound } = w.listen;
    expect([sound.source, sound.volume, sound.place, sound.from, sound.to]).toEqual(["music", -24, 1, 20, 20000]);
  });

  test("review: Listen's volume is saved a moment after it stops moving, and the other screens aren't redrawn for it", async () => {
    const w = await openListen(also);
    await w.click("listen-play");
    const slider = w.guide<HTMLInputElement>("listen-volume")!;
    const curves = count("eq_curves");
    for (const db of [-30, -31, -32]) await fireEvent.input(slider, { target: { value: String(db) } });
    await w.done();
    expect(count("app_set_ui")).toBe(0); // (while it moves: heard, not saved)
    expect(w.player.last("set")).toEqual({ volume: -32 });
    expect(w.bar().querySelector(".db")!.textContent).toBe("-32 dB");
    await fireEvent.change(slider);
    await w.done();
    expect(argsOf("app_set_ui")).toEqual([{ key: "listen", value: { vol: -32 } }]);
    expect([count("eq_curves"), count("app_state")]).toEqual([curves, 1]);
  });

  test("the mouse wheel moves the volume by 3 dB a notch, to its limits", async () => {
    const w = await openListen(also, { choices: { vol: -4 } });
    const slider = w.guide("listen-volume")!;
    const turn = (deltaY: number) => fireEvent.wheel(slider, { deltaY });
    await turn(-100);
    expect(w.listen.sound.volume).toBe(-1);
    await turn(-100);
    expect(w.listen.sound.volume).toBe(0);
    await turn(100);
    expect(w.listen.sound.volume).toBe(-3);
  });

  test("changes made during an answer go together after it, the newest value of each", async () => {
    const w = await openListen(also);
    await w.click("listen-play");
    const first = held<void>();
    const sent: unknown[] = [];
    also({
      audio_set: (a) => {
        sent.push(a);
        return (sent.length === 1 ? first.answer : Promise.resolve()).then(() => w.player.levels(a)) as never;
      },
    });
    w.listen.sound.setVolume(-1);
    w.listen.sound.setVolume(-2);
    w.listen.sound.setVolume(-3);
    w.listen.sound.setSameLevel(false);
    first.give();
    await w.done();
    expect(sent).toEqual([{ volume: -1 }, { volume: -3, same_level: false }]);
  });
});

describe("the tone", () => {
  const tone = async (more: Parameters<typeof openListen>[1] = {}) =>
    openListen(also, { ...more, choices: { src: "tone", ...more.choices } });
  const box = (w: Page, end: "from" | "to") => w.guide<HTMLInputElement>(`listen-tone-${end}`)!;
  const leave = async (w: Page, end: "from" | "to") => {
    await fireEvent.blur(box(w, end));
    await w.done();
  };

  test("listen: the tone's frequency is marked on the graph", async () => {
    const w = await tone();
    expect(w.eq.marker).toBeNull();
    await w.click("listen-play");
    expect(w.player.last("play")!.tone_hz).toBeCloseTo(632.46, 1);
    expect(w.eq.marker).toBeCloseTo(632.46, 1);
    await w.slide("listen-tone", 10000);
    expect(w.eq.marker).toBe(20000);
    await w.click("listen-play");
    expect(w.eq.marker).toBeNull();
  });

  test("the tone's row shows only for the tone, your file's only for your file", async () => {
    const w = await openListen(also);
    const seen = () => [!!w.guide("listen-tone"), !!w.guide("listen-file")];
    expect(seen()).toEqual([false, false]);
    await w.sound("tone");
    expect(seen()).toEqual([true, false]);
    await w.sound("file");
    expect(seen()).toEqual([false, true]);
  });

  test("the tone says its frequency (“632 Hz”, “1.25 kHz”), also to a screen reader", async () => {
    const w = await tone({ choices: { tone_from: 1000, tone_to: 1562.5 } });
    expect(w.bar().querySelector(".hz")!.textContent).toBe("1.25 kHz");
    expect(w.guide("listen-tone")!.getAttribute("aria-valuetext")).toBe("1.25 kHz");
  });

  test("listen: the tone's From and To show the values used (\"nan\", 5 Hz) and are kept for the next start", async () => {
    const w = await tone();
    await w.type("listen-tone-from", "nan");
    expect(w.listen.sound.from).toBe(20);
    await w.type("listen-tone-from", "5");
    await leave(w, "from");
    expect([box(w, "from").value, w.listen.sound.from]).toEqual(["20", 20]);
    await w.type("listen-tone-from", "100");
    await leave(w, "from");
    await w.type("listen-tone-to", "5000,7");
    await leave(w, "to");
    expect([box(w, "from").value, box(w, "to").value]).toEqual(["100", "5001"]);
    await said("Adjusted to 5001 (allowed: 20 to 20000 Hz)");
    expect(argsOf("app_set_ui").at(-1)).toEqual({ key: "listen", value: { tone_from: 100, tone_to: 5001 } });
  });

  test("listen: Tone from and to as the other number boxes: a value that isn't a number is red with “Enter a number”, From above To red with “Must be at most …”, neither used; a value past a limit is red with “Allowed: 20 to 20000 Hz”, and on leaving moves to the limit with “Adjusted to 20 (allowed: 20 to 20000 Hz)”", async () => {
    const w = await tone({ choices: { tone_to: 1000 } });
    const shows = () => [box(w, "from").classList.contains("bad"), tipOf(box(w, "from")), w.listen.sound.from];
    await w.type("listen-tone-from", "abc");
    expect(shows()).toEqual([true, "Enter a number", 20]);
    await leave(w, "from");
    expect([box(w, "from").value, ...shows()]).toEqual(["abc", true, "Enter a number", 20]);
    await w.type("listen-tone-from", "2000");
    expect(shows()).toEqual([true, "Must be at most 1000 Hz", 20]);
    // (To higher: From is right now, and used)
    await w.type("listen-tone-to", "3000");
    expect(shows()).toEqual([false, "", 2000]);
    await w.type("listen-tone-from", "5");
    expect(shows()).toEqual([true, "Allowed: 20 to 20000 Hz", 2000]);
    await leave(w, "from");
    expect([box(w, "from").value, ...shows()]).toEqual(["20", false, "", 20]);
    await said("Adjusted to 20 (allowed: 20 to 20000 Hz)");
    await w.type("listen-tone-from", "");
    await leave(w, "from");
    expect(box(w, "from").value).toBe("20");
  });

  test("the tone goes no higher than the sound card can", async () => {
    const player = new Player();
    player.top = 11999;
    const w = await tone({ player, choices: { tone: 1 } });
    await w.click("listen-play");
    expect(w.eq.marker).toBe(11999);
    expect(w.player.last("set")).toEqual({ tone_hz: 11999 });
  });
});

describe("your audio file", () => {
  const line = (w: Page) => w.bar().querySelector(".file .muted")!.textContent;

  test("Play with none read asks for one, then plays it, and tells its name and length", async () => {
    const w = await openListen(also);
    await w.sound("file");
    expect(line(w)).toBe("MP3, FLAC, WAV, OGG…");
    dialogs.answer("open", "D:\\Music\\My song.flac");
    await w.click("listen-play");
    await waitFor(() => expect(w.player.last("play")).toMatchObject({ source: "file" }));
    expect(argsOf("plugin:dialog|open").at(-1)).toMatchObject({
      options: { title: "Your audio file", defaultPath: "C:\\Users\\you" },
    });
    expect(line(w)).toBe("My song.flac (12 s, loops)");
  });

  test("the window closed with no file: Play again, and not the sound before", async () => {
    const w = await openListen(also);
    await w.click("listen-play");
    dialogs.answer("open", null);
    await w.sound("file");
    await waitFor(() => expect(w.player.playing).toBe(false));
    expect(play(w).textContent!.trim()).toBe("Play");
  });

  test("the window closed to the tray while the file is read, or while the music is made: nothing plays there", async () => {
    const w = await openListen(also);
    const music = held<null>();
    const made = w.player.play.bind(w.player);
    also({ audio_play: (args) => music.answer.then(() => made(args)) as never });
    play(w).click();
    await waitFor(() => expect(count("audio_play")).toBe(1));
    await emit("window-hiding", null);
    music.give(null);
    await w.done();
    expect(w.player.asked.map(([what]) => what)).toEqual(["play", "stop"]);
    expect([w.player.playing, play(w).textContent!.trim()]).toEqual([false, "Play"]);
    await w.sound("file");
    const file = held<null>();
    const read = { name: "a.mp3", words: "a.mp3 (3 s, loops)", read: true, seconds: 3 };
    also({ audio_open_file: () => file.answer.then(() => read) as never });
    dialogs.answer("open", "D:\\a.mp3");
    await w.click("listen-play");
    await waitFor(() => expect(line(w)).toBe("a.mp3 (loading…)"));
    await emit("window-hiding", null);
    file.give(null);
    await waitFor(() => expect(line(w)).toBe("a.mp3 (3 s, loops)"));
    await w.done();
    expect([w.player.count("play"), play(w).textContent!.trim()]).toEqual([1, "Play"]);
    // (shown again: its Play plays it)
    also({ audio_play: made });
    await w.click("listen-play");
    await waitFor(() => expect(w.player.last("play")).toMatchObject({ source: "file" }));
  });

  test("the window closed to the tray while Windows' file window is open, or before Rust says that your file is gone: nothing plays, and no file is asked for from the tray", async () => {
    const w = await openListen(also);
    await w.sound("file");
    const chosen = held<string>();
    dialogs.answer("open", chosen.answer);
    play(w).click();
    await waitFor(() => expect(count("plugin:dialog|open")).toBe(1));
    await emit("window-hiding", null);
    chosen.give("D:\\a.mp3");
    await waitFor(() => expect(line(w)).toBe("a.mp3 (12 s, loops)"));
    await w.done();
    expect([w.player.count("play"), play(w).textContent!.trim()]).toEqual([0, "Play"]);
    const gone = held<null>();
    also({ audio_play: () => gone.answer.then(() => Promise.reject({ kind: "missing", field: "file" })) as never });
    play(w).click();
    await waitFor(() => expect(count("audio_play")).toBe(1));
    await emit("window-hiding", null);
    gone.give(null);
    await w.done();
    expect([count("plugin:dialog|open"), play(w).textContent!.trim()]).toEqual([1, "Play"]);
  });

  test("a file that can't be read says so in its row, and nothing plays", async () => {
    const w = await openListen(also);
    await w.sound("file");
    dialogs.answer("open", "D:\\Music\\song.m4a");
    await w.click("listen-play");
    await waitFor(() => expect(line(w)).toBe("Couldn't read song.m4a. Use an MP3, FLAC, WAV, or OGG file."));
    expect(w.player.count("play")).toBe(0);
    expect(play(w).textContent!.trim()).toBe("Play");
  });

  test("Rust has no file any more (the app started again): Play asks for one", async () => {
    const w = await openListen(also);
    await w.sound("file");
    dialogs.answer("open", "D:\\a.mp3");
    await w.click("listen-file");
    await waitFor(() => expect(line(w)).toContain("a.mp3 (12 s"));
    w.player.refuses = cmdError("missing", "Missing file");
    dialogs.answer("open", null);
    await w.click("listen-play");
    await waitFor(() => expect(count("audio_play")).toBe(1));
    await w.done();
    expect(play(w).textContent!.trim()).toBe("Play");
    expect(boxes.shown).toBeFalsy();
  });

  test("the file chosen last is the one read, whichever answer comes first", async () => {
    const w = await openListen(also);
    await w.sound("file");
    const first = held<null>();
    also({
      audio_open_file: ({ path }) =>
        (path === "D:\\a.mp3" ? first.answer : { name: "b.mp3", words: "b.mp3 (3 s, loops)", read: true, seconds: 3 }) as never,
    });
    dialogs.answer("open", "D:\\a.mp3");
    await w.click("listen-file");
    await waitFor(() => expect(line(w)).toBe("a.mp3 (loading…)"));
    dialogs.answer("open", "D:\\b.mp3");
    await w.click("listen-file");
    await waitFor(() => expect(line(w)).toBe("b.mp3 (3 s, loops)"));
    first.give(null);
    await w.done();
    expect(line(w)).toBe("b.mp3 (3 s, loops)");
  });
});

describe("the playing device's own EQ", () => {
  const DEVICE: DeviceEq = {
    key: "dev-1",
    device: "Headphones (USB DAC)",
    words:
      "Headphones (USB DAC) has “UI check” on, which also affects the sound you hear in Listen. Disable it while comparing.",
  };
  const withEq = () => {
    const player = new Player();
    player.device = DEVICE;
    return openListen(also, { player });
  };
  const card = (w: Page) => w.bar().querySelector(".infobar");

  test("listen: the device's own EQ (Use on device switched it on) is said: it plays on top", async () => {
    const w = await openListen(also);
    expect(card(w)).toBeNull();
    w.player.device = DEVICE;
    await emit("switcher", { what: "profiles" });
    await waitFor(() => expect(card(w)?.textContent).toContain("“UI check” on, which also affects the sound"));
  });

  test("listen: the device's own EQ is said in Windows 11's warning card, as the banner: the warning symbol (read as “Warning”) in the warning colour, the words wrapping, Switch it off at the right", async () => {
    const w = await withEq();
    const [sign, words, button] = [...card(w)!.children];
    expect(sign.getAttribute("aria-label") ?? sign.textContent).toContain("Warning");
    expect(words.textContent).toBe(DEVICE.words);
    expect(button.textContent!.trim()).toBe("Disable it");
  });

  test("listen: Disable it switches the device's EQ off for now, as the hotkey does (the window's bar then has Enable it again: tests\\main), and says nothing more", async () => {
    const w = await withEq();
    await w.click("listen-device-eq-off");
    await waitFor(() => expect(card(w)).toBeNull());
    expect([argsOf("sw_compare_off"), count("sw_set_active"), bubbleWords("say")]).toEqual([[{ key: "dev-1" }], 0, ""]);
  });

  test("listen: Disable it, which goes once it has done its work, gives the focus to Play beside it; one that goes by itself leaves the focus where you are", async () => {
    const w = await withEq();
    const goes = async (from: string, press: boolean) => {
      w.guide(from)!.focus();
      if (press) await w.click("listen-device-eq-off");
      else {
        w.player.device = null;
        await emit("switcher", { what: "profiles" });
      }
      await waitFor(() => expect(card(w)).toBeNull());
      await w.done();
      return focused();
    };
    const pressed = await goes("listen-device-eq-off", true);
    w.player.device = DEVICE;
    await emit("switcher", { what: "profiles" });
    await waitFor(() => expect(card(w)).toBeTruthy());
    expect([pressed, await goes("listen-same-level", false)]).toEqual(["listen-play", "listen-same-level"]);
  });

  test("a device's EQ that can't be switched off says why, and its warning stays", async () => {
    const w = await withEq();
    also({ sw_compare_off: () => Promise.reject(cmdError("words", "Couldn't change EQ: the disk is full")) });
    await w.click("listen-device-eq-off");
    await said("Couldn't change EQ: the disk is full");
    expect(card(w)).toBeTruthy();
  });
});

describe("names and Help", () => {
  test("every control of the bar has a name for the Guide, a name for a screen reader and its Help", async () => {
    const player = new Player(pins(2));
    player.device = { key: "k", device: "d", words: "w" };
    const w = await openListen(also, { player });
    for (const source of ["tone", "file"] as const) {
      await w.sound(source);
      expect(conventionProblems(w.bar())).toEqual([]);
      for (const el of w.bar().querySelectorAll<HTMLElement>("button, input, [role='combobox']")) {
        const name = el.getAttribute("aria-label") ?? (el.closest("label") ?? el).textContent;
        expect(name?.trim(), el.outerHTML).toBeTruthy();
      }
    }
    await w.sound("tone");
    const help = (guide: string) => helpKeyOf(w.guide(guide));
    expect(
      ["listen-sound", "listen-volume", "listen-same-level", "listen-tone-from", "listen-tone-to", "listen-blind"].map(help),
    ).toEqual(["#snd-src", "#snd-vol", "#snd-lm", "#tone-from", "#tone-from", "#snd-blind"]);
    expect(help("compare-add-selected")).toBe("snd_list");
  });
});

test("the page made again after its web view went has the bar as it was: the version, the blind test, your file", async () => {
  const player = new Player(pins(2));
  const w = await openListen(also, { player });
  await w.sound("file");
  dialogs.answer("open", "D:\\a.mp3");
  await w.click("listen-file");
  await w.done();
  await w.click("listen-blind");
  await w.click("listen-blind-best");
  await w.click("listen-blind-again");
  const before = w.listen.versions.kept();
  await emit("window-hiding", null);
  const session = argsOf("session_save").at(-1);
  cleanup();

  const again = await openListen((h) => also({ ...h, session_load: session as never }), { player });
  await again.done();
  expect(again.listen.versions.kept()).toEqual(before);
  expect([before.rounds, before.order!.length, again.blind()]).toEqual([1, 4, ["This one sounds best", "End test"]]);
  expect(again.bar().querySelector(".file .muted")!.textContent).toBe("a.mp3 (12 s, loops)");
  // (Rust still has the file: Play asks for none)
  await again.click("listen-play");
  expect(player.last("play")).toMatchObject({ source: "file", chosen: before.active });
});
