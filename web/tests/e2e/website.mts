// The wait for a picture from a website in the test build, with stand-ins for all that it reaches: the lists' copy in
// the session has one entry that the app can't download, its page goes to the stand-in browser (nothing goes online),
// and pictures come by the stand-in clipboard or the session's own Downloads folder.

import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { crc32, deflateSync } from "node:zlib";
import type { Page } from "playwright";
import { type Run, TIME_FACTOR } from "./harness.mts";

const SITE = "https://graph.hangout.audio/iem/5128/";
export const ENTRY = "Truthear Gate";
/** The entry as the tracer names it. */
export const ENTRY_NAME = `${ENTRY} (Hangout 5128)`;
/** The session's Downloads folder. */
export const downloads = (run: Run) => join(run.session, "home", "Downloads");

/** Run.start's `files`: the database's list as the app keeps it, made just now (an old one is downloaded again). */
export const LISTS = {
  "studio\\data\\eq\\cache\\databases.json": JSON.stringify({
    [SITE]: {
      time: Date.now() / 1000,
      v: 2,
      conf: null,
      items: [{ kind: "measurement", name: ENTRY, sub: "", tag: "Hangout 5128", ref: { file: "Gate" } }],
    },
  }),
};

/** A picture that is no graph, as a PNG file's bytes: `blue` makes each one another picture. */
export function png(blue: number, width = 320, height = 220): Buffer {
  const rows = Buffer.alloc((1 + width * 3) * height);
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      rows.set([(y * 255) / height, (x * 255) / width, blue], y * (1 + width * 3) + 1 + x * 3);
    }
  }
  const part = (name: string, data: Buffer) => {
    const body = Buffer.concat([Buffer.from(name, "latin1"), data]);
    const [length, sum] = [Buffer.alloc(4), Buffer.alloc(4)];
    length.writeUInt32BE(data.length);
    sum.writeUInt32BE(crc32(body));
    return Buffer.concat([length, body, sum]);
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(width, 0);
  head.writeUInt32BE(height, 4);
  // (8 bits a colour, red green blue)
  head.set([8, 2], 8);
  const mark = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  return Buffer.concat([mark, part("IHDR", head), part("IDAT", deflateSync(rows)), part("IEND", Buffer.alloc(0))]);
}

/** A program copies this picture on the stand-in clipboard. */
export async function copyPicture(run: Run, blue: number): Promise<void> {
  const path = join(run.session, "copied.png");
  writeFileSync(path, png(blue));
  await run.call("copy", { png: path });
}

export interface WaitNow {
  waiting: boolean;
  /** How many listen to the stand-in clipboard: the wait's watch, else none. */
  listens: number;
  /** The wait has listed the old files in Downloads (asked with `listed`). */
  listed: boolean;
}

export const waitNow = (run: Run, args: { look?: number; limit?: number; listed?: boolean } = {}) => run.call<WaitNow>("wait_now", args);

/** Use on the entry, from this window's page: wait_start's answer. */
export async function useEntry(run: Run, from: Page): Promise<unknown> {
  const [[id]] = await run.call<[string, string][]>("lists_kept", { url: SITE });
  return run.invoke(from, "wait_start", { args: { id } });
}

/** useEntry, and the wait's window, once it shows and takes the keys. */
export async function startWait(run: Run, from: Page): Promise<Page> {
  const answer = await useEntry(run, from);
  const page = await run.window("wait");
  const w = await run.until((x) => x.active === "wait" && x.windows.wait?.shown === true);
  if (w.active !== "wait") throw new Error(`the wait's window didn't show: ${JSON.stringify([answer, w.stack, w.active])}`);
  return page;
}

/** Waits until `ok` (asked every 10 ms, for up to 5 s): whether it came. */
export async function until(ok: () => Promise<boolean>): Promise<boolean> {
  const deadline = performance.now() + 5_000 * TIME_FACTOR;
  for (;;) {
    if (await ok()) return true;
    if (performance.now() > deadline) return false;
    await new Promise((r) => setTimeout(r, 10));
  }
}

/** Waits until no wait runs and nothing listens to the clipboard for it, and gives what is so (the last answer when it
 * never came). */
export async function stopped(run: Run): Promise<WaitNow> {
  let now = await waitNow(run);
  await until(async () => {
    now = await waitNow(run);
    return !now.waiting && now.listens === 0;
  });
  return now;
}
