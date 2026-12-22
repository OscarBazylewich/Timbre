// Where the focus goes as a dialog or a box closes (src\lib\ui\focus-back.ts, in Settings' Frame and MessageBox): to the
// control it was opened from, else to a neighbour that the opener names (UI-RULES 30).

import { render } from "@testing-library/svelte";
import { createRawSnippet, tick } from "svelte";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import MessageBox from "../../src/screens/main/MessageBox.svelte";
import Frame from "../../src/screens/main/settings/Frame.svelte";

let from: HTMLButtonElement;
beforeEach(() => {
  from = document.createElement("button");
  document.body.append(from);
  from.focus();
});
afterEach(() => from.remove());

const children = createRawSnippet(() => ({ render: () => "<p>Words</p>" }));
const beside = vi.fn();
const box = () => render(MessageBox, { title: "Use", words: "Words", onok: () => {}, beside });
const frame = () => render(Frame, { title: "Delete", guide: "a-frame", onclose: () => {}, beside, children });
const close = async (shown: { unmount: () => void }) => {
  shown.unmount();
  await tick();
};
const kinds = { "a box": box, "a dialog": frame };

for (const [name, open] of Object.entries(kinds)) {
  test(`window parts: ${name} that closes gives the focus back to the control that had it before`, async () => {
    const shown = open();
    const inside = document.querySelector("dialog")!.contains(document.activeElement);
    await close(shown);
    expect([inside, document.activeElement === from, beside.mock.calls.length]).toEqual([true, true, 0]);
  });

  test(`window parts: when that control is off or gone, ${name} asks its opener for a neighbour`, async () => {
    const shown = open();
    from.disabled = true;
    await close(shown);
    const off = beside.mock.calls.length;
    from.disabled = false;
    from.focus();
    const again = open();
    from.remove();
    await close(again);
    expect([off, beside.mock.calls.length]).toEqual([1, 2]);
  });
}

test("window parts: a control that comes on again with the dialog's end has the focus", async () => {
  const shown = frame();
  from.disabled = true;
  shown.unmount();
  from.disabled = false;
  await tick();
  expect(document.activeElement).toBe(from);
});

test("window parts: a box shown as another one closes, or over a dialog, still leads back to the first control", async () => {
  const [first, over] = [box(), frame()];
  first.unmount();
  const second = box();
  await tick();
  // (the dialog between them goes first)
  await close(over);
  await close(second);
  expect([document.activeElement === from, beside.mock.calls.length]).toEqual([true, 0]);
});

test("window parts: a dialog that closes leaves the focus where its opener put it", async () => {
  const other = document.createElement("button");
  document.body.append(other);
  const shown = frame();
  shown.unmount();
  other.focus();
  await tick();
  expect(document.activeElement).toBe(other);
  other.remove();
});
