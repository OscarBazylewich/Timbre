// Events (plan 2.9): from Rust to the page, and from one window's page to every window (tellAll).

import { emit, listen } from "@tauri-apps/api/event";
import { connected, wellFormed } from "./call";
import type { EventName, Payload } from "./maps";

/** A Tauri unlisten, which answers a promise: one that fails (the page going away) is no fault of ours. */
function quietly(stop: () => unknown): void {
  try {
    const done = stop();
    if (done instanceof Promise) done.catch(() => {});
  } catch {
    // (as above)
  }
}

/** `fn` with each payload of the event `name`, from now until the returned function is called. Outside the app
 * nothing comes. */
export function on<E extends EventName>(name: E, fn: (payload: Payload<E>) => void): () => void {
  let live = true;
  let stop: (() => unknown) | undefined;
  listen<Payload<E>>(name, (e) => {
    if (live) fn(e.payload);
  })
    .then((un) => {
      if (live) stop = un;
      else quietly(un);
    })
    .catch(() => {});
  return () => {
    if (!live) return;
    live = false;
    if (stop) quietly(stop);
  };
}

/** The event `name` to every window of the app (this one too). Outside the app it goes nowhere. */
export function tellAll<E extends EventName>(name: E, payload: Payload<E>): void {
  if (!connected()) return;
  emit(name, wellFormed(payload)).catch(() => {});
}
