<!-- Under each step: Revert to defaults. While the tracer is open, a picture from a website shows at once, also when
     another window is in front. -->
<script lang="ts">
  import { onMount } from "svelte";
  import { call } from "../../../lib/api/call";
  import { on } from "../../../lib/api/events";
  import Button from "../../../lib/ui/Button.svelte";
  import type { Tracer } from "../tracer.svelte";

  let { tracer }: { tracer: Tracer } = $props();
  const s = $derived(tracer.state);

  onMount(() =>
    on("wait", (news) => {
      if (news.got !== "picture" || !tracer.state) return;
      // (the event comes before the picture is in the tracer: the tracer's next change has it. Asked for beside the
      // steps, so none of yours waits for it)
      call("trace_state", { wait: tracer.state.rev, have: tracer.state.traces_rev })
        .then(() => tracer.refresh())
        .catch(() => {});
    }),
  );
</script>

{#if s}
  <div class="foot">
    <Button
      disabled={!s.revert}
      data-guide="trace-defaults"
      data-help="#tr-auto-on"
      onclick={() => tracer.go("trace_set", { what: "default", value: "all" })}>Revert to defaults</Button
    >
  </div>
{/if}

<style>
  .foot {
    margin-top: 18px;
    padding-top: 12px;
    border-top: 1px solid var(--line);
  }
</style>
