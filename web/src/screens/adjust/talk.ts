// Between Adjust the target and Make an EQ. Only Make an EQ saves its settings (the automatic ones change them while
// you adjust): the window asks it for each change, and hears of the ones made there.

import { emit, listen } from "@tauri-apps/api/event";
import { connected } from "../../lib/api/call";

/** The target_adjust of the settings: "tilt", "bass_gain", "bass_freq" ... */
export type Values = Readonly<Record<string, number>>;

export type Asked =
  | { do: "set"; values: Values }
  /** the target as adjusted, saved with this name and in use */
  | { do: "save"; name: string }
  /** the last one saved goes, and all is as before it */
  | { do: "undo" };

export interface News {
  values?: Values;
  /** the file of the target saved */
  saved?: string;
  error?: string;
}

const [ASK, NEWS] = ["adjust-ask", "adjust-news"];

function hear<T>(name: string, fn: (payload: T) => void): () => void {
  const off = listen<T>(name, (e) => fn(e.payload));
  return () => void off.then((stop) => stop()).catch(() => {});
}
const tell = (name: string, payload: unknown): void => {
  if (connected()) emit(name, payload).catch(() => {});
};

export const ask = (what: Asked): void => tell(ASK, what);
export const onAsk = (fn: (what: Asked) => void): (() => void) => hear(ASK, fn);
export const tellNews = (news: News): void => tell(NEWS, news);
export const onNews = (fn: (news: News) => void): (() => void) => hear(NEWS, fn);
