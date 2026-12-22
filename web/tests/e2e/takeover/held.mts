// What this app shows of its files, asked of its own commands, in the form in which rust\tools\check_back_compat.py
// says what 1.7.17 shows of the same files.

type Ask = <T>(command: string, args?: Record<string, unknown>) => Promise<T>;
interface State extends Record<string, unknown> {
  features: { mode: string; shown: string[]; defaults: boolean };
  apo: { linked: boolean };
  ui: Record<string, unknown>;
}

/** `listen`: the measurements whose EQs to compare are asked for. */
export async function shownBy(ask: Ask, listen: string[]): Promise<Record<string, unknown>> {
  const { rows } = await ask<{ rows: { key: string; name: string; eq: string }[] }>("sw_devices");
  const devices = [];
  for (const { key, name, eq } of rows) {
    const { card } = await ask<{ card: { profiles: { name: string }[] } }>("sw_devices", { key });
    devices.push({ key, shown: name, eq, profiles: card.profiles.map((p) => p.name) });
  }
  const profiles = await ask<{ name: string; eq: string; used_by: string; from_path: string }[]>("sw_profiles");
  const s = await ask<State>("app_state", { probe: false });
  const state = await ask<{ settings: unknown; inputs: Record<string, unknown> }>("eq_state");
  const { rigs, ...inputs } = state.inputs;
  const kept: Record<string, unknown> = {};
  for (const device of listen) kept[device] = (await ask<{ eqs: unknown }>("listen_list", { device })).eqs;
  const { mode, shown, defaults } = s.features;
  const of = (...keys: string[]) => Object.fromEntries(keys.map((k) => [k, s[k]]));
  return {
    devices,
    profiles: Object.fromEntries(profiles.map((p) => [p.name, [p.eq, p.used_by, p.from_path]])),
    settings: { ...of("notify", "offline", "hotkey", "onoff_hotkey", "onoff_matched", "profiles_matched"), ...s.ui },
    features: { mode, on: [...shown].sort(), defaults },
    linked: s.apo.linked,
    eq_settings: state.settings,
    inputs,
    rigs,
    history: (await ask<{ entries: unknown }>("hist_list")).entries,
    listen: kept,
  };
}
