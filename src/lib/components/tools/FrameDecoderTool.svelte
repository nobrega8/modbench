<script module lang="ts">
  import { t } from "#lib/i18n.svelte.ts";
  import type { Direction, Framing } from "#lib/frames.ts";

  // Kept while other tools are shown.
  let input = $state("01 03 00 00 00 0A C5 CD");
  let framing = $state<Framing>("rtu");
  let direction = $state<Direction>("request");

  /** Puts a frame in the decoder, e.g. one from the Raw data tab. */
  export function showFrame(text: string, kind: Framing, dir: Direction) {
    input = text;
    framing = kind;
    direction = dir;
  }
</script>

<script lang="ts">
  import { decodeFrame, parseHex } from "#lib/frames.ts";
  import { slidePill } from "#lib/motion.ts";
  import FrameFields from "../FrameFields.svelte";

  const framings: { id: Framing; label: string }[] = [
    { id: "rtu", label: "RTU" },
    { id: "tcp", label: "TCP" },
    { id: "ascii", label: "ASCII" },
  ];

  const bytes = $derived(parseHex(input));
  const decoded = $derived(
    bytes?.length ? decodeFrame(bytes, framing, direction) : null,
  );

  // An ASCII frame pasted as text is ASCII, whatever was chosen.
  $effect(() => {
    if (input.trim().startsWith(":")) framing = "ascii";
  });
</script>

<header class="tool-head">
  <h1>{t("tools.frames")}</h1>
  <p>{t("framedecodertool.a_frame_field_by")}</p>
</header>

<div class="row">
  <label class="field grow">
    <span>{t("framedecodertool.frame")}</span>
    <input
      class="input num"
      bind:value={input}
      spellcheck="false"
      placeholder="01 03 00 00 00 0A C5 CD"
      aria-invalid={!bytes}
    />
  </label>
  <div class="field">
    <span>{t("conn.framing")}</span>
    <div
      class="segmented"
      role="radiogroup"
      aria-label={t("conn.framing")}
      use:slidePill
    >
      {#each framings as f (f.id)}
        <button
          role="radio"
          aria-checked={framing === f.id}
          class:on={framing === f.id}
          onclick={() => (framing = f.id)}
        >
          {f.label}
        </button>
      {/each}
    </div>
  </div>
  <div class="field">
    <span>{t("framedecodertool.sent_by")}</span>
    <div
      class="segmented"
      role="radiogroup"
      aria-label={t("framedecodertool.sent_by")}
      use:slidePill
    >
      <button
        role="radio"
        aria-checked={direction === "request"}
        class:on={direction === "request"}
        onclick={() => (direction = "request")}
      >
        <span class="from tx" aria-hidden="true"></span>{t(
          "framedecodertool.client",
        )}
      </button>
      <button
        role="radio"
        aria-checked={direction === "response"}
        class:on={direction === "response"}
        onclick={() => (direction = "response")}
      >
        <span class="from rx" aria-hidden="true"></span>{t("tools.device")}
      </button>
    </div>
  </div>
</div>

{#if !bytes}
  <p class="bad">
    {t("framedecodertool.hex_bytes_e_g")}
  </p>
{:else if decoded}
  <FrameFields {decoded} />
{/if}

<style>
  .grow {
    flex: 1;
    min-width: 260px;
  }

  .grow input {
    width: 100%;
  }

  p {
    margin: 0;
  }

  /* The logo's arrows: blue from the client, green from the device */
  .from {
    display: inline-block;
    width: 7px;
    height: 7px;
    margin-right: 7px;
    border-radius: 50%;
    vertical-align: 1px;
  }

  .from.tx {
    background: var(--tx);
  }

  .from.rx {
    background: var(--rx);
  }
</style>
