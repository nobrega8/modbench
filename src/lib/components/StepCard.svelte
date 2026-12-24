<script lang="ts">
  import { t } from "#lib/i18n.svelte.ts";
  import type { Snippet } from "svelte";
  import { smoothHeight } from "#lib/motion.ts";

  let {
    step,
    title,
    children,
    summary,
    fold = false,
  }: {
    step: number;
    title: string;
    children: Snippet;
    /** What the folded section says about itself. */
    summary?: string;
    /** Folds the section when this turns true; a click opens it again. */
    fold?: boolean;
  } = $props();

  // Follows `fold`, and keeps the user's own click until `fold` next changes.
  let open = $derived(!fold);
</script>

<section
  class="step"
  aria-label={t("stepcard.step_step_title", { step, title })}
>
  <button
    type="button"
    class="head"
    aria-expanded={open}
    onclick={() => (open = !open)}
  >
    <span class="num">{step}</span>
    <span class="title">{title}</span>
    {#if !open && summary}<span class="summary">{summary}</span>{/if}
    <svg class="chevron" viewBox="0 0 12 12" aria-hidden="true">
      <path d="M3 4.5l3 3 3-3" />
    </svg>
  </button>
  <div class="clip" use:smoothHeight>
    <!-- Kept in place while folded: the fields keep their state -->
    <div class="body" hidden={!open}>
      {@render children()}
    </div>
  </div>
</section>

<style>
  .step {
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .head {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    padding: 0;
    border: 0;
    background: none;
    text-align: left;
    cursor: pointer;
  }

  .summary {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    color: var(--text-2);
    font-size: 12px;
  }

  .chevron {
    flex: none;
    width: 12px;
    height: 12px;
    margin-left: auto;
    fill: none;
    stroke: var(--text-3);
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-linejoin: round;
    transition: transform 0.2s var(--ease);
  }

  [aria-expanded="true"] .chevron {
    transform: rotate(180deg);
  }

  .num {
    display: grid;
    place-items: center;
    width: 20px;
    height: 20px;
    border-radius: 50%;
    background: var(--accent);
    color: var(--on-accent);
    font-weight: 600;
    font-size: 11px;
    font-variant-numeric: tabular-nums;
  }

  .title {
    font-weight: 600;
  }

  .clip {
    min-width: 0;
  }

  .body {
    min-width: 0;
    display: flex;
    flex-direction: column;
    /* Keeps the focus ring of the controls at the edges from being clipped */
    padding: 2px;
    margin: -2px;
  }

  .body[hidden] {
    display: none;
  }

  /* Shorter controls than elsewhere: the column holds many of them */
  .body :global(.field) {
    gap: 2px;
  }

  .body :global(.input),
  .body :global(.btn),
  .body :global(.segmented button) {
    height: 28px;
  }
</style>
