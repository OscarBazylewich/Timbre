// Tabs and segments: one tab in the Tab order (the chosen one), the arrows move between them and choose.

export interface TabItem<V> {
  value: V;
  text: string;
  /** a count after the words ("All 13"; "…" while counting) */
  count?: string | number;
  tip?: string;
  disabled?: boolean;
}

/** The tab ← → (or ↑ ↓), Home or End go to, from `at`; the same tab for any other key. Disabled tabs are skipped. */
export function tabFromKey<V>(key: string, items: readonly TabItem<V>[], at: number): number {
  const n = items.length;
  const step = key === "ArrowRight" || key === "ArrowDown" ? 1 : key === "ArrowLeft" || key === "ArrowUp" ? -1 : 0;
  const start = key === "Home" ? -1 : key === "End" ? n : at;
  const dir = key === "Home" ? 1 : key === "End" ? -1 : step;
  if (!dir) return at;
  for (let k = 1; k <= n; k++) {
    const i = (((start + dir * k) % n) + n) % n;
    if (!items[i].disabled) return i;
  }
  return at;
}
