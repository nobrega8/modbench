<script lang="ts">
  import { t } from "#lib/i18n.svelte.ts";
  import type { PolarityCheck } from "#lib/types.ts";

  let { check }: { check: PolarityCheck } = $props();
</script>

<p class={check.verdict} role="status">
  {check.verdict === "ok"
    ? t("polarity.ok", { unit: check.unit ?? "" })
    : check.verdict === "swapped"
      ? t("polarity.swapped", { unit: check.unit ?? "" })
      : check.verdict === "suspect"
        ? t("polarity.suspect", { bytes: check.heard })
        : check.verdict === "garbled"
          ? t("polarity.garbled", { bytes: check.heard })
          : t("polarity.silent")}
</p>

<style>
  p {
    margin: 0;
    max-width: 70ch;
  }

  .ok {
    color: var(--ok);
  }

  .swapped,
  .suspect {
    color: var(--bad);
  }
</style>
