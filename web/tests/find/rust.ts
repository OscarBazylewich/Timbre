// A Rust source's text, for the tests that hold the stand-ins' words to Rust's. Read from the disk, not imported with
// "?raw": Vite gives a file outside web to a test only when it reads that test anew ("Denied ID"), so with the test
// kept from its last run, an edit of the Rust file made it fail.

import { vi } from "vitest";

// (the page's types know no Node)
const { readFileSync } = await vi.importActual<{ readFileSync(path: string, as: "utf-8"): string }>("node:fs");

// (apart from its use: Vite takes a `new URL` with import.meta.url in it as a file of the page)
const here = import.meta.url;

/** `path` from rust, with slashes. */
export function rustSource(path: string): string {
  const { pathname } = new URL(`../../../rust/${path}`, here);
  return readFileSync(decodeURIComponent(pathname).replace(/^\//, ""), "utf-8");
}
