// A key pressed in a hotkey box as Qt's key text ("Ctrl+Alt+E"), the text settings.json holds and app_set_hotkey takes:
// the same table and the same outcome as rust\winsys\src\hotkey's text_of_key, which its tests hold to Qt's own.

/** What of a key event counts. `keyCode` is Windows' own number of the key. */
export interface Pressed {
  keyCode: number;
  code: string;
  key: string;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
  getModifierState?: (key: string) => boolean;
}

/** The character each key of this keyboard types unshifted, by the key's place ("Comma": ","). */
export type Layout = Pick<ReadonlyMap<string, string>, "get">;

const NAMES: Readonly<Record<number, string>> = {
  0x08: "Backspace",
  0x09: "Tab",
  0x0c: "Clear",
  0x0d: "Return",
  0x13: "Pause",
  0x14: "CapsLock",
  0x1b: "Esc",
  0x20: "Space",
  0x21: "PgUp",
  0x22: "PgDown",
  0x23: "End",
  0x24: "Home",
  0x25: "Left",
  0x26: "Up",
  0x27: "Right",
  0x28: "Down",
  0x2c: "Print",
  0x2d: "Ins",
  0x2e: "Del",
  0x2f: "Help",
  0x5d: "Menu",
  0x90: "NumLock",
  0x91: "ScrollLock",
  0xa6: "Back",
  0xa7: "Forward",
  0xa8: "Refresh",
  0xa9: "Stop",
  0xaa: "Search",
  0xab: "Favorites",
  0xac: "Home Page",
  0xad: "Volume Mute",
  0xae: "Volume Down",
  0xaf: "Volume Up",
  0xb0: "Media Next",
  0xb1: "Media Previous",
  0xb2: "Media Stop",
  0xb3: "Media Play",
  0xb4: "Launch Mail",
  0xb5: "Launch Media",
  0xb6: "Launch (0)",
  0xb7: "Launch (1)",
};

/** Shift, Ctrl, Alt, the left and right Windows keys, and their left and right ones. */
export function isModifier(e: Pick<Pressed, "keyCode">): boolean {
  const k = e.keyCode;
  return (k >= 0x10 && k <= 0x12) || k === 0x5b || k === 0x5c || (k >= 0xa0 && k <= 0xa5) || k === 0xe1;
}

const punctuation = (k: number) => (k >= 0xba && k <= 0xc0) || (k >= 0xdb && k <= 0xdf) || k === 0xe2;

function name(e: Pressed, layout: Layout | null): string {
  const k = e.keyCode;
  if ((k >= 0x41 && k <= 0x5a) || (k >= 0x30 && k <= 0x39)) return String.fromCharCode(k);
  if (k >= 0x70 && k <= 0x87) return `F${k - 0x6f}`;
  if (!punctuation(k)) return NAMES[k] ?? "";
  // (the character without Shift: "Ctrl+Shift+,", not "Ctrl+Shift+<")
  const typed = layout?.get(e.code) ?? e.key;
  if ([...typed].length !== 1) return "";
  const capital = typed.toUpperCase();
  return capital.length === 1 ? capital : typed;
}

/** The key's text; "" for a modifier alone, and for a key that can't be a hotkey (the number pad's). */
export function keyText(e: Pressed, layout: Layout | null = null): string {
  if (isModifier(e)) return "";
  const key = name(e, layout);
  if (!key) return "";
  // (the engine says AltGr for Ctrl+Alt on a keyboard whose key types something with AltGr: ę on a Polish one)
  const altGr = e.getModifierState?.("AltGraph") ?? false;
  const held: [boolean, string][] = [
    [e.metaKey, "Meta"],
    [e.ctrlKey || altGr, "Ctrl"],
    [e.altKey || altGr, "Alt"],
    [e.shiftKey, "Shift"],
  ];
  return [...held.filter(([on]) => on).map(([, words]) => words), key].join("+");
}

/** This keyboard's characters, or null where the engine can't say. */
export async function layoutNow(): Promise<Layout | null> {
  const keyboard = (navigator as Navigator & { keyboard?: { getLayoutMap?: () => Promise<Layout> } }).keyboard;
  return (await keyboard?.getLayoutMap?.().catch(() => null)) ?? null;
}
