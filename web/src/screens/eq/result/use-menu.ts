// Use on device's menu (eq_page_result.py's _fill_use_menu, eq_page_parts.py's row_name and update_row_words): Rust's
// rows, their long names cut so that the menu stays narrow. A name is cut in its middle: the end ("… 10 filters") tells
// automatic names apart. Of where a profile is on, only the first device's name is cut: "and 2 more devices" stays.

import type { DeviceChoice } from "../../../lib/api/types/DeviceChoice.gen";
import type { UpdateRow } from "../../../lib/api/types/UpdateRow.gen";
import type { UseMenu } from "../../../lib/api/types/UseMenu.gen";
import type { MenuItem } from "../../../lib/ui";

/** The room of each of a row's two texts, in average small letters (1.7.17's 38 average letters, capitals counted). */
const ROOM = 41;
const LETTERS = "abcdefghijklmnopqrstuvwxyz";
const ON = "active on ";

/** A text's width (px) in a menu's row. */
export type Width = (text: string) => number;

/** The longest `make(n)` that fits, n letters of `text` in it; whole when it does. */
function cut(text: string, room: number, width: Width, make: (letters: string[], n: number) => string): string {
  if (width(text) <= room) return text;
  const letters = [...text];
  let [low, high] = [0, letters.length - 1];
  while (low < high) {
    const n = Math.ceil((low + high) / 2);
    if (width(make(letters, n)) <= room) low = n;
    else high = n - 1;
  }
  return make(letters, low);
}
const middle = (letters: string[], n: number) =>
  `${letters.slice(0, Math.ceil(n / 2)).join("")}…${letters.slice(letters.length - Math.floor(n / 2)).join("")}`;
const end = (letters: string[], n: number) => `${letters.slice(0, n).join("")}…`;

/** The rows' widths, measured as the page draws a menu's words; `done` takes the measure away. */
export function menuWidth(): { width: Width; done: () => void } {
  const span = document.createElement("span");
  span.style.cssText = "position: fixed; visibility: hidden; white-space: pre";
  document.body.append(span);
  const width = (text: string) => {
    if (!text) return 0;
    span.textContent = text;
    return span.getBoundingClientRect().width;
  };
  return { width, done: () => span.remove() };
}

export interface Actions {
  use: (device: string) => void;
  update: (profile: string) => void;
}

export function menuItems(menu: UseMenu, width: Width, { use, update }: Actions): MenuItem[] {
  if (menu.note !== null) return [{ text: menu.note, disabled: true }];
  const room = (width(LETTERS) / LETTERS.length) * ROOM;

  const device = ({ key, name, place }: DeviceChoice): MenuItem => {
    const text = cut(name, room, width, middle);
    return { text, end: place, tip: text === name ? undefined : name, onclick: () => use(key) };
  };
  const profile = (row: UpdateRow): MenuItem => {
    const at = row.text.lastIndexOf(row.name);
    const [before, after] = [row.text.slice(0, at), row.text.slice(at + row.name.length)];
    const name = cut(row.name, room - width(before + after), width, middle);
    const [first] = row.on_names;
    let place = row.place;
    if (first && width(place) > room) {
      const more = place.slice(ON.length + first.length);
      place = ON + cut(first, room - width(ON + more), width, end) + more;
    }
    return {
      text: before + name + after,
      end: place,
      disabled: !row.enabled,
      tip: name === row.name ? row.tip : row.tip_cut,
      onclick: () => update(row.id),
    };
  };

  const items: MenuItem[] = [];
  if (menu.own) items.push(profile(menu.own), { kind: "separator" });
  items.push(...menu.devices.map(device));
  if (menu.other_devices.length) items.push({ text: "Other devices", items: menu.other_devices.map(device) });
  if (menu.no_devices) items.push({ text: "No playback devices", disabled: true });
  const [on, others] = [menu.update_on.map(profile), menu.update_others.map(profile)];
  if (on.length || others.length) {
    const between: MenuItem[] = on.length && others.length ? [{ kind: "separator" }] : [];
    items.push({ kind: "separator" }, { text: "Update a profile", items: [...on, ...between, ...others] });
  }
  return items;
}
