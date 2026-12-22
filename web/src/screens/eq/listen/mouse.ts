// What a click is on must not move under it: a change that a press brings (a name typed, as its box is left) shows
// once the mouse button is up.

let down = false;
const waiting = new Set<() => void>();
const release = () => {
  down = false;
  for (const go of waiting) go();
  waiting.clear();
};
if (typeof window !== "undefined") {
  window.addEventListener("pointerdown", () => (down = true), true);
  // (a click comes after its pointerup)
  for (const type of ["pointerup", "pointercancel"]) window.addEventListener(type, () => setTimeout(release), true);
}

/** Now, or when the mouse button is up and its click is over. */
export const whenUp = (go: () => void) => (down ? void waiting.add(go) : go());
