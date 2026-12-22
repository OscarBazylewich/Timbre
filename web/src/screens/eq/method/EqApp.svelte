<!-- Your EQ app: what the EQ is for, which sets the filters' limits and the file type that is saved. -->
<script lang="ts">
  import { call } from "../../../lib/api";
  import { helpOf } from "../../../lib/help";
  import { InfoMark, LongSelect } from "../../../lib/ui";
  import { words, type MakeEq } from "../layout/eq.svelte";
  import { appChoices, appOf, chosen } from "./apps";
  import { appNote } from "./words";

  let { eq }: { eq: MakeEq } = $props();

  const app = $derived(eq.state.eq_apps.find((a) => a.key === eq.guided?.app) ?? appOf(eq.state, eq.settings));

  async function choose(key: string): Promise<void> {
    const next = eq.state.eq_apps.find((a) => a.key === key);
    if (!next) return;
    const { changes, said } = chosen(eq.state, eq.settings, next);
    eq.set(changes);
    if (said) eq.say(said);
    // (the values that Settings › Features put aside of the app before are not this one's)
    await call("features_set", { app_chosen: true, settings: eq.settings }).catch((e: unknown) => eq.say(words(e)));
  }

  function open(url: string): void {
    call("open_url", { url }).catch((e: unknown) => eq.say(words(e), { ms: 6000 }));
  }
</script>

<div class="field">
  <span class="label"
    >Your EQ app<InfoMark words={appNote(app)} name="Your EQ app" links={open} data-guide="eq-app-about" /></span
  >
  <LongSelect
    choices={appChoices(eq.state.eq_apps)}
    value={app?.key ?? null}
    name="Your EQ app"
    tooltip={helpOf("eq_app").line}
    placeholder="Select your EQ app"
    onchoose={(key) => void choose(key)}
    data-guide="eq-app"
    data-help="eq_app"
  />
</div>
