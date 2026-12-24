<script lang="ts">
  import { t } from "#lib/i18n.svelte.ts";
  import { settings } from "#lib/settings.svelte.ts";
  import { bench } from "#lib/state.svelte.ts";
  import Icon from "./Icon.svelte";

  const noPort = $derived(bench.transport === "rtu" && bench.serialPort === "");
  const noMap = $derived(bench.source === "map" && bench.map === null);
  const blocked = $derived(
    noPort ? t("test.noPort") : noMap ? t("test.noMap") : null,
  );

  const where = $derived(bench.connectionText);
  // The button says what it is about to do to the device.
  const startLabel = $derived(
    bench.isWrite ? t("state.write") : t("test.start"),
  );
</script>

<!-- One button that turns from Start into Stop: both labels are laid
       out on top of each other, so it keeps its width in every language.
       After EasyUI's Morphing Button. -->
<button
  class="run"
  class:stop={bench.running}
  disabled={!bench.running && blocked !== null}
  title={bench.running ? undefined : (blocked ?? undefined)}
  onclick={() => (bench.running ? bench.stop() : bench.start())}
>
  <span class="face" class:shown={!bench.running} aria-hidden={bench.running}>
    <Icon name={bench.isWrite ? "write" : "play"} size={14} />{startLabel}
  </span>
  <span class="face" class:shown={bench.running} aria-hidden={!bench.running}>
    <Icon name="stop" size={14} />{t("test.stop")}
  </span>
</button>

<div class="state" aria-live="polite">
  {#if settings.readOnly}
    <button class="ro" onclick={() => (bench.page = "settings")}>
      {t("test.readOnly")}
    </button>
  {/if}
  {#if bench.running && bench.link}
    <span class="live warn">
      <span class="dot"></span>{t("test.reconnecting", { where })}
    </span>
    <span
      class="sub"
      title={[bench.link.cause, bench.link.error].filter(Boolean).join("\n") ||
        undefined}
    >
      {t("test.lost", {
        cause: bench.link.cause ? ` (${bench.link.cause})` : "",
        attempt: bench.link.attempt,
        seconds: (bench.link.retry_ms / 1000).toFixed(1),
      })}{bench.link.error
        ? t("test.lastError", { error: bench.link.error })
        : ""}
    </span>
  {:else if bench.running}
    <span class="live">
      <span class="dot"></span>{t("test.running", { where })}
    </span>
    {#if bench.source === "map" && bench.lastCycle}
      <span class="sub">
        {t("test.cycle", {
          requests: bench.lastCycle.requests,
          ms: bench.lastCycle.duration_ms.toFixed(0),
        })}
      </span>
    {/if}
  {:else if blocked}
    <span class="sub">{blocked}</span>
  {/if}
  {#if bench.status && !bench.status.ok}
    <span class="bad" title={bench.status.text}>{bench.status.text}</span>
  {/if}
</div>

<style>
  /* Start = the ink fill; Stop = a red tint that commits on hover */
  .run {
    display: inline-grid;
    width: 100%;
    height: 40px;
    padding: 0 20px;
    border: 0;
    border-radius: var(--r-lg);
    background: var(--accent);
    color: var(--on-accent);
    font-size: 15px;
    font-weight: 600;
    cursor: pointer;
    transition:
      background-color 0.24s var(--ease),
      color 0.24s var(--ease),
      transform 0.1s var(--ease);
  }

  .run:hover:not(:disabled) {
    background: rgb(var(--fg-rgb) / 0.84);
  }

  .run:active:not(:disabled) {
    transform: scale(0.975);
  }

  .run:disabled {
    opacity: 0.35;
    cursor: default;
  }

  .run.stop {
    background: rgb(var(--alert-rgb) / 0.12);
    color: rgb(var(--alert-rgb));
  }

  .run.stop:hover {
    background: rgb(var(--alert-rgb));
    color: rgb(var(--alert-fg-rgb));
  }

  /* The two labels share one cell; the one not shown slides out of the way */
  .face {
    grid-area: 1 / 1;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    opacity: 0;
    transform: translateY(6px) scale(0.96);
    filter: blur(2px);
    transition:
      opacity 0.22s var(--ease),
      transform 0.28s var(--ease),
      filter 0.22s var(--ease);
  }

  .face.shown {
    opacity: 1;
    transform: none;
    filter: none;
  }

  .face:not(.shown):first-child {
    transform: translateY(-6px) scale(0.96);
  }

  @media (prefers-reduced-motion: reduce) {
    .run,
    .face {
      transition: none;
    }
  }

  .state {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    font-size: 13px;
  }

  /* One line; the full message is in the tooltip */
  .state .bad,
  .state .sub {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .state .ro {
    align-self: flex-start;
  }

  .live {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font-weight: 600;
    color: var(--text);
  }

  .live.warn {
    color: rgb(var(--alert-rgb));
  }

  .live.warn .dot {
    background: rgb(var(--alert-rgb));
  }

  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--live);
  }

  .sub {
    color: var(--text-2);
  }

  .ro {
    padding: 2px 8px;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: none;
    color: var(--text-2);
    font-size: 11px;
    font-weight: 600;
    cursor: pointer;
  }

  .ro:hover {
    color: var(--text);
  }

  .bad {
    color: var(--bad);
  }
</style>
