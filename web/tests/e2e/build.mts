// Builds what the e2e tests start, before them (npm run e2e): the page (web\dist, when a file of the page is newer
// than it), then the app with the page in it and the launcher (cargo builds only what changed). The build's output
// goes to this process's console; a failed build stops the e2e tests with its exit code. First, the session folders
// of earlier runs that ended without removing theirs go to the Recycle Bin (sweep.mts).

import { spawnSync } from "node:child_process";
import { existsSync, readdirSync, statSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { RUST, WEB } from "./harness.mts";
import { sweep } from "./sweep.mts";

/** The newest change of any file under these folders and files (ms). */
function newest(paths: string[]): number {
  let at = 0;
  for (const p of paths) {
    if (!existsSync(p)) continue;
    const s = statSync(p);
    if (s.isDirectory()) at = Math.max(at, newest(readdirSync(p).map((n) => join(p, n))));
    else at = Math.max(at, s.mtimeMs);
  }
  return at;
}

function run(what: string, command: string, args: string[], cwd: string): void {
  // (npm and cargo are found on PATH; npm is a .cmd, which only a shell starts)
  const done = spawnSync(command, args, { cwd, stdio: "inherit", shell: command === "npm", windowsHide: true });
  if (done.status !== 0) {
    console.error(`e2e: ${what} failed (exit code ${done.status ?? "none"})`);
    process.exit(done.status || 1);
  }
}

const swept = sweep(tmpdir());
if (swept.length) console.log(`e2e: earlier runs' folders sent to the Recycle Bin: ${swept.join(", ")}`);

const dist = join(WEB, "dist", "index.html");
const page = ["src", "index.html", "vite.config.ts", "svelte.config.js", "package.json"].map((p) => join(WEB, p));
if (!existsSync(dist) || newest(page) > statSync(dist).mtimeMs) {
  run("the page's build", "npm", ["run", "build"], WEB);
}
run(
  "the app's build",
  "cargo",
  ["build", "-p", "autoeq-studio", "--features", "custom-protocol", "--bin", "autoeq-studio", "--example", "e2e_launch"],
  RUST,
);
