<!-- What the page kit draws, for its pictures (tests\kit\pictures.mjs): the settings boxes in a Settings fold (tags
     "default" and "custom ↺", a "from … to" pair, a wrong value's red box, Adjust's arrows, tick boxes); pairs with two
     tags in cells too narrow for them side by side (two columns of 478 px; one of 400 px; one of 300 px); and controls
     to show the focus ring on (the accent button, a push button, a ✕ button, a tick box, a drop-down, flush tabs); and
     every kind of button as it is and, below, as it is pointed at. -->
<script lang="ts">
  import Fold from "../../src/lib/ui/Fold.svelte";
  import Button from "../../src/lib/ui/Button.svelte";
  import Check from "../../src/lib/ui/Check.svelte";
  import Select from "../../src/lib/ui/Select.svelte";
  import Form from "../../src/lib/forms/Form.svelte";
  import type { BoxRules, Section, Tag } from "../../src/lib/forms/types";

  const S: Record<string, unknown> = $state({
    "scoring.band_hz.0": 20,
    "scoring.band_hz.1": 10000,
    "scoring.pick": "fewest",
    "scoring.ear_db": 0.3,
    "best_fit.filter_counts": "1-32",
    "best_fit.low_shelf": true,
    "best_fit.gain_min": -7,
    "best_fit.gain_max": "6, 9, 10",
    "best_fit.q_min": 0.5,
    "best_fit.q_max": "1, 1.5, 2, 3, 4, 5",
    "target_adjust.tilt": -1,
    "export.apo": true,
    "export.graphic": false,
  });
  const tags: Record<string, Tag> = $state({
    "scoring.band_hz.0": "auto",
    "scoring.band_hz.1": "auto",
    "scoring.pick": "auto",
    "scoring.ear_db": "yours",
    "best_fit.filter_counts": "auto",
    "best_fit.low_shelf": "auto",
    "best_fit.gain_min": "yours",
    "best_fit.gain_max": "auto",
    "best_fit.q_min": "auto",
    "best_fit.q_max": "auto",
  });
  const texts = $derived(Object.fromEntries(Object.entries(S).map(([k, v]) => [k, String(v)])));

  const sections: Section[] = [
    {
      title: "Fit",
      rows: [
        { label: "Fit range (Hz)", boxes: [{ path: "scoring.band_hz.0", kind: "num" }, { path: "scoring.band_hz.1", kind: "num" }] },
        { label: "Best result", boxes: [{ path: "scoring.pick", kind: "choice", choices: [{ value: "fewest", text: "Fewest filters for the same sound" }, { value: "lowest", text: "Lowest error" }] }] },
        { label: "Same sound below (dB)", boxes: [{ path: "scoring.ear_db", kind: "num", steps: true }] },
        { label: "Filter counts to try", boxes: [{ path: "best_fit.filter_counts", kind: "intlist", placeholder: "e.g. 1-10" }] },
        { label: "Shelf", boxes: [{ path: "best_fit.low_shelf", kind: "check", text: "Low shelf" }], wide: true },
      ],
    },
    {
      title: "Limits",
      rows: [
        { label: "Gain from (dB)", boxes: [{ path: "best_fit.gain_min", kind: "num" }, { path: "best_fit.gain_max", kind: "numlist" }] },
        { label: "Q from", boxes: [{ path: "best_fit.q_min", kind: "num" }, { path: "best_fit.q_max", kind: "numlist" }] },
        { label: "Tilt (dB/oct)", boxes: [{ path: "target_adjust.tilt", kind: "num", arrows: true }] },
      ],
    },
    {
      title: "Saved files",
      rows: [
        { label: "", boxes: [{ path: "export.apo", kind: "check", text: "Equalizer APO / squig.link filters (.txt)" }] },
        { label: "", boxes: [{ path: "export.graphic", kind: "check", text: "GraphicEQ for Wavelet (.txt)" }] },
      ],
    },
  ];

  const tight: Section[] = [
    {
      title: "Limits",
      rows: [
        { label: "Gain from (dB)", boxes: [{ path: "best_fit.gain_min", kind: "num" }, { path: "best_fit.gain_max", kind: "numlist" }] },
        { label: "Fit range (Hz)", boxes: [{ path: "scoring.band_hz.0", kind: "num" }, { path: "scoring.band_hz.1", kind: "num" }] },
        { label: "Filter counts to try", boxes: [{ path: "best_fit.filter_counts", kind: "intlist" }] },
        { label: "Q from", boxes: [{ path: "best_fit.q_min", kind: "num" }, { path: "best_fit.q_max", kind: "numlist" }] },
      ],
    },
  ];
  const tightTags: Record<string, Tag> = {
    "best_fit.gain_min": "yours",
    "best_fit.gain_max": "yours",
    "scoring.band_hz.0": "yours",
    "scoring.band_hz.1": "auto",
    "best_fit.filter_counts": "yours",
    "best_fit.q_min": "auto",
    "best_fit.q_max": "auto",
  };

  // (Rust's rules stood in for: a list of whole numbers, else a number)
  const rules: BoxRules = {
    async typed(_path, kind, text) {
      if (kind === "intlist" && !/^\d+(-\d+)?$/.test(text.trim())) return { do: "bad", words: "Enter integers, e.g. 4-10 or 4, 6, 8" };
      const v = Number(text);
      return Number.isFinite(v) || kind !== "num" ? { do: "use", value: text } : { do: "bad", words: "Enter a number" };
    },
    left: async () => ({ value: null, show: null, say: null }),
    step: async () => ({ do: "nothing" }),
  };

  let way = $state("auto");
</script>

<main class="kit-pictures">
  <section class="card" data-part="form">
    <Fold title="Settings" summary="Fit range 20 Hz–10 kHz" open>
      <Form
        {sections}
        {texts}
        values={S}
        {tags}
        why={{ "best_fit.filter_counts": "Set for your measurement and Your EQ app" }}
        help={(p) => (p.startsWith("scoring.band_hz") ? "The error is measured only in this range" : "")}
        allowed={(p) => (p === "scoring.ear_db" ? "Allowed: 0.05 to 2 dB" : "")}
        {rules}
        onchange={(path, value) => {
          S[path] = value;
          if (path in tags) tags[path] = "yours";
        }}
        onmakeauto={(path) => (tags[path] = "auto")}
        say={() => {}}
      />
    </Fold>
  </section>
  <section class="card tight" data-part="tight">
    {#each [1000, 436, 336] as width (width)}
      <div style:width={`${width}px`}>
        <Form sections={tight} {texts} values={S} tags={tightTags} {rules} onchange={() => {}} say={() => {}} />
      </div>
    {/each}
  </section>
  <section class="card" data-part="buttons">
    {#each ["still", "pointed"] as at (at)}
      <div class={["buttons", at]}>
        <Button kind="accent">Calculate</Button>
        <Button>Find</Button>
        <Button kind="quiet" icon="undo">Undo</Button>
        <Button kind="danger">Delete</Button>
        <Button pressed>On</Button>
        <Button disabled>Off</Button>
        <Button icon="more" tooltip="More actions" />
        <Button kind="quiet" icon="close" tooltip="Remove" />
      </div>
    {/each}
  </section>
  <section class="card" data-part="ring">
    <div class="buttons">
      <Button kind="accent">Calculate</Button>
      <Button>Find</Button>
      <Button kind="quiet" icon="close" tooltip="Remove" />
      <Check text="Tick box" />
      <Select items={[{ value: "a", text: "Equalizer APO" }, { value: "b", text: "Wavelet" }]} value="a" name="Your EQ app" width={180} />
    </div>
    <div class="flush-row">
      {#each [["auto", "Automatic"], ["manual", "Manual"]] as [v, t] (v)}
        <button type="button" class={["flush-tab", way === v && "on"]} onclick={() => (way = v)}>{t}</button>
      {/each}
    </div>
  </section>
</main>

<style>
  .kit-pictures {
    display: flex;
    flex-direction: column;
    gap: 24px;
    width: 1100px;
    padding: 24px;
  }
  .card {
    padding: 12px;
  }
  .tight {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 24px;
  }
  .buttons {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .pointed {
    margin-top: 12px;
  }
  .flush-row {
    display: flex;
    gap: 20px;
    --tab-gap: 20px;
    margin-top: 20px;
  }
  .flush-tab {
    height: 28px;
    padding: 0;
    border: 0;
    background: none;
    color: var(--ink2);
    font: inherit;
    font-weight: 500;
  }
  .flush-tab.on {
    color: var(--ink);
  }
</style>
