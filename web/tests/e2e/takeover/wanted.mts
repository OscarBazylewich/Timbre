// What every file of the app must hold once the screens changed something in it: what 1.7.17 left, with each change
// named by the test that made it. It is worked out from 1.7.17's files and the test's own steps, not from what the new
// app wrote, so rust\tools\check_back_compat.py finds a value that changed on its own (a filter's gain, a folder, a key
// that this app doesn't know). Only what the app makes up itself is taken from it: new ids, an EQ that it calculated
// (as it shows it), and the times, which must be of this test.

import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { isDeepStrictEqual } from "node:util";

type Files = Record<string, string>;
/** A JSON file's value, to be changed as the screens changed it. */
type Json = ReturnType<typeof JSON.parse>;

/** The .json files compared by their values; every other file is compared by its bytes. */
const VALUES = /\\(settings|history|listen|sources|databases|squigsites|list_only|timing)\.json$/;
/** Files that 1.7.17 makes anew itself from the others, in check_back_compat.py: This PC's search, switcher.txt. */
const MADE_ANEW = /\\(library\.json|switcher\.txt)$/;

/** (Python writes a number that is none as NaN, which JSON doesn't know: here it is the word) */
const parsed = (base64: string): Json =>
  JSON.parse(Buffer.from(base64, "base64").toString("utf8").replace(/(?<=[[:,] ?)NaN\b/g, '"NaN"'));
/** The path that ends so; "settings.json" is the app's own, not Make an EQ's (eq\settings.json). */
function pathOf(files: object, end: string): string {
  const [path, ...more] = Object.keys(files).filter((p) => p.endsWith(`\\${end}`) && (end !== "settings.json" || !p.endsWith("\\eq\\settings.json")));
  if (!path || more.length) throw new Error(`${end}: ${path ? "more than one file" : "no file"} of the app's`);
  return path;
}

export class Wanted {
  private readonly values: Record<string, Json> = {};
  private readonly bytes: Files = {};
  private readonly now: Files;
  private readonly since: number;

  /** `was`: every file as 1.7.17 left it (base64, by path); `now`: the same places now; `since`: when the test began to
   * change something (ms). */
  constructor(was: Files, now: Files, since: number) {
    this.now = now;
    this.since = since;
    for (const [path, raw] of Object.entries(was)) {
      if (VALUES.test(path)) this.values[path] = parsed(raw);
      else if (!MADE_ANEW.test(path)) this.bytes[path] = raw;
    }
  }

  /** A JSON file's value as 1.7.17 left it, by its path's end: what the test changes in it is what is wanted. */
  json = (end: string): Json => this.values[pathOf(this.values, end)];
  /** The same file as it is now: for what the app made up. */
  jsonNow = (end: string): Json => parsed(this.now[pathOf(this.now, end)]);

  /** A file of bytes that is made or changed, or (no content) gone. */
  file(path: string, content?: string | Buffer): void {
    if (content === undefined) delete this.bytes[path];
    else this.bytes[path] = Buffer.from(content as string).toString("base64");
  }
  /** What 1.7.17 left in a file of bytes, and what is in one now. */
  left = (path: string) => Buffer.from(this.bytes[path], "base64");
  written = (path: string) => Buffer.from(this.now[path] ?? "", "base64");

  /** A time that the app wrote, when it is one of this test's: seconds, or "2026-12-22 13:16". */
  time(t: unknown): unknown {
    const [now, minute] = [Date.now(), 60_000];
    let within: boolean;
    if (typeof t === "number") within = t * 1000 >= this.since && t * 1000 <= now;
    else {
      // (local time, to the minute. Node's list of time zones can be older than Windows', so it may read it some whole
      // quarters of an hour away)
      const quarter = 15 * minute;
      const ago = (now - new Date(String(t).replace(" ", "T")).getTime()) % quarter;
      within = (ago + quarter) % quarter < now - this.since + minute;
    }
    return within ? t : "a time of this test";
  }

  /** The id that the app gave to a new profile, by the profile's name. */
  newProfile(name: string): string {
    const { profiles } = this.jsonNow("settings.json");
    const had = this.json("settings.json").profiles;
    return Object.keys(profiles).find((i) => /^[0-9a-f]{10}$/.test(i) && !(i in had) && profiles[i].name === name) ?? `the id of “${name}”`;
  }
  /** The id of a profile of 1.7.17's, by its name. */
  profile(name: string): string {
    const { profiles } = this.json("settings.json");
    return Object.keys(profiles).find((i) => profiles[i].name === name)!;
  }

  /** An EQ calculated for `device`, saved, and added to the EQs to compare: `held` is what the app shows. */
  calculated(held: Record<string, unknown>, device: string): Json {
    const history = this.json("history.json");
    const entry = (held.history as Json[]).find((e) => !history.some((h: Json) => h.key === e.key));
    history.push({ ...entry, device, when: this.time(entry?.when), saved: true });
    const listen = this.json("listen.json")[device];
    const eq = (held.listen as Record<string, Json[]>)[device].at(-1);
    const bare = (f: Json) => [f.type, f.freq, f.gain, f.q];
    // (the EQ to compare is the EQ calculated)
    const same = isDeepStrictEqual(eq.filters.map(bare), entry?.filters.map(bare));
    listen.eqs.push({ ...eq, added: this.time(eq.added), filters: same ? eq.filters : entry?.filters });
    listen.used = this.time(this.jsonNow("listen.json")[device].used);
    return entry;
  }

  /** wanted.json in the session, for check_back_compat.py. */
  write(session: string): void {
    writeFileSync(join(session, "wanted.json"), JSON.stringify({ values: this.values, bytes: this.bytes }));
  }
}
