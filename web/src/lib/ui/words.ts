// Words a control shows: plain text, or text with links in it (a "do this first" bubble's, an ⓘ's). Never HTML:
// names from Windows, files and websites ("<img src=\\server\x>") show as their characters (SH-MS-04, TR-807).

/** A link in words: its text, and the key its handler gets. */
export interface Link {
  link: string;
  text: string;
}

export type Words = string | readonly (string | Link)[];

/** The words as plain text (a link as its text): what a screen reader reads. */
export function plainText(words: Words | null | undefined): string {
  if (words == null) return "";
  if (typeof words === "string") return words;
  return words.map((w) => (typeof w === "string" ? w : w.text)).join("");
}

/** The parts of words to draw: text pieces and links. */
export function parts(words: Words | null | undefined): (string | Link)[] {
  if (words == null || words === "") return [];
  return typeof words === "string" ? [words] : [...words];
}

/** A control's name for a screen reader from its tooltip or placeholder (the app gave none): the first line, without
 * the end's period or "…" ("Delete from the app.", "Search the help…"), as the Python app's theme named them. */
export function readerName(words: string | null | undefined): string {
  return (words ?? "").split("\n")[0].replace(/[….\s]+$/u, "");
}
