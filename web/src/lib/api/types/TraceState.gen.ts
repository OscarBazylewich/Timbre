// Made from Rust's types by `cargo run -p studio --example write_types` (rust\studio): don't edit.
import type { TraceAxes } from "./TraceAxes.gen";
import type { TraceCurve } from "./TraceCurve.gen";
import type { TraceLines } from "./TraceLines.gen";
import type { TraceSave } from "./TraceSave.gen";
import type { TraceTags } from "./TraceTags.gen";
import type { TraceValues } from "./TraceValues.gen";

/**
 * The tracer's window as it is now.
 */
export type TraceState = { 
/**
 * Rises with each change: an answer with a smaller number than the one shown is late.
 */
rev: number, 
/**
 * The picture in sight (trace_picture's argument): another number is another picture; 0: none.
 */
picture: number, 
/**
 * The picture's name; "Image" for a pasted or dropped one, "No image" with none.
 */
name: string, width: number, height: number, 
/**
 * "load": a picture opens; "read": the automatic read runs. The picture, the side and Guide then take no input.
 */
busy: "" | "load" | "read", 
/**
 * The axis labels are being read (Read labels is off).
 */
reading_labels: boolean, 
/**
 * The message line under the side: a step's message, a wait's words, or nothing. "\n" starts a new line.
 */
status: string, 
/**
 * 1 Axes, 2 Trace or 3 Save: 0, 1 or 2.
 */
tab: 0 | 1 | 2, tool: "trace" | "draw" | "erase" | "pan", 
/**
 * The red lines (y1 top, y2 bottom) and the blue ones (x1 left, x2 right).
 */
lines: TraceLines, 
/**
 * Pixels to Hz and dB; null while a line's value is missing.
 */
axes: TraceAxes | null, 
/**
 * The axis labels the app read (the green boxes): left, top, right, bottom in the picture's pixels.
 */
labels: [number, number, number, number][], curves: Array<TraceCurve>, 
/**
 * The selected curve.
 */
cur: number, 
/**
 * The number of the points below; send it as `have` with the next command.
 */
traces_rev: number, 
/**
 * Each curve's row at each column of the picture (null: not traced there); null when `have` is this number.
 */
traces: (number | null)[][] | null, values: TraceValues, tags: TraceTags, 
/**
 * Revert to defaults is on: some value is the user's.
 */
revert: boolean, 
/**
 * 1 Axes' note.
 */
axis_note: string, 
/**
 * 2 Trace's note beside Add a curve.
 */
curves_note: string, undo: boolean, redo: boolean, 
/**
 * The selected curve has points: Smooth and Clear are on, and "Traced color" shows its colour.
 */
traced: boolean, save: TraceSave, 
/**
 * Where the dialog of Open image starts: your user folder.
 */
home: string, 
/**
 * The app's log, which the page names where the Guide can't open.
 */
log: string, };
