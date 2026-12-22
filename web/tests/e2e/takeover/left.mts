// What AutoEQ Studio 1.7.17 leaves on a PC, for the take-over's tests: left-by-1.7.17.json, which 1.7.17's own savers
// made (rust\tools\record_takeover_fixtures.py says what is in it), put in a run's session folder as 1.7.17 left it.

import { existsSync, mkdirSync, readFileSync, readdirSync, utimesSync, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";
import { gunzipSync } from "node:zlib";
import { inside } from "../harness.mts";

interface LeftFile {
  path: string;
  text?: string;
  gz?: string;
  mtime?: number;
}
interface Eq {
  key?: string;
  name?: string;
  filters: { type?: string; freq: number; gain: number; q: number; enabled?: boolean }[];
}
/** What 1.7.17's own readers show of the files. */
export interface Holds {
  devices: { key: string; shown: string; profiles: string[]; active: string | null; off_level: { db: number; name: string } | null; cut: number }[];
  profiles: { name: string; filters: number; preamp: number; graphic: boolean; missing: boolean; source: string | null; used_by: string[] }[];
  linked: boolean;
  features: { mode: string; on: string[]; defaults: boolean };
  settings: Record<string, unknown>;
  eq_settings: Record<string, Record<string, unknown>>;
  inputs: { targets: string[]; active_target: string; measurements: { name: string; included: boolean }[]; device: string };
  rigs: Record<string, string>;
  history: ({ key: string; device: string; target: string; mode?: string; rms: number | null } & Eq)[];
  listen: Record<string, Eq[]>;
  list_only: string[];
  lists: Record<string, string[]>;
  directory: string[];
  estimate: string;
}
export interface Setup {
  files: LeftFile[];
  holds: Holds;
  devices: { guid: string; name: string; conn: string; connected: boolean }[];
  playing: string;
}
export interface Config {
  name: string;
  off: string[];
  was: string;
  added: string;
  taken: string;
}
const recorded = JSON.parse(
  readFileSync(join(dirname(fileURLToPath(import.meta.url)), "left-by-1.7.17.json"), "utf8"),
) as { version: string; now: number; full: Setup; older: Setup; configs: Config[] };
export const { version, full, older, configs } = recorded;

/** Files whose reader compares their time with now: the time they were recorded at is put to now. */
const DATED = ["list_only.json", "listen.json"];

/** Run.start's `place`: the setup's files in the session, and its playback devices beside the test build. */
export function place(setup: Setup): (session: string) => void {
  return (session) => {
    const slashed = (p: string) => JSON.stringify(p).slice(1, -1);
    const now = `${Math.floor(Date.now() / 1000)}.0`;
    for (const f of setup.files) {
      const at = join(session, f.path);
      if (!inside(at, session)) throw new Error(`${f.path} is outside the session`);
      let bytes: Buffer;
      if (f.gz !== undefined) bytes = gunzipSync(Buffer.from(f.gz, "base64"));
      else {
        let text = f
          .text!.replaceAll("{SESSION/}", () => slashed(session))
          .replaceAll("{session/}", () => slashed(session.toLowerCase()))
          .replaceAll("{SESSION}", () => session);
        if (DATED.some((name) => f.path.endsWith(`\\${name}`))) text = text.replaceAll(`${recorded.now}.0`, now);
        bytes = Buffer.from(text, "utf8");
      }
      mkdirSync(dirname(at), { recursive: true });
      writeFileSync(at, bytes);
      if (f.mtime !== undefined) utimesSync(at, f.mtime, f.mtime);
    }
    const devices = join(session, "program", "review-devices.json");
    mkdirSync(dirname(devices), { recursive: true });
    writeFileSync(devices, JSON.stringify({ devices: setup.devices, playing: setup.playing }));
  };
}

/** The app's own places in a session, where every file must stay as it is while it is only read. */
const PLACES = ["studio", "apo", "home\\Documents", "home\\Downloads"];
/** The web view's own folder, and the log, which every start writes in. */
const NOT_LOOKED_AT = ["WebView2", "app.log"];

function look(folder: string, session: string, out: Record<string, string>): void {
  for (const f of readdirSync(folder, { withFileTypes: true })) {
    const path = join(folder, f.name);
    if (NOT_LOOKED_AT.includes(f.name)) continue;
    if (f.isDirectory()) look(path, session, out);
    else {
      try {
        out[relative(session, path)] = readFileSync(path).toString("base64");
      } catch (e) {
        // (a save's temporary file, renamed since the folder was listed)
        if (!f.name.endsWith(".tmp") || existsSync(path)) throw e;
      }
    }
  }
}

/** Every file of the app's places with its bytes, by its path in the session. */
export function everyFile(session: string, places = PLACES): Record<string, string> {
  const out: Record<string, string> = {};
  for (const top of places) {
    if (!existsSync(join(session, top))) continue;
    look(join(session, top), session, out);
  }
  return out;
}

/** What differs between two of everyFile's answers: each file with how. */
export function changed(was: Record<string, string>, now: Record<string, string>): string[] {
  return [...new Set([...Object.keys(was), ...Object.keys(now)])]
    .filter((p) => was[p] !== now[p])
    .map((p) => `${p} ${was[p] === undefined ? "made" : now[p] === undefined ? "gone" : "changed"}`);
}
