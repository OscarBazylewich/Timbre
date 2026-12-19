"use strict";
// The page side of spike S2: it logs what reaches it, applies the rules the app will use (F1 opens Help once per
// press; a hotkey box takes F1 first), and answers the test build's questions (window.__s2, read through the
// DevTools protocol's Runtime.evaluate).
(() => {
  const $ = (id) => document.getElementById(id);
  const S = (window.__s2 = { ready: false, log: [], help: 0, hotkeys: [], changes: {} });
  S.loads = (Number(sessionStorage.getItem("loads")) || 0) + 1;
  sessionStorage.setItem("loads", String(S.loads));
  const desc = (el) =>
    !el || el === document.body || el === document.documentElement ? "body" : el.id || el.tagName.toLowerCase();
  const now = () => Math.round(performance.now() * 10) / 10;
  // A lone half of a UTF-16 pair written as <d83d>: an answer of the DevTools protocol that holds one never comes
  // back (measured: no answer in 20 s), and Tauri's own channel refuses one.
  const LONE = /[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/g;
  const safe = (s) => (typeof s === "string" ? s.replace(LONE, (c) => `<${c.charCodeAt(0).toString(16)}>`) : s);

  for (const type of ["keydown", "keyup", "keypress"]) {
    addEventListener(type, (e) => S.log.push({ type, key: safe(e.key), code: e.code, repeat: e.repeat,
      ctrl: e.ctrlKey, alt: e.altKey, shift: e.shiftKey, meta: e.metaKey, trusted: e.isTrusted,
      target: desc(e.target), t: now() }), true);
  }
  for (const type of ["mousedown", "mouseup", "click", "contextmenu", "wheel"]) {
    addEventListener(type, (e) =>
      S.log.push({ type, target: desc(e.target), button: e.button, trusted: e.isTrusted, t: now() }), true);
  }
  addEventListener("focusin", (e) => S.log.push({ type: "focusin", target: desc(e.target),
    visible: e.target.matches(":focus-visible"), t: now() }), true);
  addEventListener("beforeinput", (e) =>
    S.log.push({ type: "beforeinput", input: e.inputType, data: safe(e.data), target: desc(e.target) }), true);

  // S2's small rule on top of :focus-visible (the candidate for G4b): the ring shows only while the keyboard is in
  // use in this window, as 1.7.17's focus frame decides it: a key turns it on (not a modifier alone, not a chord
  // with Ctrl, Alt or Win), any mouse press turns it off (GH-R02, R03, R05).
  const MODIFIERS = new Set(["Shift", "Control", "Alt", "Meta", "AltGraph", "CapsLock", "NumLock", "ScrollLock", "OS"]);
  addEventListener("keydown", (e) => {
    if (!MODIFIERS.has(e.key) && !e.ctrlKey && !e.altKey && !e.metaKey) document.documentElement.dataset.keys = "";
  }, true);
  addEventListener("pointerdown", () => { delete document.documentElement.dataset.keys; }, true);

  // The app's F1 rule: Help once per press of F1 alone, unless a control took the key first (bubble phase).
  addEventListener("keydown", (e) => {
    if (e.key === "F1" && !e.repeat && !e.ctrlKey && !e.altKey && !e.shiftKey && !e.metaKey && !e.defaultPrevented) {
      e.preventDefault();
      S.help++;
    }
  });
  // A hotkey box (Settings): it records every key, F1 too, and Help doesn't open (GH-F05).
  $("hotkey").addEventListener("keydown", (e) => {
    if (["Shift", "Control", "Alt", "Meta"].includes(e.key)) return;
    e.preventDefault();
    e.stopPropagation();
    S.hotkeys.push((e.ctrlKey ? "Ctrl+" : "") + (e.altKey ? "Alt+" : "") + (e.shiftKey ? "Shift+" : "") + e.key);
  });

  // Media features: their state now and how often each changed while the page ran.
  const QUERIES = { dark: "(prefers-color-scheme: dark)", reduce: "(prefers-reduced-motion: reduce)",
    forced: "(forced-colors: active)", more: "(prefers-contrast: more)" };
  const mqs = {};
  for (const [k, q] of Object.entries(QUERIES)) {
    mqs[k] = matchMedia(q);
    S.changes[k] = 0;
    mqs[k].addEventListener("change", () => S.changes[k]++);
  }
  S.media = () => {
    const out = {};
    for (const [k, m] of Object.entries(mqs)) out[k] = m.matches;
    const c = getComputedStyle($("colours"));
    out.page_background = getComputedStyle(document.body).backgroundColor;
    out.author_red_text = c.color;
    out.author_green_background = c.backgroundColor;
    out.transition = getComputedStyle($("anim")).transitionDuration;
    out.changes = { ...S.changes };
    return out;
  };
  // A media query's "change" event comes with the page's next frame, not when the setting changes: the state after
  // two frames (or 250 ms each when no frame comes).
  const frame = () => new Promise((done) => {
    let came = false;
    requestAnimationFrame(() => { came = true; done(); });
    setTimeout(() => { if (!came) done(); }, 250);
  });
  S.mediaSettled = async () => { await frame(); await frame(); return S.media(); };

  // The focus: which control has it, whether :focus-visible matches, and the ring as drawn.
  S.state = () => {
    const el = document.activeElement;
    const cs = getComputedStyle(el);
    const after = getComputedStyle(el, "::after");
    const keys = "keys" in document.documentElement.dataset;
    const drawn = cs.outlineStyle !== "none" || (after.content !== "none" && after.borderTopStyle !== "none");
    return { active: desc(el), visible: el.matches(":focus-visible"), focus: el.matches(":focus"), keys, ring: drawn,
      outline: `${cs.outlineStyle} ${cs.outlineWidth} ${cs.outlineColor}`, offset: cs.outlineOffset,
      shadow: cs.boxShadow,
      after: after.content === "none" ? null : { inset: `${after.top} ${after.right} ${after.bottom} ${after.left}`,
        border: `${after.borderTopWidth} ${after.borderTopColor}`, radius: after.borderTopLeftRadius },
      has_focus: document.hasFocus() };
  };
  // A picture's place around a control (its scrolling area, when it is in one), 16 and 12 px wider.
  S.around = (id) => {
    const r = ($(id).closest(".scroller") || $(id)).getBoundingClientRect();
    const x = Math.max(0, r.left - 16), y = Math.max(0, r.top - 12);
    return [x, y, r.right + 16 - x, r.bottom + 12 - y];
  };
  S.centre = (id) => {
    const r = $(id).getBoundingClientRect();
    return [r.left + r.width / 2, r.top + r.height / 2, devicePixelRatio];
  };
  S.take = () => S.log.splice(0);
  S.focus = (id, options) => { $(id).focus(options); return S.state(); };
  S.blur = () => { document.activeElement.blur(); return S.state(); };
  // 300 moves of the focus between two buttons, each with the ring's style worked out: the median cost.
  S.focusCost = () => {
    const a = $("b1"), b = $("b2"), times = [];
    for (let i = 0; i < 300; i++) {
      const t0 = performance.now();
      (i % 2 ? a : b).focus();
      getComputedStyle(document.activeElement).outlineStyle;
      times.push(performance.now() - t0);
    }
    times.sort((x, y) => x - y);
    return { median_ms: times[150], worst_ms: times[299] };
  };

  // Emoji in a name box: the box's own positions (UTF-16 code units) against code points (Python's len, Rust's
  // chars().count()).
  S.text = (id) => {
    const el = $(id);
    const v = el.value;
    return { value: safe(v), utf16: v.length, code_points: [...v].length, start: el.selectionStart,
      end: el.selectionEnd, lone_surrogate: safe(v) !== v,
      hex: [...v].map((c) => c.codePointAt(0).toString(16)).join(" ") };
  };
  S.setText = (id, value, at) => {
    const el = $(id);
    el.focus();
    el.value = value;
    if (at !== undefined) el.setSelectionRange(at, at);
    return S.text(id);
  };
  // A name recorded with other text: put in as an edit (select all, then insert), so Ctrl+Z gives the typed text
  // back, or set as the box's value.
  S.replaceAsEdit = (id, value) => {
    const el = $(id);
    el.focus();
    el.select();
    document.execCommand("insertText", false, value);
    return S.text(id);
  };
  S.replaceValue = (id, value) => { $(id).value = value; return S.text(id); };
  S.echo = (text) =>
    window.__TAURI__.core.invoke("echo", { text }).then((r) => ({ ok: r }), (e) => ({ refused: String(e) }));

  $("b1").focus(); // (as a window that gives its first control the focus when it opens)
  S.at_load = S.state();
  S.ready = true;
})();
