<script lang="ts">
  // What a scan found out about a device that answered (issue #218): the
  // library map that fits best, or what the device says it is.
  import { t } from "#lib/i18n.svelte.ts";
  import { bench } from "#lib/state.svelte.ts";
  import type { Probable } from "#lib/types.ts";

  let { probable }: { probable: Probable | null } = $props();

  const best = $derived(probable?.matches[0] ?? null);
  /** Why it fits, and the other maps that fit too. */
  const why = $derived.by(() => {
    if (!probable || !best) return probable?.identity ?? "";
    const lines = [best.matched.join(", "), ...best.warnings];
    if (probable.identity) lines.unshift(probable.identity);
    for (const m of probable.matches.slice(1))
      lines.push(`${m.vendor} ${m.model}: ${m.matched.join(", ")}`);
    return lines.join("\n");
  });
</script>

{#if best}
  <span class="probable" title={why}>
    {t("scanpanel.probable", { device: `${best.vendor} ${best.model}` })}
  </span>
  <button class="btn" onclick={() => bench.openMap(best.path)}>
    {t("scanpanel.open_map")}
  </button>
{:else if probable?.identity}
  <span class="dim" title={why}>
    {t("scanpanel.reports", { identity: probable.identity })}
  </span>
{/if}

<style>
  .probable {
    font-weight: 600;
  }

  .dim {
    color: var(--text-3);
  }
</style>
