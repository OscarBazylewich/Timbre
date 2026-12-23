// Every page test's start and end, for the page tests' setup (vite.config.ts's page project, setupFiles): Rust stood
// in for with no commands (a test gives its own with useKit or also), a command with no stand-in fails its test, and
// Windows' dialogs answered and recorded.

import { useKit } from "./kit";
import { waitsTakeTheFactor } from "./time";

waitsTakeTheFactor();
useKit();
