// The session folders that e2e runs leave in TEMP when they can't remove their own (the test's Node process ended
// in the middle of a run, a start that failed): the next e2e run sends to the Recycle Bin those whose run has ended
// (build.mts, before the tests), by testkit's rules for its aeq-rust-tests-* folders (rust\testkit\src\session.rs):
// - only folders named aeq-e2e-* (the harness's, made by mkdtemp in TEMP);
// - never one whose run still has a process: the test's Node process holds owner.lock and the launcher (whose job
//   holds the test build and its web view) holds launcher.lock, each with no sharing, for as long as it runs; Windows
//   lets go of both when they end, however they end;
// - never one kept on purpose ("kept" in owner.txt: AUTOEQSTUDIO_KEEP_TEST_FOLDER=1), nor one whose owner.txt can't
//   be read now;
// - one with no owner.txt (a run being made, or one of a harness before the locks) once nobody has touched it for a
//   day.

import { spawnSync } from "node:child_process";
import {
  closeSync,
  constants,
  existsSync,
  openSync,
  readdirSync,
  readFileSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { join } from "node:path";

/** The start of every run's session folder's name (only folders named so are ever swept). */
export const PREFIX = "aeq-e2e-";
/** The word owner.txt holds for a folder kept on purpose. */
export const KEPT = "kept";
/** A session folder without owner.txt, untouched this long, is left over. */
export const NO_OWNER_AFTER_MS = 24 * 3600 * 1000;
/** The files a run's processes hold while they run: the test's (owner.lock) and the launcher's (launcher.lock). */
export const LOCKS = ["owner.lock", "launcher.lock"];

// (libuv's UV_FS_O_EXLOCK, Windows only and not in fs.constants: the file opened with no sharing, so no other open of
// it works while it is held, as testkit's owner.lock)
const EXLOCK = 0x10000000;

/** A file held open with no sharing (made when missing) until its descriptor is closed or this process ends. */
export function holdLock(path: string): number {
  return openSync(path, constants.O_CREAT | constants.O_RDWR | EXLOCK);
}

/** The run's owner.lock held, then owner.txt written ("<process> <start, s since 1970>", and "kept" for a folder kept
 * on purpose): the lock first, so a sweep that finds owner.txt finds its lock held. The lock's descriptor, closed
 * when the run ends. */
export function holdOwner(session: string, kept: boolean): number {
  const lock = holdLock(join(session, "owner.lock"));
  const started = Math.floor(performance.timeOrigin / 1000);
  writeFileSync(join(session, "owner.txt"), `${process.pid} ${started}${kept ? ` ${KEPT}` : ""}\n`);
  return lock;
}

/** Whether a file is held by a process that runs: Windows refuses to open it (a sharing violation). */
export function held(path: string): boolean {
  try {
    closeSync(openSync(path, "r"));
    return false;
  } catch (e) {
    return (e as { code?: string }).code === "EBUSY";
  }
}

/** The runs' folders in `folder` that no run needs any more, given to `recycle`: the folders it took. */
export function sweep(folder: string, recycle: (paths: string[]) => string[] = toRecycleBin): string[] {
  let names: string[];
  try {
    names = readdirSync(folder);
  } catch {
    return [];
  }
  const ended: string[] = [];
  for (const name of names) {
    if (!name.startsWith(PREFIX)) continue;
    const path = join(folder, name);
    let touched: number;
    try {
      const s = statSync(path);
      if (!s.isDirectory()) continue;
      touched = s.mtimeMs;
    } catch {
      continue;
    }
    if (LOCKS.some((l) => held(join(path, l)))) continue;
    const owner = join(path, "owner.txt");
    if (!existsSync(owner)) {
      if (Date.now() - touched < NO_OWNER_AFTER_MS) continue;
    } else {
      let text: string;
      try {
        text = readFileSync(owner, "utf8");
      } catch {
        continue;
      }
      if (text.split(/\s+/).filter(Boolean).slice(2).includes(KEPT)) continue;
    }
    ended.push(path);
  }
  return ended.length ? recycle(ended) : [];
}

/** Folders sent to the Recycle Bin by Windows' shell (SHFileOperation, undo allowed) with nothing shown: no progress,
 * no question, no error box (the owner's screen stays untouched; a folder the shell can't take stays where it is):
 * the ones gone after it. One PowerShell for all of them; the paths go in its environment, never in its command. */
export function toRecycleBin(paths: string[]): string[] {
  // (FO_DELETE 3; FOF_SILENT 0x4, FOF_NOCONFIRMATION 0x10, FOF_ALLOWUNDO 0x40, FOF_NOERRORUI 0x400: shellapi.h)
  const script = `
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class AeqRecycle {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
  struct Op {
    public IntPtr hwnd; public uint func; public string from; public string to; public ushort flags;
    public bool aborted; public IntPtr names; public string title;
  }
  [DllImport("shell32.dll", CharSet = CharSet.Unicode)] static extern int SHFileOperationW(ref Op op);
  public static int Recycle(string path) {
    var op = new Op { func = 3, from = path + "\\0\\0", flags = 0x454 };
    return SHFileOperationW(ref op);
  }
}
'@
foreach ($p in $env:AEQ_RECYCLE.Split([char]10)) { if ($p) { [void][AeqRecycle]::Recycle($p) } }
`;
  spawnSync("powershell.exe", ["-NoProfile", "-NonInteractive", "-Command", script], {
    env: { ...process.env, AEQ_RECYCLE: paths.join("\n") },
    stdio: "ignore",
    windowsHide: true,
  });
  return paths.filter((p) => !existsSync(p));
}
