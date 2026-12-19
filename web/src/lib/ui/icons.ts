// The symbols, drawn as demo J draws them (its <symbol> set: thin strokes in the colour of the words beside them),
// by the names the app gave Windows 11's symbols (icons.py's GLYPHS). The demos lack some that 1.7.17 shows, drawn
// here in the same hand after Windows' own: "info" (the ⓘ), "stop" (Listen's Stop), "wrench" (Repair: Set up),
// "openFile" (OpenFile), "picture" (Photo2: Find's Trace), "fit" (FitPage), "eyeOff" (Hide), the tracer's "pen",
// "eraser" and "move", and the title bar's "restoreDown".

export type Shape =
  | { t: "path"; d: string; w?: number }
  | { t: "circle"; cx: number; cy: number; r: number }
  | { t: "rect"; x: number; y: number; width: number; height: number; rx: number };

const p = (d: string, w?: number): Shape => ({ t: "path", d, w });
const c = (cx: number, cy: number, r: number): Shape => ({ t: "circle", cx, cy, r });
const r = (x: number, y: number, width: number, height: number, rx: number): Shape => ({
  t: "rect",
  x,
  y,
  width,
  height,
  rx,
});

const SHAPES = {
  eq: [p("M1.5 4h3M8.5 4h6M1.5 12h7M12.5 12h2"), c(6.5, 4, 1.8), c(10.5, 12, 1.8)],
  headphones: [p("M2.5 10.5V8a5.5 5.5 0 0 1 11 0v2.5"), r(2.5, 9.5, 3, 4.5, 1), r(10.5, 9.5, 3, 4.5, 1)],
  list: [p("M5.5 3.5h9M5.5 8h9M5.5 12.5h9M1.8 3.5h.6M1.8 8h.6M1.8 12.5h.6")],
  gear: [
    c(8, 8, 2.2),
    p(
      "M6.8 1.6h2.4l.4 1.8 1.3.7 1.7-.6 1.2 2.1-1.4 1.2v1.4l1.4 1.2-1.2 2.1-1.7-.6-1.3.7-.4 1.8H6.8l-.4-1.8-1.3-.7-1.7.6-1.2-2.1L3.6 8.7V7.3L2.2 6.1l1.2-2.1 1.7.6 1.3-.7z",
    ),
  ],
  bulb: [p("M6 12.5h4M6.5 14.5h3M5.8 10.8C4.5 9.9 3.5 8.6 3.5 6.8a4.5 4.5 0 0 1 9 0c0 1.8-1 3.1-2.3 4")],
  help: [c(8, 8, 6.5), p("M6.2 6.2a1.9 1.9 0 1 1 2.6 1.7c-.5.3-.8.6-.8 1.2v.4M8 11.6v.2")],
  info: [c(8, 8, 6.5), p("M8 7.3v4.2M8 4.8v.2")],
  search: [c(6.5, 6.5, 4.5), p("M10 10l4.5 4.5")],
  add: [p("M8 2v12M2 8h12")],
  adjust: [p("M1.5 4h2.5M7.5 4h7M1.5 8h7M12 8h2.5M1.5 12h3.5M8.5 12h6"), c(5.8, 4, 1.6), c(10.3, 8, 1.6), c(6.8, 12, 1.6)],
  history: [p("M2.3 5.5A6 6 0 1 1 2 8.5M2 2.5v3h3M8 5v3.3l2 1.4")],
  eye: [p("M1.5 8.5C3 5.5 5.3 4 8 4s5 1.5 6.5 4.5"), c(8, 9, 2.2)],
  play: [p("M4.5 2.5v11l9-5.5z")],
  pause: [p("M5.5 3.5v9M10.5 3.5v9")],
  stop: [r(4, 4, 8, 8, 1)],
  save: [p("M2.5 2.5h9l2 2v9h-11z"), p("M5 2.5v3.5h5V2.5M4.5 13.5V9h7v4.5")],
  copy: [r(5, 2, 8.5, 10, 1.5), p("M3 4.5v8.5a1.5 1.5 0 0 0 1.5 1.5H10")],
  folder: [p("M1.5 4a1 1 0 0 1 1-1h3.3l1.5 1.5h6.2a1 1 0 0 1 1 1v6.8a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1z"), p("M1.5 6.5h13")],
  pin: [p("M9.5 1.8l4.7 4.7-2 .6-2.6 2.6-.3 3-5.1-5.1 3-.3 2.6-2.6zM5.6 10.4l-4 4")],
  warn: [p("M8 1.8L1.2 14h13.6z"), p("M8 6.2v3.8M8 11.8v.2")],
  power: [p("M8 1.8v6M4.6 3.8a5.5 5.5 0 1 0 6.8 0")],
  rename: [
    p(
      "M10 3.5H3a1.5 1.5 0 0 0-1.5 1.5v6A1.5 1.5 0 0 0 3 12.5h7M13 3.5h.5a1 1 0 0 1 1 1v7a1 1 0 0 1-1 1H13M11.5 2v12M3.8 10.5L6 5l2.2 5.5M4.6 8.8h2.8",
    ),
  ],
  dismiss: [p("M3.5 3.5l9 9M12.5 3.5l-9 9")],
  refresh: [p("M13.5 8A5.5 5.5 0 1 1 11.6 3.8M12 1.5v2.8H9.2")],
  import: [p("M1.5 8h10M8 4.5L11.5 8 8 11.5M14.5 2.5v11")],
  export: [p("M1.5 2.5v11M4.5 8h10M11 4.5L14.5 8 11 11.5")],
  edit: [p("M11 2.3l2.7 2.7-8.2 8.2-3.4.7.7-3.4zM9.6 3.7l2.7 2.7")],
  delete: [p("M2 4h12M6 4V2.5h4V4M3.5 4l.8 9.5h7.4l.8-9.5M6.5 6.5v5M9.5 6.5v5")],
  sort: [p("M4.5 13.5v-11M2 5l2.5-2.5L7 5M11.5 2.5v11M9 11l2.5 2.5L14 11")],
  undo: [p("M4 6.5h6.5a3.5 3.5 0 0 1 0 7H8M6.5 3.5L3.5 6.5l3 3")],
  redo: [p("M12.5 6.5H6.8a3.3 3.3 0 0 0 0 6.6H9M12.5 6.5 9.8 3.8M12.5 6.5 9.8 9.2")],
  minimize: [p("M3 8h10")],
  maximize: [r(3, 3, 10, 10, 1)],
  more: [p("M3.5 8h.01M8 8h.01M12.5 8h.01", 2)],
  download: [p("M8 2.5v8M4.8 7.6 8 10.8l3.2-3.2M3 13.5h10")],
  external: [p("M6 4h6v6M12 4 4.5 11.5")],
  check: [p("M3 8.5l3.2 3.2L13 4.8")],
  zoomIn: [c(7, 7, 4.5), p("M10.4 10.4 14 14M5 7h4M7 5v4")],
  zoomOut: [c(7, 7, 4.5), p("M10.4 10.4 14 14M5 7h4")],
  chevDown: [p("M2.5 4.5L6 8l3.5-3.5")],
  chevRight: [p("M4.5 2.5L8 6l-3.5 3.5")],
  chevUp: [p("M2.5 7.5L6 4l3.5 3.5")],
  wrench: [p("M11.45 3A3.6 3.6 0 0 0 6.55 7.75L2.94 11.36a1.2 1.2 0 0 0 1.7 1.7L8.25 9.45A3.6 3.6 0 0 0 13 4.55l-1.79 1.79-1.55-1.55z")],
  openFile: [p("M8.5 14.5H4a1 1 0 0 1-1-1v-11a1 1 0 0 1 1-1h5.5l3.5 3.5v3"), p("M9.5 1.5V5H13"), p("M10 14.5l4.5-4.5M11 10h3.5v3.5")],
  picture: [r(1.5, 2.5, 13, 11, 1.5), p("M1.5 11l3.8-3.8 3.2 3.2 2.2-2.2 3.8 3.8"), c(10.8, 5.8, 1.3)],
  fit: [p("M1.5 5.5v-3a1 1 0 0 1 1-1h3M10.5 1.5h3a1 1 0 0 1 1 1v3M14.5 10.5v3a1 1 0 0 1-1 1h-3M5.5 14.5h-3a1 1 0 0 1-1-1v-3"), r(4.5, 4.5, 7, 7, 1)],
  eyeOff: [p("M1.5 8.5C3 5.5 5.3 4 8 4s5 1.5 6.5 4.5"), c(8, 9, 2.2), p("M2.5 2.5l11 11")],
  pen: [p("M11.6 1.9l2.5 2.5-7 7-3.2.7.7-3.2z"), p("M1.5 14.2c1.6-1.3 3.1-1.3 4.6 0s3 1.3 4.6 0")],
  eraser: [p("M9 2.5l4.5 4.5-6.5 6.5H4.2L2 11.3a1.2 1.2 0 0 1 0-1.7z"), p("M5.5 6l4.5 4.5M7 13.5h7")],
  move: [p("M8 1.5v13M1.5 8h13M6 3.5l2-2 2 2M6 12.5l2 2 2-2M3.5 6l-2 2 2 2M12.5 6l2 2-2 2")],
  restoreDown: [r(2.5, 5.5, 8, 8, 1), p("M5.5 5.5v-2a1 1 0 0 1 1-1h6a1 1 0 0 1 1 1v6a1 1 0 0 1-1 1h-2")],
} satisfies Record<string, Shape[]>;

type ShapeName = keyof typeof SHAPES;

/** Each name the app uses, and the demo's symbol it is drawn with. */
const NAMES = {
  eq: "eq",
  devices: "headphones",
  headphones: "headphones",
  profiles: "list",
  list: "list",
  settings: "gear",
  guide: "bulb",
  help: "help",
  info: "info",
  find: "search",
  add: "add",
  adjust: "adjust",
  history: "history",
  view: "eye",
  run: "play",
  play: "play",
  pause: "pause",
  stop: "stop",
  save: "save",
  copy: "copy",
  folder: "folder",
  change_folder: "folder",
  open: "openFile",
  backup: "export",
  restore: "import",
  tools: "wrench",
  trace: "picture",
  fit: "fit",
  hide: "eyeOff",
  pen: "pen",
  erase: "eraser",
  move: "move",
  pin: "pin",
  warning: "warn",
  power: "power",
  rename: "rename",
  remove: "dismiss",
  close: "dismiss",
  chrome_close: "dismiss",
  cancel: "dismiss",
  delete: "delete",
  refresh: "refresh",
  import: "import",
  export: "export",
  edit: "edit",
  sort: "sort",
  undo: "undo",
  redo: "redo",
  minimize: "minimize",
  maximize: "maximize",
  restore_down: "restoreDown",
  more: "more",
  download: "download",
  open_new: "external",
  check: "check",
  zoom_in: "zoomIn",
  zoom_out: "zoomOut",
  chevron_down: "chevDown",
  chevron_right: "chevRight",
  chevron_up: "chevUp",
} as const satisfies Record<string, ShapeName>;

export type IconName = keyof typeof NAMES;

/** The demos' chevrons are drawn on a 12 px grid, every other symbol on 16 px. */
export function viewBox(name: IconName): string {
  return name.startsWith("chevron_") ? "0 0 12 12" : "0 0 16 16";
}

export function shapes(name: IconName): readonly Shape[] {
  return SHAPES[NAMES[name]];
}

export const ICON_NAMES = Object.keys(NAMES) as IconName[];
