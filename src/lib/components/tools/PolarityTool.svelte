<script module lang="ts">
  // Kept while other tools are shown.
  let from = $state(1);
  let to = $state(247);
  let timeout = $state(300);
</script>

<script lang="ts">
  import { t } from "#lib/i18n.svelte.ts";
  import { bench } from "#lib/state.svelte.ts";
  import IntInput from "../IntInput.svelte";
  import PolarityResult from "../PolarityResult.svelte";

  const busy = $derived(bench.scanning);
  const progress = $derived(
    bench.scanUnit === null || to < from
      ? 0
      : Math.min(1, Math.max(0, (bench.scanUnit - from) / (to - from + 1))),
  );
</script>

<header class="tool-head">
  <h1>{t("polarity.title")}</h1>
  <p>
    {t("polarity.intro", {
      port: bench.serialPort || t("scanpanel.the_serial_port"),
    })}
  </p>
</header>

{#if !bench.isSerialRtu}
  <p class="empty">{t("polarity.needs_rtu")}</p>
{:else}
  <div class="row">
    <label class="field">
      <span>{t("scanpanel.from")}</span>
      <IntInput
        value={from}
        min={1}
        max={247}
        width="72px"
        label={t("scanpanel.first_unit_id")}
        disabled={busy}
        onchange={(n) => (from = n)}
      />
    </label>
    <label class="field">
      <span>{t("scanpanel.to")}</span>
      <IntInput
        value={to}
        min={1}
        max={247}
        width="72px"
        label={t("scanpanel.last_unit_id")}
        disabled={busy}
        onchange={(n) => (to = n)}
      />
    </label>
    <label class="field" title={t("scanpanel.how_long_to_wait")}>
      <span>{t("scanpanel.wait_ms")}</span>
      <IntInput
        value={timeout}
        min={20}
        max={5000}
        width="80px"
        label={t("scanpanel.wait_per_unit_id")}
        disabled={busy}
        onchange={(n) => (timeout = n)}
      />
    </label>
    {#if busy}
      <button class="btn" onclick={() => bench.cancelScan()}>
        {t("test.stop")}
      </button>
      <span class="dim mono">
        {t("scanpanel.unit_unit", { unit: bench.scanUnit ?? "" })}
      </span>
    {:else}
      <button
        class="btn accent"
        disabled={bench.running || !bench.serialPort || from > to}
        onclick={() => bench.checkPolarity(from, to, timeout)}
      >
        {t("polarity.test")}
      </button>
    {/if}
  </div>

  {#if busy}
    <div
      class="bar"
      role="progressbar"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(progress * 100)}
    >
      <div style:transform="scaleX({progress})"></div>
    </div>
  {:else if bench.polarityError}
    <p class="bad" role="alert">{bench.polarityError}</p>
  {:else if bench.polarity}
    <PolarityResult check={bench.polarity} />
  {/if}
{/if}
