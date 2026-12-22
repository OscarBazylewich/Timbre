// A pressed key's text (settings\keys.ts), held to the same cases as rust\winsys\tests\hotkeys.rs's text_of_key, and
// its names to Qt's own as recorded in winsys.json: Rust reads this text back as the hotkey.

import { expect, test } from "vitest";
import recorded from "../../../rust/winsys/tests/fixtures/winsys.json?raw";
import { isModifier, keyText, layoutNow, type Pressed } from "../../src/screens/main/settings/keys";

const press = (keyCode: number, held = "", more: Partial<Pressed> = {}): Pressed => ({
  keyCode,
  code: "",
  key: "",
  ctrlKey: held.includes("c"),
  altKey: held.includes("a"),
  shiftKey: held.includes("s"),
  metaKey: held.includes("w"),
  ...more,
});

test("hotkey: a pressed key in the page is written as Rust writes it (the modifiers' order, letters, digits, F1 to F24, named keys); a modifier alone and the number pad's keys are none", () => {
  const cases: [number, string, string][] = [
    [0x45, "ca", "Ctrl+Alt+E"],
    [0x31, "wc", "Meta+Ctrl+1"],
    [0x20, "ca", "Ctrl+Alt+Space"],
    [0x70, "", "F1"],
    [0x87, "cas", "Ctrl+Alt+Shift+F24"],
    [0xad, "", "Volume Mute"],
    [0xb3, "", "Media Play"],
    [0xb0, "c", "Ctrl+Media Next"],
    [0x2e, "ca", "Ctrl+Alt+Del"],
    [0x21, "c", "Ctrl+PgUp"],
    [0x10, "cs", ""],
    [0x11, "c", ""],
    [0x5b, "w", ""],
    [0x60, "c", ""],
    [0xe5, "", ""],
  ];
  expect(cases.map(([k, held]) => keyText(press(k, held)))).toEqual(cases.map(([, , text]) => text));
  expect([0x10, 0x11, 0x12, 0x5b, 0x5c, 0xa3].every((keyCode) => isModifier({ keyCode }))).toBe(true);
});

test("hotkey: a punctuation key is the character that this keyboard types without Shift; without the keyboard's layout, the one typed; a key that types more than one character is none", () => {
  const german = new Map([["BracketLeft", "ü"], ["Comma", ","]]);
  const at = (code: string, key: string, held = "ca") => press(0xba, held, { code, key });
  expect([
    keyText(at("BracketLeft", "Ü", "cs"), german),
    keyText(at("Comma", "<", "cs"), german),
    keyText(at("Period", ".", "ca"), german),
    keyText(at("Period", "."), null),
    keyText(at("Quote", "Dead"), null),
    keyText(press(0xdb, "", { code: "BracketLeft", key: "ß" }), null),
  ]).toEqual(["Ctrl+Shift+Ü", "Ctrl+Shift+,", "Ctrl+Alt+.", "Ctrl+Alt+.", "", "ß"]);
});

test("hotkey: Ctrl+Alt on a keyboard whose key types something with AltGr is still Ctrl+Alt", () => {
  const e = press(0x45, "", { getModifierState: (k) => k === "AltGraph" });
  expect(keyText(e)).toBe("Ctrl+Alt+E");
});

test("hotkey: each named key has the name Qt gave it", () => {
  const names = new Set(Object.values(JSON.parse(recorded).qt_keys as Record<string, [number, string]>).map(([, n]) => n));
  const mine: string[] = [];
  for (let k = 0; k < 256; k++) mine.push(keyText(press(k)));
  const named = mine.filter((n) => n.length > 1);
  expect(named.length).toBeGreaterThan(50);
  expect(named.filter((n) => !names.has(n))).toEqual([]);
});

test("hotkey: the keyboard's layout is asked of the engine; an engine without it, or that refuses, gives none", async () => {
  const none = await layoutNow();
  const put = (getLayoutMap: () => Promise<unknown>) =>
    Object.defineProperty(navigator, "keyboard", { configurable: true, value: { getLayoutMap } });
  try {
    put(async () => new Map([["KeyA", "a"]]));
    const given = await layoutNow();
    put(async () => {
      throw new Error("not allowed");
    });
    expect([none, given?.get("KeyA"), await layoutNow()]).toEqual([null, "a", null]);
  } finally {
    Reflect.deleteProperty(navigator, "keyboard");
  }
});
