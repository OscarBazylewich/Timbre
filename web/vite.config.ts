import { defineConfig, type TestProjectInlineConfiguration } from "vitest/config";
import type { BrowserCommand } from "vitest/node";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { svelteTesting } from "@testing-library/svelte/vite";
import { playwright } from "@vitest/browser-playwright";

// The variables of the process that runs the tests (this file runs in Node; the page's types know no `process`).
const env = (globalThis as { process?: { env?: Record<string, string | undefined> } }).process?.env ?? {};

// The layout tests' own commands, run by Playwright beside the page: Windows' app mode and its contrast themes
// stood in for by the engine's media emulation (Windows' own settings are never changed).
const colorScheme: BrowserCommand<["light" | "dark"]> = async (ctx, scheme) => {
  await ctx.page.emulateMedia({ colorScheme: scheme });
};
const forcedColors: BrowserCommand<[boolean]> = async (ctx, on) => {
  await ctx.page.emulateMedia({ forcedColors: on ? "active" : "none" });
};
const reducedMotion: BrowserCommand<[boolean]> = async (ctx, on) => {
  await ctx.page.emulateMedia({ reducedMotion: on ? "reduce" : "no-preference" });
};
// (the pointer held down on an element, for what a control looks like while pressed, then let go)
const holdPointer: BrowserCommand<[string]> = async (ctx, selector) => {
  const box = await ctx.iframe.locator(selector).first().boundingBox();
  if (!box) throw new Error(`nothing shows at ${selector}`);
  await ctx.page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
  await ctx.page.mouse.down();
};
const releasePointer: BrowserCommand<[]> = async (ctx) => {
  await ctx.page.mouse.up();
};
// (the pointer off the page: nothing pointed at, as a test begins)
const pointerAway: BrowserCommand<[]> = async (ctx) => {
  await ctx.page.mouse.move(10000, 10000);
};
// (a picture of an element as Edge drew it, a PNG in base64: for what no style tells, as a slider's thumb)
const picture: BrowserCommand<[string]> = async (ctx, selector) => {
  return (await ctx.iframe.locator(selector).first().screenshot({ animations: "disabled" })).toString("base64");
};
// (one of the app's own variables of the run, AUTOEQSTUDIO_*, as Node has it: null for any other name)
const variable: BrowserCommand<[string]> = async (_ctx, name) => {
  return name.startsWith("AUTOEQSTUDIO_") ? (env[name] ?? null) : null;
};

/** Vitest's own limits for one test, 5 s and in a browser 15 s, times the runner's factor for a busy PC, as every other
 * limit of the tests. */
const busy = Number(env.AUTOEQSTUDIO_TIME_FACTOR) || 1;
const [testTimeout, inEdgeTimeout] = [5_000 * busy, 15_000 * busy];
/** expect.poll's own limit, 1 s, likewise (testing-library's waitFor: tests\kit\time.ts's waitsTakeTheFactor). */
const waits = { poll: { timeout: 1_000 * busy } };

/** The tests in Edge that measure how long something takes. */
const SPEED = "tests/layout/**/*-speed.test.ts";

/** The tests in Edge: how the page is laid out, and how fast it is. */
const inEdge = (name: string, include: string[], exclude: string[]): TestProjectInlineConfiguration => ({
  extends: true,
  // (Svelte's own build for the page is the engine's: testing-library's plugin would set the resolve
  // conditions to none here)
  plugins: [svelteTesting({ resolveBrowser: false })],
  // (the page in Edge can't read the process's variables: the timed checks get the time factor this way,
  // tests\kit\time.ts)
  define: { __AUTOEQSTUDIO_TIME_FACTOR__: JSON.stringify(env.AUTOEQSTUDIO_TIME_FACTOR ?? "") },
  // (bundled before the first test: found later, Vite reloads the test page and the whole run fails)
  optimizeDeps: {
    include: [
      "@tauri-apps/api/core",
      "@tauri-apps/api/event",
      "@tauri-apps/api/mocks",
      "@tauri-apps/plugin-dialog",
    ],
  },
  test: {
    name,
    testTimeout: inEdgeTimeout,
    expect: waits,
    // (the next free port when another run of these tests has theirs; server.strictPort above is for Tauri only)
    api: { strictPort: false },
    include,
    exclude,
    setupFiles: ["tests/layout/setup.ts"],
    browser: {
      enabled: true,
      headless: true,
      // (Edge, already on every Windows PC: Playwright downloads no browser of its own)
      provider: playwright({ launchOptions: { channel: "msedge" } }),
      instances: [{ browser: "chromium" }],
      viewport: { width: 1040, height: 760 },
      commands: {
        colorScheme,
        forcedColors,
        reducedMotion,
        holdPointer,
        releasePointer,
        pointerAway,
        picture,
        variable,
      },
      screenshotFailures: false,
    },
  },
});

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  // (Tauri's devUrl points here: rust\app\tauri.conf.json)
  server: { strictPort: true, port: 5199, host: "127.0.0.1" },
  build: { target: "es2022", outDir: "dist", emptyOutDir: true },
  test: {
    projects: [
      {
        extends: true,
        plugins: [svelteTesting()],
        // (these tests read the Rust tests' recorded data as text, outside web\: when such a file changes and Vitest's
        // cache still has the test that reads it, Vite refuses the file unless its folder is allowed here)
        server: { fs: { allow: [".."] } },
        test: {
          name: "page",
          testTimeout,
          expect: waits,
          environment: "jsdom",
          include: ["tests/**/*.test.ts"],
          exclude: ["tests/layout/**", "tests/e2e/**"],
          // (the kit in every file, also one that doesn't call useKit: a command with no stand-in fails its test)
          setupFiles: ["tests/kit/setup.ts"],
          // (the theme's sheets read as text by its tests: Vitest leaves CSS out by default)
          css: { include: [/src[\\/]theme[\\/].+\.css/] },
        },
      },
      inEdge("layout", ["tests/layout/**/*.test.ts"], [SPEED]),
      // (a part of its own: the runner starts it with nothing beside it)
      inEdge("speed", [SPEED], []),
    ],
  },
});
