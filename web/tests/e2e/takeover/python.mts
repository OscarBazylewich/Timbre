// 1.7.17's own readers and savers for the take-over's tests: check_back_compat.py, from the git tag python-tools, run
// with the project's .venv on a session whose app has ended. Where a PC has no .venv (or one of the tags isn't there),
// the tests that need them say that they were skipped.

import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { RUST } from "../harness.mts";

const ROOT = resolve(RUST, "..");
const TAG = "python-final";
/** The last commit with 1.7.17's folder and its scripts (rust\tools). */
const TOOLS_TAG = "python-tools";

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
  const asked = [TAG, TOOLS_TAG].map((tag) => {
    const git = spawnSync("git", ["-C", ROOT, "rev-parse", "--verify", "--quiet", `${tag}^{commit}`], { windowsHide: true });
    return { tag, ...git };
  });
  const fault = asked.find((a) => a.error)?.error;
  if (fault) return `git couldn't be started (${fault.message})`;
  const gone = asked.filter((a) => a.status !== 0).map((a) => a.tag);
  return gone.length ? `1.7.17's code (the git tag ${gone.join(" and ")}) isn't here` : "";
}

/** Where unpack() puts 1.7.17's start.py in a session. */
export const START = "1.7.17\\app\\start.py";
/** What a tag has of a folder, unpacked in `to`. */
function unpackTag(tag: string, folder: string, to: string): void {
  mkdirSync(to);
  const tar = join(to, "unpacked.tar");
  const git = spawnSync("git", ["-C", ROOT, "archive", "--format=tar", "-o", tar, tag, folder], { windowsHide: true, encoding: "utf8" });
  const script = "import sys, tarfile; tarfile.open(sys.argv[1]).extractall(sys.argv[2], filter='data')";
  const out = spawnSync(python(), ["-I", "-c", script, tar, to], { windowsHide: true, encoding: "utf8" });
  if (git.status !== 0 || out.status !== 0) throw new Error(`${tag} couldn't be unpacked: ${git.stderr}${out.stderr}`);
}
/** 1.7.17's app, as the tag python-final has it, in a session, marked as a test build. */
export function unpack(session: string): void {
  const to = join(session, "1.7.17");
  unpackTag(TAG, "app", to);
  writeFileSync(join(to, "app", "test-build.txt"), "The e2e tests' test build of 1.7.17\r\n");
}

export interface Said {
  code: number | null;
  checks: { name: string; ok: boolean; detail: string }[];
  /** What it said besides its checks. */
  rest: string;
}

/** check_back_compat.py on a session. */
export function check(session: string, ...more: string[]): Said {
  const scripts = join(session, "1.7.17-scripts");
  if (!existsSync(scripts)) unpackTag(TOOLS_TAG, "rust/tools", scripts);
  const script = join(scripts, "rust", "tools", "check_back_compat.py");
  const done = spawnSync(python(), ["-X", "utf8", "-B", script, session, ...more], {
    encoding: "utf8",
    windowsHide: true,
    timeout: 120_000,
    // (GIT_DIR: the script asks git for 1.7.17's files, and it isn't in this project's folder)
    env: { ...process.env, QT_QPA_PLATFORM: "offscreen", GIT_DIR: join(ROOT, ".git") },
  });
  const said: Said = { code: done.status, checks: [], rest: done.stderr };
  for (const line of done.stdout.split(/\r?\n/)) {
    // (s: a value may hold U+2028, a line's end to a pattern)
    const [, ok, name, detail] = /^(ok {3}|FAIL )(.*?)(?: {2}\((.*)\))?$/s.exec(line) ?? [];
    if (name) said.checks.push({ name, ok: ok.startsWith("ok"), detail: detail ?? "" });
    else said.rest += `${line}\n`;
  }
  return said;
}
