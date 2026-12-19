// How long a message stays: a window's message line and the main window's message bubble alike.

/** At least this long (ms); with Undo beside it, this long. */
export const SAID_MS = 6000;
export const UNDO_MS = 20000;
/** And as long as its words take to read: about this long a letter (30 words, about 12 s). */
export const READ_MS = 70;

/** How long a message stays (ms), or 0 for "until the next one". A time asked for only makes it longer: some
 * asked for 4 or 5 s, and a long message's 10 s was less than its words need. */
export function messageMs(text: string, ms?: number | null, undo?: boolean): number {
  if (ms === 0 || !text) return 0;
  return Math.max(ms ?? 0, undo ? UNDO_MS : SAID_MS, READ_MS * [...text].length);
}
