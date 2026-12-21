// The words of Settings › Your files and of the move offer at Make an EQ's first opening (your_files.py): "file" or
// "files" and "was" or "were" chosen by the count, and "(2), (3) …" when a renamed copy got (3) or more (the owner's
// words: never "file(s)", nor "were renamed with (2)" for any count). The boxes, their buttons and the moves
// themselves are the screens' (W3, W4) and Rust's (R15).

/** Every box of this part has this title. */
export const TITLE = "Your AutoEQ Studio files";

/** "1 file", "2 files". */
export function files(n: number): string {
  return `${n} file${n === 1 ? "" : "s"}`;
}

/** The words after a move: `moved` files to `folder`, `renamed` of them renamed, `highest` the highest copy number a
 * renamed file got. */
export function movedWords(moved: number, renamed: number, folder: string, highest = 2): string {
  let words = `Moved ${files(moved)} to ${folder}.`;
  if (renamed) {
    const copies = highest <= 2 ? "(2)" : "(2), (3) …";
    words +=
      `\n\n${renamed} had duplicate names and ${renamed === 1 ? "was" : "were"} renamed with ${copies} ` +
      "to keep both copies.";
  }
  return words;
}

/** The move offer's words (its box's main line, then the rest): `count` files found in the older places `where`,
 * your files now in `folder`. */
export function offerWords(folder: string, count: number, where: readonly string[]): [string, string] {
  return [
    "Your targets, measurements, and saved EQs are stored in:",
    `${folder}\n\nFound ${files(count)} from a previous version in:\n${where.join("\n")}\n\n` +
      "Move them to the current folder? Existing files won't be overwritten.",
  ];
}

/** Settings › Your files › Change…'s question with `count` files to move to `folder` (its main line, then the rest). */
export function moveWords(count: number, folder: string): [string, string] {
  return [
    `Move ${files(count)} to ${folder}?`,
    "Existing files won't be overwritten. AutoEQ Studio will restart to apply the change.",
  ];
}

/** Its question when there is nothing to move. */
export function useWords(folder: string): string {
  return `Use ${folder} for your files? AutoEQ Studio will restart to apply the change.`;
}
