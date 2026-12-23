<script lang="ts">
  import { t } from "#lib/i18n.svelte.ts";
  import { api, errorText } from "#lib/api.ts";
  import { bench } from "#lib/state.svelte.ts";
  import { toasts } from "#lib/toast.svelte.ts";
  import type { LibraryUpdate } from "#lib/types.ts";
  import Icon from "./Icon.svelte";

  interface Props {
    open: boolean;
  }

  let { open = $bindable() }: Props = $props();

  let dialog: HTMLDialogElement | undefined = $state();
  let updates = $state.raw<LibraryUpdate[] | null>(null);
  let loadError = $state<string | null>(null);
  let loading = $state(false);
  let applying = $state(false);
  /** Online paths of the maps ticked. Edited maps start unticked. */
  let chosen = $state<Set<string>>(new Set());

  $effect(() => {
    if (!dialog) return;
    if (open && !dialog.open) {
      dialog.showModal();
      check();
    } else if (!open && dialog.open) {
      dialog.close();
    }
  });

  async function check() {
    loading = true;
    loadError = null;
    updates = null;
    try {
      const found = await api.libraryUpdates();
      updates = found;
      chosen = new Set(
        found.filter((u) => !u.edited).map((u) => u.online_path),
      );
    } catch (e) {
      loadError = errorText(e);
    } finally {
      loading = false;
    }
  }

  function toggle(path: string) {
    const next = new Set(chosen);
    if (!next.delete(path)) next.add(path);
    chosen = next;
  }

  const picked = $derived(
    (updates ?? []).filter((u) => chosen.has(u.online_path)),
  );
  const editedPicked = $derived(picked.filter((u) => u.edited));

  async function apply() {
    applying = true;
    try {
      const results = await api.libraryUpdateApply(
        picked.map((u) => u.online_path),
        editedPicked.map((u) => u.online_path),
      );
      await bench.refreshLibrary();
      const failed = results.filter((r) => r.error);
      const done = results.length - failed.length;
      if (failed.length)
        toasts.fail(
          t("libraryupdates.partly", { done }) +
            failed.map((r) => `${r.source} (${r.error})`).join("; "),
        );
      else toasts.show(t("libraryupdates.done", { done }));
      open = false;
    } catch (e) {
      toasts.fail(errorText(e));
    } finally {
      applying = false;
    }
  }
</script>

<dialog
  bind:this={dialog}
  onclose={() => (open = false)}
  aria-labelledby="updates-title"
>
  <header>
    <div class="heading">
      <h2 id="updates-title">{t("libraryupdates.title")}</h2>
      <p>{t("libraryupdates.hint")}</p>
    </div>
    <button
      class="btn icon ghost"
      title={t("mapexplorer.close")}
      onclick={() => (open = false)}
    >
      <Icon name="close" size={16} />
    </button>
  </header>

  <div class="body">
    {#if loading}
      <p class="dim">{t("libraryupdates.checking")}</p>
    {:else if loadError}
      <p class="bad">{loadError}</p>
      <button class="btn" onclick={check}>
        {t("onlinelibrary.try_again")}
      </button>
    {:else if updates && !updates.length}
      <p class="dim">{t("libraryupdates.none")}</p>
    {:else if updates}
      <ul>
        {#each updates as u (u.online_path)}
          <li>
            <label>
              <input
                type="checkbox"
                checked={chosen.has(u.online_path)}
                onchange={() => toggle(u.online_path)}
              />
              <span class="name">{u.vendor} {u.model}</span>
              <span class="rev dim">
                {t("libraryupdates.revision", {
                  from: u.local_revision ?? "–",
                  to: u.online_revision,
                })}
              </span>
            </label>
            {#if u.edited}
              <p class="warn">{t("libraryupdates.edited")}</p>
            {/if}
          </li>
        {/each}
      </ul>
      {#if editedPicked.length}
        <p class="warn">
          {t("libraryupdates.edited_chosen", { count: editedPicked.length })}
        </p>
      {/if}
    {/if}
  </div>

  <footer>
    <span class="spacer"></span>
    <button class="btn" onclick={() => (open = false)}>
      {t("state.cancel")}
    </button>
    <button
      class="btn accent"
      disabled={applying || !picked.length}
      aria-busy={applying}
      onclick={apply}
    >
      {t("libraryupdates.apply", { count: picked.length })}
    </button>
  </footer>
</dialog>

<style>
  dialog {
    width: min(620px, calc(100vw - 48px));
    max-height: min(560px, calc(100vh - 80px));
    padding: 0;
    border: 0;
    border-radius: var(--r-xl);
    background: var(--card);
    color: var(--text);
    box-shadow: var(--e3);
    flex-direction: column;
    overflow: hidden;
  }

  dialog[open] {
    display: flex;
    animation: rise 0.22s var(--ease);
  }

  dialog::backdrop {
    background: rgb(0 0 0 / 0.32);
  }

  @keyframes rise {
    from {
      opacity: 0;
      transform: translateY(8px) scale(0.99);
    }
  }

  header {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 16px 16px 10px 20px;
  }

  .heading {
    flex: 1;
    min-width: 0;
  }

  h2 {
    margin: 0;
    font-size: 17px;
    font-weight: 600;
  }

  header p {
    margin: 2px 0 0;
    color: var(--text-2);
    font-size: 13px;
  }

  .body {
    flex: 1;
    overflow: auto;
    padding: 4px 20px 12px;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  li {
    padding: 6px 0;
  }

  label {
    display: flex;
    align-items: baseline;
    gap: 10px;
  }

  .name {
    flex: 1;
    min-width: 0;
  }

  .rev {
    flex: none;
    font-variant-numeric: tabular-nums;
  }

  .warn {
    margin: 2px 0 0 26px;
    font-size: 12px;
    color: var(--warn, var(--text-2));
  }

  .bad {
    color: var(--bad, inherit);
  }

  footer {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 16px 20px;
  }

  .spacer {
    flex: 1;
  }
</style>
