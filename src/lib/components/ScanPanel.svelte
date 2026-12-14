<script lang="ts">
  import { t } from "#lib/i18n.svelte.ts";
  import { slidePill } from "#lib/motion.ts";
  import { bench } from "#lib/state.svelte.ts";
  import { settings } from "#lib/settings.svelte.ts";
  import { unitScanCsv } from "#lib/scan-export.ts";
  import ExportCsv from "./ExportCsv.svelte";
  import IntInput from "./IntInput.svelte";
  import SerialScan from "./SerialScan.svelte";
  import ProbableDevice from "./ProbableDevice.svelte";
  import PolarityResult from "./PolarityResult.svelte";

  let { onclose }: { onclose: () => void } = $props();

  let from = $state(1);
  let to = $state(247);
  let timeout = $state(300);
  let identify = $state(true);
  let polarity = $state(false);
  let mode = $state<"units" | "serial">("units");
  const serial = $derived(bench.transport === "rtu" && mode === "serial");

  const busy = $derived(bench.scanning);
  const done = $derived(bench.scanHits !== null && !bench.scanning);
  const progress = $derived(
    bench.scanUnit === null || to < from
      ? 0
      : Math.min(1, Math.max(0, (bench.scanUnit - from) / (to - from + 1))),
  );

  function use(unit: number) {
    bench.unitId = unit;
  }
</script>

<div class="panel">
  <div class="head">
    {#if bench.transport === "rtu"}
      <div
        class="segmented"
        role="tablist"
        aria-label={t("scanpanel.what_to_find")}
        use:slidePill
      >
        <button
          role="tab"
          aria-selected={!serial}
          class:on={!serial}
          disabled={busy}
          onclick={() => (mode = "units")}
        >
          {t("scanpanel.unit_ids")}
        </button>
        <button
          role="tab"
          aria-selected={serial}
          class:on={serial}
          disabled={busy}
          onclick={() => (mode = "serial")}
        >
          {t("scanpanel.serial_settings")}
        </button>
      </div>
    {:else}
      <strong>{t("scanpanel.find_unit_ids")}</strong>
    {/if}
    <span class="dim">
      {serial
        ? t("scanpanel.tries_each_baud_rate", {
            port: bench.serialPort || t("scanpanel.the_serial_port"),
          })
        : t("scanpanel.asks_each_unit_id")}
      {t("scanpanel.reads_only_nothing_is")}
    </span>
    <button class="btn" onclick={onclose} disabled={busy}>
      {t("mapexplorer.close")}
    </button>
  </div>

  {#if serial}
    <SerialScan />
  {:else}
    <div class="row">
      <label class="field">
        <span>{t("scanpanel.from")}</span>
        <IntInput
          value={from}
          min={0}
          max={255}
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
          min={0}
          max={255}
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
      <label class="check stop" title={t("scanpanel.identify_hint")}>
        <input type="checkbox" bind:checked={identify} disabled={busy} />
        {t("scanpanel.identify")}
      </label>
      {#if bench.isSerialRtu}
        <label class="check stop" title={t("polarity.check_hint")}>
          <input type="checkbox" bind:checked={polarity} disabled={busy} />
          {t("polarity.check_ab")}
        </label>
      {/if}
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
          disabled={bench.running || from > to}
          onclick={() => bench.scan(from, to, timeout, identify, polarity)}
        >
          {t("scanpanel.scan")}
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
    {/if}

    {#if bench.scanError}
      <p class="bad">{bench.scanError}</p>
    {:else if done}
      {#if bench.lastUnitScan}
        {@const last = bench.lastUnitScan}
        <div class="export">
          <ExportCsv
            name="modbench-unit-scan.csv"
            make={() =>
              unitScanCsv(
                bench.scanHits ?? [],
                last,
                last,
                settings.csvSeparator,
              )}
          />
        </div>
      {/if}
      {#if bench.scanHits?.length}
        <ul class="hits">
          {#each bench.scanHits as hit (hit.unit)}
            <li>
              <span class="mono unit">
                {t("mapexplorer.unit_unit", { unit: hit.unit })}
              </span>
              <span class="dim">{hit.response}</span>
              <ProbableDevice probable={hit.probable} />
              <button
                class="btn"
                disabled={bench.unitId === hit.unit}
                onclick={() => use(hit.unit)}
              >
                {bench.unitId === hit.unit
                  ? t("serialscan.in_use")
                  : t("libraryview.use")}
              </button>
            </li>
          {/each}
        </ul>
      {:else}
        <p class="dim">
          {t("scanpanel.no_unit_id_answered")}
        </p>
      {/if}
      {#if bench.polarityError}
        <p class="bad">{bench.polarityError}</p>
      {:else if bench.polarity}
        <PolarityResult check={bench.polarity} />
      {/if}
    {/if}
  {/if}
</div>

<style>
  .export {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  .panel {
    margin-top: 12px;
    padding: 12px;
    border: 1px solid var(--border);
    border-radius: var(--r-lg);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .head {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .head .dim {
    flex: 1;
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 10px 14px;
    align-items: flex-end;
  }

  .stop {
    height: 30px;
  }

  .bar {
    height: 4px;
    border-radius: var(--r-xs);
    background: var(--border);
    overflow: hidden;
  }

  .bar div {
    height: 100%;
    background: var(--accent, currentColor);
  }

  .hits {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .hits li {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .unit {
    width: 80px;
    font-weight: 600;
  }

  .mono {
    font-family: var(--mono);
    font-size: 13px;
  }

  .dim {
    color: var(--text-3);
  }

  .bad {
    color: var(--bad);
    margin: 0;
  }
</style>
