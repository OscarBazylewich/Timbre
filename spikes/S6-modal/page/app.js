// Spike S6's page: one page for the ten windows; the window's label picks what it shows, as the app's index.html
// will. Each window has S2's F1 rule; it asks Rust for Help with the entry of the setting under the pointer, else of
// the control with the focus (GH-F01). Only this window's own parts count: a window that Windows blocks behind a
// blocking one gets no pointer and no keys, so its page never answers an F1 then (GH-F03).
// The page says ready (html[data-ready]) once its view is made and Rust has shown its window.

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const label = window.__TAURI_INTERNALS__.metadata.currentWindow.label;
document.documentElement.dataset.window = label;

const el = (id) => document.getElementById(id);
const open = (target, args) => invoke("win_open", { label: target, from: label, args: args ?? null });
const close = () => invoke("win_close", { label });

// Every key the page gets, and every Help this page asked for (the tests read them).
const keys = [];
const helps = [];
window.__keys = keys;
window.__helps = helps;
window.addEventListener(
  "keydown",
  (e) => keys.push({ key: e.key, repeat: e.repeat, ctrl: e.ctrlKey, alt: e.altKey, shift: e.shiftKey }),
  true,
);

// The setting under the pointer: the closest part with a Help entry, while the pointer is over this window.
let under = null;
document.addEventListener("pointermove", (e) => {
  under = e.target instanceof Element ? e.target.closest("[data-help]") : null;
});
document.addEventListener("pointerout", (e) => {
  if (!e.relatedTarget) under = null;
});

// F1 (S2's rule): no Ctrl, Alt, Shift or Win, not a held key's repeat, not taken by a control (a hotkey box).
window.addEventListener("keydown", (e) => {
  if (e.key !== "F1" || e.ctrlKey || e.altKey || e.shiftKey || e.metaKey || e.repeat || e.defaultPrevented) return;
  e.preventDefault();
  const at = under ?? (document.activeElement instanceof Element ? document.activeElement.closest("[data-help]") : null);
  const entry = at?.dataset.help ?? null;
  helps.push(entry);
  invoke("help_open", { entry, from: label });
});

// Esc closes the windows that block the others and Adjust the target, as today (the title bar's X too).
const ESC_CLOSES = ["find", "sources", "others", "results", "history", "wait", "adjust"];
window.addEventListener("keydown", (e) => {
  if (e.key === "Escape" && ESC_CLOSES.includes(label)) close();
});

// The owner's look (DECISION.md): what to try, on the main window.
const STEPS = [
  "Click Find. Find a measurement opens in the middle of this window. Click this window, or drag it by its top bar: nothing happens here; Windows flashes Find (it may play its sound, as with any Windows dialog).",
  "The taskbar shows one button for the test build: Find has none of its own.",
  "In Find, click Known rig, then press F1. Help opens over Find at set-pk-f-sure, with a taskbar button of its own. Click Find: Windows flashes Help.",
  "Type in Help's search box: the letters go there. Close Help with its ✕. Press Space: Known rig changes (Find has the keys again).",
  "Click Sources: it opens over Find. With the pointer over Folders, press F1: Help opens over Sources at set-library-folders. Close Help, then press Esc: Sources closes; press Space: Known rig changes.",
  "Click Trace on the Truthear Gate row: the wait opens over Find. Click \"Stand-in: the picture comes in 10 s\", then Paste the image, and press F1: Help opens over the wait. 10 seconds later the wait and Find close by themselves; Help stays open, and this window takes clicks again.",
  "Click Trace a graph image: the tracer opens with a taskbar button of its own. Click Target of the graph, press F1: Help comes in front at tr-target-line; the tracer and this window still take clicks.",
  "Click Adjust: Adjust the target opens in front of this window, with no taskbar button; this window still takes clicks.",
  "Each window opened within the screen, above the taskbar. Close the windows, then this one with its ✕ at the top right.",
];

async function view() {
  document.querySelector(`[data-view="${label}"]`).hidden = false;
  const args = await invoke("win_args");
  if (label === "main") {
    el("find").addEventListener("click", () => open("find", { kind: "measurement" }));
    el("others").addEventListener("click", () => open("others"));
    el("adjust").addEventListener("click", () => open("adjust"));
    el("history").addEventListener("click", () => open("history"));
    el("results").addEventListener("click", () => open("results"));
    el("tracer").addEventListener("click", () => open("tracer"));
    el("help-btn").addEventListener("click", () => invoke("help_open", { entry: null, from: label }));
    el("quit").addEventListener("click", () => invoke("quit"));
    if (args.look) {
      el("steps").replaceChildren(
        ...STEPS.map((s) => {
          const li = document.createElement("li");
          li.textContent = s;
          return li;
        }),
      );
      el("steps").hidden = false;
    }
  } else if (label === "find") {
    el("sources").addEventListener("click", () => open("sources"));
    el("trace-row").addEventListener("click", () => open("wait", { entry: "Truthear Gate" }));
    el("find-q").focus();
  } else if (label === "wait") {
    el("cancel").addEventListener("click", close);
    // (the owner's look: the picture "comes" 10 s later, so Help can be opened over the wait meanwhile)
    el("got").addEventListener("click", () => setTimeout(() => invoke("wait_got_picture"), 10_000));
  } else if (label === "help") {
    const show = (entry) => {
      el("entry").textContent = entry ? `Entry: ${entry}` : "How to make an EQ";
      document.documentElement.dataset.entry = entry ?? "";
    };
    show(args.entry ?? null);
    await listen("help-entry", (e) => show(e.payload));
  }
}

(async () => {
  await view();
  await invoke("win_ready");
  document.documentElement.dataset.ready = "1";
})().catch((e) => {
  document.documentElement.dataset.failed = String(e);
});
