<!-- What shows over the screens: the banner (Equalizer APO missing, its folder that can't be written, or not loading
     AutoEQ Studio), as Windows 11's warning bar with its plain button; and, on every screen, the compare bar while a
     device's EQ is off for now, with its way back. -->
<script lang="ts">
  import { Button, Icon, type IconName } from "../../lib/ui";
  import type { Shell } from "./shell.svelte";

  let { shell }: { shell: Shell } = $props();
  const banner = $derived(shell.banner);
  const compare = $derived(shell.app.compare);
  const icon = $derived<IconName>(
    banner?.action === "download" ? "download" : banner?.action === "folder" ? "folder" : "tools",
  );
</script>

{#if banner || compare}
  <div class="bars">
    {#if banner}
      <div class="infobar" data-bar="banner">
        <Icon name="warning" said="Warning" />
        <p>{banner.words}</p>
        <Button {icon} data-guide="banner-action" onclick={() => shell.bannerAction()}>{banner.button}</Button>
      </div>
    {/if}
    {#if compare}
      <div class="infobar compare" data-bar="compare">
        <Icon name="eq" />
        <p><strong>{compare.title}</strong><br /><span class="ink2">{compare.words}</span></p>
        <Button icon="undo" data-guide="compare-back" onclick={() => shell.compareBack()}>{compare.button}</Button>
      </div>
    {/if}
  </div>
{/if}

<style>
  .bars {
    display: grid;
    gap: 10px;
    padding: 12px var(--page-pad) 0;
  }
  p {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  strong {
    font-weight: 600;
  }
  .compare {
    background: var(--subtle);
  }
  .compare > :global(svg.i) {
    color: var(--accent-text);
  }
</style>
