<script lang="ts">
  import { t } from "#lib/i18n.svelte.ts";
  import { bench } from "#lib/state.svelte.ts";
  import Counter from "./Counter.svelte";
  import TimeStat from "./TimeStat.svelte";
</script>

<div class="counters">
  <Counter
    label={t("test.valid")}
    value={bench.counters.valid}
    tone="ok"
    onreset={() => (bench.counters.valid = 0)}
  />
  <Counter
    label={t("test.errors")}
    value={bench.counters.errors}
    tone="bad"
    onreset={() => (bench.counters.errors = 0)}
  />
  <Counter
    label={t("test.timeouts")}
    value={bench.counters.timeouts}
    tone="warn"
    onreset={() => (bench.counters.timeouts = 0)}
  />
  <TimeStat
    times={bench.times}
    onreset={() => bench.resetTimes()}
    timeout={bench.timeoutMs}
    locked={bench.running}
    onuse={(ms) => (bench.timeoutMs = ms)}
  />
</div>

<style>
  /* A footer under the values: one row, wrapping in a narrow window */
  .counters {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-end;
    gap: 8px 16px;
    padding-top: 10px;
    border-top: 1px solid var(--border);
  }
</style>
