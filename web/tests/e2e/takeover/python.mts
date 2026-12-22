// 1.7.17's own readers and savers for the take-over's tests: rust\tools\check_back_compat.py, run with the project's
// .venv on a session whose app has ended. Where a PC has no .venv (or the tag python-final isn't there), the tests that
// need them say that they were skipped.

import { spawnSync } from "node:child_process";
import { existsSync, readFileSync, statSync } from "node:fs";
import { join, resolve } from "node:path";
import { RUST } from "../harness.mts";

const ROOT = resolve(RUST, "..");
const TAG = "python-final";

/** The project's .venv: here, else in the main folder that this git worktree belongs to. */
function venv(): string | undefined {
  const git = join(ROOT, ".git");
  const main = existsSync(git) && statSync(git).isFile() ? /^gitdir: (.*?)[\\/]\.git[\\/]worktrees[\\/]/.exec(readFileSync(git, "utf8"))?.[1] : undefined;
  return [ROOT, ...(main ? [main] : [])].map((top) => join(top, ".venv")).find((v) => existsSync(join(v, "Scripts", "python.exe")));
}
/** The .venv's Python: with a console, and without one (1.7.17 started from its folder). */
export const python = (window = false) => join(venv()!, "Scripts", window ? "pythonw.exe" : "python.exe");

/** Why 1.7.17's code can't run on this PC ("" when it can). */
export function missing(): string {
  if (!venv()) return "1.7.17's Python (.venv) isn't on this PC";
  const tag = spawnSync("git", ["-C", ROOT, "rev-parse", "--verify", "--quiet", `${TAG}^{commit}`], { windowsHide: true });
  return tag.status === 0 ? "" : `1.7.17's code (the git tag ${TAG}) isn't here`;
}

export interface Said {
  code: number | null;
  checks: { name: string; ok: boolean; detail: string }[];
  /** What it said besides its checks. */
  rest: string;
}

/** check_back_compat.py on a session. */
export function check(session: string, ...more: string[]): Said {
  const script = join(RUST, "tools", "check_back_compat.py");
  const done = spawnSync(python(), ["-X", "utf8", "-B", script, session, ...more], {
    encoding: "utf8",
    windowsHide: true,
    timeout: 120_000,
    env: { ...process.env, QT_QPA_PLATFORM: "offscreen" },
  });
  const said: Said = { code: done.status, checks: [], rest: done.stderr };
  for (const line of done.stdout.split(/\r?\n/)) {
    const [, ok, name, detail] = /^(ok {3}|FAIL )(.*?)(?: {2}\((.*)\))?$/.exec(line) ?? [];
    if (name) said.checks.push({ name, ok: ok.startsWith("ok"), detail: detail ?? "" });
    else said.rest += `${line}\n`;
  }
  return said;
}
