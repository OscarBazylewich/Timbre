// How long a timed check may take (testkit's TIME_FACTOR for the page's tests): AUTOEQSTUDIO_TIME_FACTOR times
// longer while other work slows the PC (the runner sets it when several builds share the PC). In Edge (the layout
// tests) the page can't read the process's variables: vite.config.ts writes the factor in as
// __AUTOEQSTUDIO_TIME_FACTOR__ there.

import { configure } from "@testing-library/svelte";

declare const __AUTOEQSTUDIO_TIME_FACTOR__: string | undefined;

/** AUTOEQSTUDIO_TIME_FACTOR, or 1; a value that isn't a number above 0 and up to 1000 is refused, as testkit's. */
export function timeFactor(): number {
  const raw =
    typeof __AUTOEQSTUDIO_TIME_FACTOR__ === "string"
      ? __AUTOEQSTUDIO_TIME_FACTOR__
      : (globalThis as { process?: { env?: Record<string, string | undefined> } }).process?.env
          ?.AUTOEQSTUDIO_TIME_FACTOR;
  if (raw === undefined || raw === "") return 1;
  const f = Number(raw);
  if (!Number.isFinite(f) || f <= 0 || f > 1000) throw new Error(`AUTOEQSTUDIO_TIME_FACTOR=${raw} is no time factor`);
  return f;
}

/** `ms` for a timed check, times the time factor. */
export function timeLimit(ms: number): number {
  return ms * timeFactor();
}

/** testing-library's waitFor and findBy… wait for 1 s times the time factor (both setups call it; expect.poll's limit is
 * in vite.config.ts). They end as soon as what they wait for is there. */
export function waitsTakeTheFactor(): void {
  configure({ asyncUtilTimeout: timeLimit(1_000) });
}
