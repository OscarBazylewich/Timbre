// Each layout test's page has the app's theme, as the app's own page has it (src\main.ts), and starts in light.
// Motion is reduced, as with Windows' Animation effects off: base.css then has no transitions, so a colour read
// after a change is the new one, not one halfway there.

import "../../src/theme/tokens.css";
import "../../src/theme/base.css";
import "../../src/theme/controls.css";
import "../../src/theme/focus.css";
import { beforeEach } from "vitest";
import { commands } from "vitest/browser";
import { waitsTakeTheFactor } from "../kit/time";

waitsTakeTheFactor();

beforeEach(async () => {
  await commands.colorScheme("light");
  await commands.forcedColors(false);
  await commands.reducedMotion(true);
  await commands.pointerAway();
  await document.fonts.ready;
});
