<!-- Make an EQ's Guide in the page (slots.ts): the Guide button starts the steps of steps\eq\start.ts. Their code and
     the Guide's own are loaded at the first start. -->
<script lang="ts">
  import { onMount, untrack } from "svelte";
  import type { MakeEq } from "../../screens/eq/layout/eq.svelte";
  import { fault } from "../api/faults";
  import type { Guide } from "./index";

  type Start = (eq: MakeEq) => Guide;
  const built = import.meta.glob("./steps/eq/start.ts", { import: "default" }) as Record<string, () => Promise<Start>>;

  let { eq, from = Object.values(built)[0] }: { eq: MakeEq; from?: () => Promise<Start> } = $props();

  onMount(() => {
    const load = untrack(() => from);
    if (!load) return;
    let guide: Guide | null = null;
    let loading = false;
    let live = true;
    // (before the page's state is kept: the tab that a step shows isn't yours)
    const off = eq.shell.beforeHiding(() => void guide?.end(true));
    const failed = () => eq.shell.say(`Couldn't open the Guide. Check ${eq.shell.log || "app.log"} for details.`);
    const start = async () => {
      if (loading || guide?.open) return;
      loading = true;
      try {
        const open = await load();
        if (!live) return;
        guide = open(eq);
        guide.onfail = failed;
      } catch (e) {
        fault("The Guide couldn't start", e);
        if (live) failed();
      } finally {
        loading = false;
      }
    };
    eq.guide = { start: () => void start(), shows: () => loading || (guide?.open ?? false) };
    return () => {
      live = false;
      off();
      eq.guide = null;
      void guide?.end(true);
    };
  });
</script>
