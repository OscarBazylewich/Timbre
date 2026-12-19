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
  for (const type of ["pointerdown", "mousedown", "mouseup", "click", "contextmenu", "wheel"]) {
    addEventListener(type, (e) => S.log.push({ type, target: desc(e.target), button: e.button, trusted: e.isTrusted,
      at: [Math.round(e.clientX), Math.round(e.clientY)], t: now() }), true);
  }
  addEventListener("focusin", (e) => S.log.push({ type: "focusin", target: desc(e.target),
    visible: e.target.matches(":focus-visible"), t: now() }), true);
  addEventListener("beforeinput", (e) =>
    S.log.push({ type: "beforeinput", input: e.inputType, data: safe(e.data), target: desc(e.target) }), true);

  // S2's small rule on top of :focus-visible (the candidate for G4b): the ring shows only while the keyboard is in
  // use in this window, as 1.7.17's focus frame decides it: a key turns it on (not a modifier alone, not a chord
  // with Ctrl, Alt or Win), any mouse press turns it off (GH-R02, R03, R05), in every window of the program (1.7.17
  // forgets the keys of all its windows at a press in any of them): the page tells the others through a Tauri event,
  // and Rust tells them all of a press on the title bar's drag region (the page never gets the right button there,
  // and the left one only after Windows' move).
  const MODIFIERS = new Set(["Shift", "Control", "Alt", "Meta", "AltGraph", "CapsLock", "NumLock", "ScrollLock", "OS"]);
  const PRESSED = "s2-pointer-pressed";
  const events = window.__TAURI__ && window.__TAURI__.event;
  S.label = window.__TAURI_INTERNALS__?.metadata?.currentWindow?.label ?? "?";
  S.tell = true; // (off: the measurement without the telling)
  S.told = [];
  addEventListener("keydown", (e) => {
    if (!MODIFIERS.has(e.key) && !e.ctrlKey && !e.altKey && !e.metaKey) document.documentElement.dataset.keys = "";
  }, true);
  // (a time all the pages share, in ms: how long the telling took)
  const clock = () => performance.timeOrigin + performance.now();
  addEventListener("pointerdown", () => {
    delete document.documentElement.dataset.keys;
    if (S.tell && events) events.emit(PRESSED, { from: S.label, at: clock() });
  }, true);
  if (events) {
    events.listen(PRESSED, (e) => {
      const p = e.payload || {};
      S.told.push({ from: p.from, ms: p.at ? Math.round((clock() - p.at) * 10) / 10 : null });
      delete document.documentElement.dataset.keys;
    });
  }
  // A press on the title bar's drag region keeps the focus where it is, as on Windows' own title bar (WebView2 hands
  // the left press to the page after Windows' move, and the focus then went to the page's body: measured).
  S.keepFocus = true; // (off: the measurement without it)
  $("topbar").addEventListener("mousedown", (e) => {
    if (S.keepFocus && !e.target.closest("button, nav")) e.preventDefault();
  });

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

  // A button's menu in the page (as the demos' menus): opened by a click, Space or Enter, it takes the focus; the
  // arrows move in it, Esc gives the focus back to its button, a press outside closes it; its first item moves the
  // focus as the app does (to Help), as the item of 1.7.17's test_focus_frame.py does.
  const menu = $("menu"), menuButton = $("menu-btn");
  const items = () => [...menu.querySelectorAll("[role=menuitem]")];
  const closeMenu = (back) => {
    menu.hidden = true;
    if (back) menuButton.focus();
  };
  menuButton.addEventListener("click", () => {
    if (!menu.hidden) return closeMenu(true);
    menu.hidden = false;
    menu.focus();
  });
  menu.addEventListener("keydown", (e) => {
    const all = items(), i = all.indexOf(document.activeElement);
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      // (from the menu itself, i is -1: Down goes to the first item, Up to the last)
      all[e.key === "ArrowDown" ? (i + 1) % all.length : i <= 0 ? all.length - 1 : i - 1].focus();
      e.preventDefault();
    } else if (e.key === "Escape") {
      closeMenu(true);
      e.preventDefault();
    }
  });
  $("item1").addEventListener("click", () => {
    closeMenu(false);
    $("tb-help").focus();
  });
  $("item2").addEventListener("click", () => closeMenu(true));
  addEventListener("pointerdown", (e) => {
    if (!menu.hidden && !menu.contains(e.target) && e.target !== menuButton) closeMenu(false);
  }, true);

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

  // Where the ring shows, read from a picture of the page (the DevTools protocol's screenshot, PNG in base64) taken
  // of `clip` (CSS px): on each side of the control, at its middle, the picture's pixels from its edge to 4 px out.
  // The side has the ring's line when one of them is the ring's colour (Chromium draws the line as whole device
  // pixels of that colour: DECISION.md).
  S.clip = (id) => {
    const r = $(id).getBoundingClientRect();
    const x = Math.max(0, Math.floor(r.left) - 8), y = Math.max(0, Math.floor(r.top) - 8);
    return { x, y, width: Math.ceil(r.right) + 8 - x, height: Math.ceil(r.bottom) + 8 - y, scale: 1 };
  };
  S.ringSides = async (png, clip, id) => {
    const el = $(id), r = el.getBoundingClientRect();
    const bytes = Uint8Array.from(atob(png), (c) => c.charCodeAt(0));
    const picture = await createImageBitmap(new Blob([bytes], { type: "image/png" }));
    const canvas = new OffscreenCanvas(picture.width, picture.height);
    const g = canvas.getContext("2d", { willReadFrequently: true });
    g.drawImage(picture, 0, 0);
    const k = picture.width / clip.width; // (the picture's pixels per CSS px)
    const data = g.getImageData(0, 0, picture.width, picture.height).data;
    const at = (x, y) => {
      const px = Math.floor((x - clip.x) * k), py = Math.floor((y - clip.y) * k);
      if (px < 0 || py < 0 || px >= picture.width || py >= picture.height) return null;
      const i = (py * picture.width + px) * 4;
      return `rgb(${data[i]}, ${data[i + 1]}, ${data[i + 2]})`;
    };
    const ring = getComputedStyle(el).outlineColor;
    const out = [...Array(Math.ceil(4 * k)).keys()].map((n) => (n + 0.5) / k);
    const cx = r.left + r.width / 2, cy = r.top + r.height / 2;
    const side = (points) => {
      const colours = [...new Set(points.map(([x, y]) => at(x, y)))];
      return { line: colours.includes(ring), colours };
    };
    const sides = { ring, pixels_per_px: k,
      left: side(out.map((d) => [r.left - d, cy])), top: side(out.map((d) => [cx, r.top - d])),
      right: side(out.map((d) => [r.right + d, cy])), bottom: side(out.map((d) => [cx, r.bottom + d])) };
    // In a scrolling area: the colours of the view's two outermost device pixels on its left and top, in line with
    // the control's middle (1.7.17's check reads the line there: "its frame's line at the view's edge")
    const area = el.closest(".scroller");
    if (area) {
      const v = area.getBoundingClientRect(), edge = [0.5 / k, 1.5 / k];
      sides.view_edge = { left: edge.map((d) => at(v.left + d, cy)), top: edge.map((d) => at(cx, v.top + d)) };
    }
    return sides;
  };
  S.rect = (id) => {
    const r = $(id).getBoundingClientRect();
    return [r.left, r.top, r.right, r.bottom].map((v) => Math.round(v * 100) / 100);
  };
  // The controls that show the ring now (none is left behind on a control that hid or went).
  S.ringed = () => [...document.querySelectorAll(":focus-visible")].map(desc);
  // A button of the first row made for the steps that hide it, move it and take it away.
  S.temp = () => {
    const b = document.createElement("button");
    b.id = "temp";
    b.textContent = "Temp";
    S.tempClicks = 0;
    b.addEventListener("click", () => S.tempClicks++);
    $("pill").after(b);
    return S.focus("temp");
  };
  // The control hidden or shown, then taken away; each answered after the page's next frame, with the controls that
  // show the ring then.
  S.setShown = async (id, shown) => {
    $(id).style.display = shown ? "" : "none";
    await frame();
    return { ...S.state(), ringed: S.ringed() };
  };
  S.removeTemp = async () => {
    $("temp").remove();
    await frame();
    return { ...S.state(), ringed: S.ringed() };
  };
  // A gap of `px` put before the control (0: taken out again); its place after that.
  S.spacer = (id, px) => {
    const s = document.getElementById("spacer") || Object.assign(document.createElement("span"), { id: "spacer" });
    s.style.cssText = `display: inline-block; width: ${px}px`;
    if (px) $(id).before(s);
    else s.remove();
    return S.rect(id);
  };
  S.scrollEnds = {};
  for (const id of ["scroller", "roomy"]) {
    $(id).addEventListener("scrollend", () => { S.scrollEnds[id] = (S.scrollEnds[id] || 0) + 1; });
  }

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
