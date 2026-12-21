// The page tests' kit: Rust stood in for (an unmocked command fails the test), dialogs answered and recorded, the
// redraw counter, the names' check, and the time factor of timed checks.

export { also, called, cmdError } from "../../src/lib/api/mock";
export { conventionProblems } from "./conventions";
export { dialogs, type Asked } from "./dialogs";
export { kitEnd, kitStart, useKit } from "./kit";
export { redraws, type Redraws } from "./redraws";
export { timeFactor, timeLimit } from "./time";
