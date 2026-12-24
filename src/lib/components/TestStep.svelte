<script lang="ts">
  import { t } from "#lib/i18n.svelte.ts";
  import { slidePill, viewIn } from "#lib/motion.ts";
  import { settings } from "#lib/settings.svelte.ts";
  import { bench, type Tab } from "#lib/state.svelte.ts";
  import ManualChart from "./ManualChart.svelte";
  import MapChart from "./MapChart.svelte";
  import Icon, { type IconName } from "./Icon.svelte";
  import LogView from "./LogView.svelte";
  import MapTable from "./MapTable.svelte";
  import MapWriteList from "./MapWriteList.svelte";
  import RawView from "./RawView.svelte";
  import ResultCounters from "./ResultCounters.svelte";
  import RegisterGrid from "./RegisterGrid.svelte";
  import WriteGrid from "./WriteGrid.svelte";

  const TAB_ICON: Record<Tab, IconName> = {
    map: "map",
    chart: "chart",
    registers: "registers",
    write: "write",
    raw: "raw",
    log: "log",
  };

  const tabs = $derived([
    ...(bench.source === "map"
      ? [
          { id: "map", label: t("tab.map") },
          {
            id: "chart",
            label: `${t("tab.chart")}${bench.chartSeries.length ? ` (${bench.chartSeries.length})` : ""}`,
          },
        ]
      : // A map reads its own registers: the raw grid is for manual reads.
        [
          { id: "registers", label: t("tab.registers") },
          {
            id: "chart",
            label: `${t("tab.chart")}${bench.manualSeries.length ? ` (${bench.manualSeries.length})` : ""}`,
          },
        ]),
    { id: "write", label: t("tab.write") },
    { id: "raw", label: t("tab.raw") },
    {
      id: "log",
      label: `${t("tab.log")}${bench.log.length ? ` (${bench.log.length})` : ""}`,
    },
  ] as { id: Tab; label: string }[]);
</script>

<section class="results" aria-label={t("step.test")}>
  <div class="segmented tabs" role="tablist" use:slidePill>
    {#each tabs as tab (tab.id)}
      <button
        role="tab"
        aria-selected={bench.tab === tab.id}
        class:on={bench.tab === tab.id}
        onclick={() => (bench.tab = tab.id)}
      >
        <Icon name={TAB_ICON[tab.id]} size={14} />{tab.label}
      </button>
    {/each}
  </div>

  <div class="panel" role="tabpanel">
    {#key bench.tab}<div class="view" in:viewIn>
        {#if bench.tab === "registers"}
          <RegisterGrid />
        {:else if bench.tab === "map"}
          {#if bench.map}
            {#key bench.map.path}<MapTable open={bench.map} />{/key}
          {:else}
            <p class="empty">{t("test.openMap")}</p>
          {/if}
        {:else if bench.tab === "chart"}
          {#if bench.source === "manual"}
            <ManualChart />
          {:else if bench.map}
            {#key bench.map.path}<MapChart open={bench.map} />{/key}
          {:else}
            <p class="empty">{t("test.openMapChart")}</p>
          {/if}
        {:else if bench.tab === "write"}
          {#if settings.readOnly}
            <p class="ro-note" role="status">
              {t("test.readOnlyOn")}
              <button
                class="btn small"
                onclick={() => (bench.page = "settings")}
              >
                {t("test.settings")}
              </button>
            </p>
          {/if}
          {#if bench.source === "map" && bench.map}
            {#key bench.map.path}<MapWriteList open={bench.map} />{/key}
          {:else}
            <WriteGrid />
          {/if}
        {:else if bench.tab === "raw"}
          <RawView />
        {:else}
          <LogView />
        {/if}
      </div>{/key}
  </div>

  <ResultCounters />
</section>

<style>
  .results {
    flex: 1;
    /* Room for the results in a short window: the page scrolls instead */
    min-height: 360px;
    display: flex;
    flex-direction: column;
    padding: 10px 14px 12px;
    background: var(--card);
    border-radius: var(--r-xl);
    box-shadow: var(--e2);
  }

  .tabs {
    max-width: 100%;
    overflow-x: auto;
  }

  @media (max-width: 1060px) {
    .tabs :global(svg) {
      display: none;
    }
  }

  .tabs button {
    white-space: nowrap;
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .tabs {
    align-self: flex-start;
  }

  .panel {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    padding-top: 12px;
  }

  .view {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  .empty {
    color: var(--text-2);
  }

  .ro-note {
    display: flex;
    align-items: center;
    gap: 10px;
    margin: 0 0 10px;
    padding: 8px 12px;
    border-radius: var(--r-md);
    background: var(--subtle);
    color: var(--text-2);
  }
</style>
