<script lang="ts">
  import { t } from "#lib/i18n.svelte.ts";
  import {
    failure,
    identificationText,
    serverIdText,
    type Answer,
  } from "#lib/device-id.ts";
  import { bench } from "#lib/state.svelte.ts";

  // Only of the device step 2 now points at.
  const found = $derived(
    bench.deviceId?.where === bench.deviceIdWhere ? bench.deviceId : null,
  );

  interface Shown {
    text: string;
    detail: string;
    answered: boolean;
  }

  function shown<T>(
    answer: Answer<T> | null,
    text: (value: T) => string,
    detail: (value: T) => string,
  ): Shown {
    if (!answer)
      return {
        text: t("deviceidtool.asking"),
        detail: "",
        answered: false,
      };
    if ("ok" in answer)
      return {
        text: text(answer.ok) || "—",
        detail: detail(answer.ok),
        answered: true,
      };
    const why = failure(answer.error);
    return {
      text:
        why === "not_supported"
          ? t("deviceidtool.not_supported")
          : why === "no_answer"
            ? t("deviceidtool.no_answer")
            : answer.error,
      detail: answer.error,
      answered: false,
    };
  }

  const rows = $derived(
    found
      ? [
          {
            code: "FC17",
            ...shown(found.serverId, serverIdText, (bytes) =>
              bytes
                .map((b) => b.toString(16).padStart(2, "0").toUpperCase())
                .join(" "),
            ),
          },
          {
            code: "FC43",
            ...shown(found.identification, identificationText, (id) =>
              id.objects.map((o) => `${o.name}: ${o.value}`).join("\n"),
            ),
          },
        ]
      : [],
  );
</script>

{#if rows.length}
  <dl aria-label={t("req.device")}>
    {#each rows as row (row.code)}
      <div>
        <dt>{row.code}</dt>
        <dd class:none={!row.answered} title={row.detail || undefined}>
          {row.text}
        </dd>
      </div>
    {/each}
  </dl>
{/if}

<style>
  dl {
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin: 0;
    padding: 8px 10px;
    border-radius: var(--r-md);
    background: var(--subtle);
    font-size: 12px;
  }

  dl div {
    display: flex;
    align-items: baseline;
    gap: 8px;
    min-width: 0;
  }

  dt {
    color: var(--text-2);
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.04em;
  }

  /* Everything the device said is in the tooltip too */
  dd {
    margin: 0;
    min-width: 0;
    overflow-wrap: anywhere;
    font-family: var(--mono);
    user-select: text;
  }

  dd.none {
    color: var(--text-2);
    font-family: inherit;
  }
</style>
