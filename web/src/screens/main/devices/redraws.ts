// When Devices and Profiles draw again (window.py's _changed, SH-WN-07): after any change of the switcher's while the
// window shows; while it is hidden only after a change of the profiles or of Equalizer APO; and once in full when it
// shows again.

import { on } from "../../../lib/api";

export interface Redraws {
  /** The window is hidden: nothing is asked of Equalizer APO for a line nobody sees. */
  hidden: () => boolean;
  stop: () => void;
}

export function redraws(draw: () => void): Redraws {
  let hidden = false;
  const offs = [
    on("switcher", ({ what }) => {
      if (!hidden || what === "apo" || what === "profiles") draw();
    }),
    on("window-hiding", () => {
      hidden = true;
    }),
  ];
  // (Rust shows the window in front, so its page gets the focus)
  const shown = () => {
    if (!hidden) return;
    hidden = false;
    draw();
  };
  window.addEventListener("focus", shown);
  return {
    hidden: () => hidden,
    stop: () => {
      for (const off of offs) off();
      window.removeEventListener("focus", shown);
    },
  };
}
