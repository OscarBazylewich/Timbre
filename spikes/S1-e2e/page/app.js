// Spike S1's page: one page for both windows; the window's label picks what it shows, as the app's index.html will.
// It says ready (html[data-ready]) once its view is made and the program has shown its window.

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const label = window.__TAURI_INTERNALS__.metadata.currentWindow.label;
document.documentElement.dataset.window = label;

const MODELS = [
  "Sennheiser HD 600", "Sennheiser HD 650", "Sennheiser HD 660S2", "Sennheiser HD 800 S", "Sennheiser HD 560S",
  "Sennheiser IE 600", "Sennheiser IE 900", "Beyerdynamic DT 770 PRO", "Beyerdynamic DT 880", "Beyerdynamic DT 990",
  "Beyerdynamic DT 1990 PRO", "AKG K371", "AKG K702", "AKG K712 PRO", "Audio-Technica ATH-M50x",
  "Audio-Technica ATH-R70x", "Sony WH-1000XM5", "Sony MDR-7506", "HiFiMAN Sundara", "HiFiMAN Edition XS",
  "HiFiMAN Arya", "Focal Clear", "Focal Utopia", "Moondrop Blessing 3", "Moondrop Aria 2", "Truthear Hexa",
  "Etymotic ER2XR", "Apple AirPods Pro 2", "Bose QuietComfort Ultra", "Koss KPH30i",
];

const el = (id) => document.getElementById(id);

// Every key the page gets (the driver reads it to see what reached the page).
const keys = [];
window.__keys = keys;
window.addEventListener(
  "keydown",
  (e) => keys.push({ key: e.key, code: e.code, repeat: e.repeat, ctrl: e.ctrlKey, alt: e.altKey, shift: e.shiftKey }),
  true,
);

// Frames drawn so far: a page whose frames stop (a hidden one) stops counting.
window.__frames = 0;
const frame = () => {
  window.__frames += 1;
  requestAnimationFrame(frame);
};
requestAnimationFrame(frame);

async function mainView() {
  el("main-view").hidden = false;
  document.title = "S1 main";
  let clicks = 0;
  el("count").addEventListener("click", () => {
    clicks += 1;
    el("clicks").textContent = String(clicks);
  });
  el("find").addEventListener("click", () => invoke("find_open"));
  window.addEventListener("keydown", (e) => {
    el("keys").textContent = keys.slice(-5).map((k) => k.key).join(" ");
    if (e.key === "F1") e.preventDefault();
  });
  await listen("used", (e) => {
    el("used").textContent = `Used: ${e.payload}`;
  });
}

function findView() {
  el("find-view").hidden = false;
  document.title = "Find";
  const search = el("search");
  const show = () => {
    const words = search.value.toLowerCase().split(/\s+/).filter(Boolean);
    const rows = MODELS.filter((m) => words.every((w) => m.toLowerCase().includes(w)));
    el("rows").replaceChildren(
      ...rows.map((name) => {
        const li = document.createElement("li");
        const span = document.createElement("span");
        span.textContent = name;
        const use = document.createElement("button");
        use.type = "button";
        use.textContent = "Use";
        use.setAttribute("aria-label", `Use ${name}`);
        use.addEventListener("click", () => invoke("find_use", { name }));
        li.append(span, use);
        return li;
      }),
    );
    el("found").textContent = `${rows.length} of ${MODELS.length}`;
  };
  search.addEventListener("input", show);
  show();
  el("close").addEventListener("click", () => invoke("find_close"));
  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape") invoke("find_close");
  });
  search.focus();
}

(async () => {
  if (label === "find") findView();
  else await mainView();
  await invoke("win_ready");
  document.documentElement.dataset.ready = "1";
})().catch((e) => {
  document.documentElement.dataset.failed = String(e);
});
