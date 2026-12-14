<!-- Says what the highlight behind a value means. -->
<script lang="ts">
  import { t } from "#lib/i18n.svelte.ts";
  import { settings } from "#lib/settings.svelte.ts";
</script>

{#if settings.highlightSeconds > 0}
  <span class="legend">
    <span class="swatch" aria-hidden="true"></span>{t("legend.changed")}
  </span>
{/if}

<style>
  .legend {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    color: var(--text-3);
    white-space: nowrap;
  }

  .swatch {
    width: 12px;
    height: 12px;
    border-radius: var(--r-xs);
    background: var(--changed);
  }
</style>
