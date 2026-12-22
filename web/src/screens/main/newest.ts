// A value Rust is told as it changes, one call at a time and the newest last: Rust runs commands asked at once in any
// order, so an older value could end up as the one that stays.

import { saving } from "./settings/saves";

/** What to call with each new value. `send` answers when Rust has it, and says itself what went wrong. */
export function newestLast<T>(send: (value: T) => Promise<unknown>, was: T): (value: T) => void {
  let [wanted, sent, busy] = [was, was, false];
  const run = async () => {
    busy = true;
    while (sent !== wanted) {
      sent = wanted;
      await send(sent);
    }
    busy = false;
  };
  return (value) => {
    wanted = value;
    if (!busy) saving(run());
  };
}
