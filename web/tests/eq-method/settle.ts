import { tick } from "svelte";

/** What the page does with an answer is done: its promises, and the turn after them. */
export async function settle(): Promise<void> {
  for (let i = 0; i < 3; i++) {
    await new Promise((r) => setTimeout(r, 0));
    await tick();
  }
}
