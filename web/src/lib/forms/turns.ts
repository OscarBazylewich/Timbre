// Each box's questions to Rust, answered in the order they were asked (a box typed in fast asks again before the
// answer comes), and a way to wait until every box has its answers (the tests, a screen that saves).

const waiting = new Set<Promise<void>>();

/** A queue of jobs that run one after another; a job that fails gives its error to `failed`. */
export function turns(failed: (e: unknown) => void): (job: () => Promise<void>) => Promise<void> {
  let last: Promise<void> = Promise.resolve();
  return (job) => {
    const next = last.then(job).catch(failed);
    last = next;
    waiting.add(next);
    void next.finally(() => waiting.delete(next));
    return next;
  };
}

/** When every box has its answers. */
export async function settled(): Promise<void> {
  while (waiting.size) await Promise.all([...waiting]);
}
