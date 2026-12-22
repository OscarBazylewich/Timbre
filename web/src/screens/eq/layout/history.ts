// The line under Measurement about EQs of it in History (eq_page_history.py's history_note, history_window.day_of).

export type HistoryEntry = Readonly<Record<string, unknown>>;

const DAY_MS = 24 * 60 * 60 * 1000;
const midnight = (d: Date): number => Date.UTC(d.getFullYear(), d.getMonth(), d.getDate());

/** The day of a time (seconds): "Monday" within the last week, else "3 December", with its year when not this one. */
export function dayOf(when: number, now: Date = new Date()): string {
  const day = new Date(when * 1000);
  if ((midnight(now) - midnight(day)) / DAY_MS < 7) return day.toLocaleDateString("en-GB", { weekday: "long" });
  const words = `${day.getDate()} ${day.toLocaleDateString("en-GB", { month: "long" })}`;
  return day.getFullYear() === now.getFullYear() ? words : `${words} ${day.getFullYear()}`;
}

/** "Previously EQ'd 2 times · Last: Monday", for the EQs of `device`; nothing with none. */
export function previously(history: readonly HistoryEntry[], device: string, now?: Date): string {
  const times = history.filter((e) => e.device === device).map((e) => Number(e.when) || 0);
  if (!times.length) return "";
  const count = times.length === 1 ? "once" : `${times.length} times`;
  return `Previously EQ'd ${count} · Last: ${dayOf(Math.max(...times), now)}`;
}
