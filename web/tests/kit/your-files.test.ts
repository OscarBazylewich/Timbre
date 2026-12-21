// The words of Your files (src\lib\forms\your-files.ts): "file" or "files" and "was" or "were" by the count, and
// "(2), (3) …" when a renamed copy got (3) or more (the owner's words). Ported from tests\ui\test_your_files_words.py:
// the three checks of the words, the folders stood in for (the boxes are W3's and W4's, the moves R15's). Its fourth
// check, the highest copy number a move gives, is a check of the move itself (R15).

import { expect, test } from "vitest";
import { files, moveWords, movedWords, offerWords, TITLE, useWords } from "../../src/lib/forms/your-files";

const ROOT = "C:\\Users\\Me\\Documents\\AutoEQ Studio";

/** The texts of the offer to move (Found …), of Change… (Move … to …?) and of the message after the move, for the
 * numbers of files (found, moved, renamed) and the highest copy number given. */
function texts(found: number, moved: number, renamed: number, highest: number) {
  const offer = offerWords(ROOT, found, ["C:\\old"]).join("\n");
  const change = moveWords(found, "D:\\Mine").join("\n");
  return { asked: [offer, change], infos: [movedWords(moved, renamed, ROOT, highest)] };
}

test(
  "your files: one file is “1 file” in Found …, in Move … to …? and in Moved …, and one renamed copy “was renamed " +
    "with (2)”",
  () => {
    const { asked, infos } = texts(1, 1, 1, 2);
    expect({
      found: asked[0].includes("Found 1 file from a previous version in:"),
      move: asked[1].startsWith("Move 1 file to D:\\Mine?"),
      infos,
      plural: [...asked, ...infos].join(" ").includes("file(s)"),
    }).toEqual({
      found: true,
      move: true,
      infos: [`Moved 1 file to ${ROOT}.\n\n1 had duplicate names and was renamed with (2) to keep both copies.`],
      plural: false,
    });
  },
);

test("your files: two files are “2 files”, and two renamed copies “were renamed with (2)”", () => {
  const { asked, infos } = texts(2, 2, 2, 2);
  expect({
    found: asked[0].includes("Found 2 files from a previous version in:"),
    move: asked[1].startsWith("Move 2 files to D:\\Mine?"),
    infos,
  }).toEqual({
    found: true,
    move: true,
    infos: [`Moved 2 files to ${ROOT}.\n\n2 had duplicate names and were renamed with (2) to keep both copies.`],
  });
});

test("your files: when a renamed copy got (3), the message says “renamed with (2), (3) …”", () => {
  expect(texts(3, 3, 2, 3).infos).toEqual([
    `Moved 3 files to ${ROOT}.\n\n2 had duplicate names and were renamed with (2), (3) … to keep both copies.`,
  ]);
});

test("your files: the boxes' title and their other words as 1.7.17 has them, and nothing renamed says nothing of copies", () => {
  expect({
    title: TITLE,
    offer: offerWords(ROOT, 4, ["C:\\a", "C:\\b"]),
    change: moveWords(1, "D:\\Mine"),
    use: useWords("D:\\Mine"),
    plain: movedWords(5, 0, ROOT),
    none: files(0),
  }).toEqual({
    title: "Your AutoEQ Studio files",
    offer: [
      "Your targets, measurements, and saved EQs are stored in:",
      `${ROOT}\n\nFound 4 files from a previous version in:\nC:\\a\nC:\\b\n\nMove them to the current folder? ` +
        "Existing files won't be overwritten.",
    ],
    change: ["Move 1 file to D:\\Mine?", "Existing files won't be overwritten. AutoEQ Studio will restart to apply the change."],
    use: "Use D:\\Mine for your files? AutoEQ Studio will restart to apply the change.",
    plain: `Moved 5 files to ${ROOT}.`,
    none: "0 files",
  });
});
