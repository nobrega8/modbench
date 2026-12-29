<!--
  Several devices read at once, each with its own connection, unit ID and
  map. A device is set up on the Main page and added from there.
-->
<script lang="ts">
  import { t } from "#lib/i18n.svelte.ts";
  import { cellText } from "#lib/csv.ts";
  import { formatRaw } from "#lib/format.ts";
  import { devices, type Device } from "#lib/devices.svelte.ts";
  import { indexesOf } from "#lib/profiles.ts";
  import { isComputed } from "#lib/computed.ts";
  import { whereText } from "#lib/simulator.svelte.ts";
  import Icon from "../Icon.svelte";

  const shown = $derived(
    devices.list.find((d) => d.id === devices.selected) ?? null,
  );
  const values = $derived(shown ? devices.states.get(shown.id) : undefined);
  const rows = $derived.by(() => {
    if (!shown) return [];
    const off = indexesOf(shown.skipped, shown.map.registers);
    return shown.map.registers
      .map((reg, index) => ({ reg, index }))
      .filter(
        ({ reg, index }) =>
          !off.has(index) && !isComputed(reg) && reg.access !== "W",
      );
  });

  function status(d: Device): { text: string; bad: boolean } {
    const s = devices.states.get(d.id);
    if (!devices.running) return { text: t("test.stopped"), bad: false };
    if (!s) return { text: t("devices.waiting"), bad: false };
    if (s.error) return { text: s.error, bad: true };
    const failed = [...s.results.values()].filter((r) => r.error).length;
    return failed
      ? {
          text: t("devices.failing", { failed, total: s.results.size }),
          bad: true,
        }
      : {
          text: `${t("devices.answering")} · ${Math.round(s.duration)} ms`,
          bad: false,
        };
  }
</script>

<header class="tool-head">
  <h1>{t("tools.devices")}</h1>
  <p>{t("devices.intro")}</p>
</header>

<div class="row">
  <button
    class="btn"
    disabled={!devices.canAdd}
    title={devices.canAdd ? undefined : t("devices.needmap")}
    onclick={() => devices.addCurrent()}
  >
    <Icon name="plus" />{t("devices.add")}
  </button>
  {#if devices.running}
    <button class="btn danger" onclick={() => devices.stop()}>
      {t("test.stop")}
    </button>
  {:else}
    <button
      class="btn accent"
      disabled={!devices.list.length}
      onclick={() => devices.start()}
    >
      {t("test.start")}
    </button>
  {/if}
</div>
{#if devices.error}<p class="bad" role="alert">{devices.error}</p>{/if}

{#if devices.list.length}
  <ul class="list">
    {#each devices.list as d (d.id)}
      {@const s = status(d)}
      <li class:on={d.id === devices.selected}>
        <button
          class="pick"
          aria-pressed={d.id === devices.selected}
          onclick={() => (devices.selected = d.id)}
        >
          <strong>{d.name}</strong>
          <span class="dim mono">
            {whereText(d.connection.transport)} #{d.connection.unit_id}
          </span>
          <span class="state" class:bad={s.bad}>{s.text}</span>
        </button>
        <button
          class="btn ghost icon"
          title={t("devices.remove")}
          aria-label="{t('devices.remove')}: {d.name}"
          onclick={() => devices.remove(d.id)}
        >
          <Icon name="close" size={14} />
        </button>
      </li>
    {/each}
  </ul>
{:else}
  <p class="empty">{t("devices.empty")}</p>
{/if}

{#if shown}
  <label class="field name">
    <span>{t("computedform.name")}</span>
    <input
      class="input"
      value={shown.name}
      onchange={(e) => devices.rename(shown.id, e.currentTarget.value)}
    />
  </label>
  <table class="data">
    <thead>
      <tr>
        <th>{t("computedform.name")}</th>
        <th class="num">{t("req.address")}</th>
        <th class="num">{t("devices.value")}</th>
        <th>{t("computedform.unit")}</th>
        <th>{t("devices.raw")}</th>
      </tr>
    </thead>
    <tbody>
      {#each rows as { reg, index } (index)}
        {@const r = values?.results.get(index)}
        <tr>
          <td>{reg.name}</td>
          <td class="num mono dim">{reg.address}</td>
          <td class="num mono" class:bad={r?.error}>
            {r?.error ?? (cellText(reg, r) || "—")}
          </td>
          <td class="dim">{reg.unit}</td>
          <td class="mono dim">{formatRaw(r?.raw ?? null)}</td>
        </tr>
      {/each}
    </tbody>
  </table>
{/if}

<style>
  p {
    margin: 0;
  }

  .list {
    display: flex;
    flex-direction: column;
    gap: 2px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: flex;
    align-items: center;
    gap: 6px;
    padding-right: 6px;
    border-radius: var(--r-md);
    background: var(--field);
  }

  li.on {
    box-shadow: var(--ring-focus);
  }

  .pick {
    flex: 1;
    display: grid;
    grid-template-columns: 1fr 1fr 1fr;
    gap: 12px;
    padding: 8px 12px;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .state {
    text-align: right;
  }

  .name {
    max-width: 320px;
  }

  /* Long maps: rows out of view are not laid out */
  tbody tr {
    content-visibility: auto;
    contain-intrinsic-block-size: auto 28px;
  }

  .bad {
    color: var(--bad);
  }
</style>
