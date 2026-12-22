// The page of the wait window's pictures (pictures.html, served by Vite while pictures.mjs takes them): the window over
// a stand-in of Rust. The script calls show(which) and reads the height that the page asked for.

import "../../src/theme/tokens.css";
import "../../src/theme/base.css";
import "../../src/theme/controls.css";
import "../../src/theme/focus.css";
import { mount } from "svelte";
import App from "../../src/App.svelte";
import { listen } from "@tauri-apps/api/event";
import { cmdError, standIn } from "../../src/lib/api/mock";
import { LONG, NO_IMAGE, WORDS } from "./words";

const page = window as unknown as { height: number; show: (which: "usual" | "long" | "no folder") => Promise<void> };
page.show = async (which) => {
  const words = which === "long" ? LONG : which === "usual" ? WORDS : { ...WORDS, folder: null, watches: "Auto-imports the next image copied to your clipboard", steps: [WORDS.steps[0], WORDS.steps[1].split("\n")[0]] };
  standIn({
    win_args: words as never,
    wait_paste: () => {
      throw cmdError("words", NO_IMAGE);
    },
  });
  await listen<number>("wait-height", (e) => (page.height = e.payload));
  mount(App, { target: document.body, props: { label: "wait" } });
  await document.fonts.ready;
};
document.documentElement.dataset.ready = "";
