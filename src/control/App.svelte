<script lang="ts">
  import { onMount } from "svelte";
  import AudioTab from "./AudioTab.svelte";
  import DisplayTab from "./DisplayTab.svelte";
  import DollsTab from "./DollsTab.svelte";
  import Icon from "./Icon.svelte";
  import Preview from "./Preview.svelte";
  import UpdateBanner from "./UpdateBanner.svelte";
  import { app, fail, init, redo, undo } from "./store.svelte";

  const tabs = [
    ["dolls", "Dolls"],
    ["audio", "Audio"],
    ["display", "Display"],
  ] as const;

  const problem = $derived(app.error ?? app.runtime.displayError ?? app.runtime.audioError);

  onMount(() => {
    init().catch(fail);
  });

  /** Ctrl+Z 되돌리기, Ctrl+Shift+Z / Ctrl+Y 다시 하기. 글자 칸에서는 그 칸의 되돌리기를 쓴다. */
  function onKey(e: KeyboardEvent) {
    if (!(e.ctrlKey || e.metaKey) || e.altKey) return;
    const t = e.target as HTMLElement | null;
    if (t?.closest("textarea, [contenteditable], input:not([type=range]):not([type=checkbox]):not([type=color])")) return;
    const k = e.key.toLowerCase();
    if (k === "z" && !e.shiftKey) {
      e.preventDefault();
      void undo();
    } else if ((k === "z" && e.shiftKey) || k === "y") {
      e.preventDefault();
      void redo();
    }
  }
</script>

<svelte:window onkeydown={onKey} />

{#if app.cfg}
  <main>
    <section class="preview"><Preview /></section>
    <div class="tabs" role="tablist">
      {#each tabs as [id, label]}
        <button role="tab" aria-selected={app.tab === id} class:on={app.tab === id} onclick={() => (app.tab = id)}>{label}</button>
      {/each}
      <span class="spacer"></span>
      <button class="hist" aria-label="Undo" title="Undo (Ctrl+Z)" disabled={!app.runtime.canUndo} onclick={() => undo()}><Icon name="undo" /></button>
      <button class="hist" aria-label="Redo" title="Redo (Ctrl+Shift+Z)" disabled={!app.runtime.canRedo} onclick={() => redo()}><Icon name="redo" /></button>
    </div>
    <section class="panel">
      {#if app.tab === "dolls"}
        <DollsTab />
      {:else if app.tab === "audio"}
        <AudioTab />
      {:else}
        <DisplayTab />
      {/if}
    </section>
    <div class="notices">
      <UpdateBanner />
      {#if app.notice}
        <div class="notice" role="status">
          <span>{app.notice.text}</span>
          <button onclick={() => undo()}><Icon name="undo" />Undo</button>
          <button class="x" aria-label="Close" onclick={() => (app.notice = null)}><Icon name="x" /></button>
        </div>
      {/if}
      {#if problem}
        <div class="error" role="alert">
          <span>{problem}</span>
          {#if app.error}
            <button aria-label="Close" onclick={() => (app.error = null)}><Icon name="x" /></button>
          {/if}
        </div>
      {/if}
    </div>
  </main>
{/if}

<style>
  main {
    height: 100%;
    display: grid;
    grid-template-rows: minmax(160px, 44%) auto 1fr auto;
    gap: 10px;
    padding: 12px;
  }
  .preview {
    min-height: 0;
  }
  .tabs {
    display: flex;
    gap: 6px;
  }
  .tabs button {
    border-color: transparent;
    background: none;
    color: var(--dim);
    padding: 6px 14px;
  }
  .tabs .spacer {
    flex: 1;
  }
  .tabs button.hist {
    padding: 6px 8px;
  }
  .notice {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 6px 8px 6px 12px;
    border-radius: 10px;
    background: var(--raised);
    border: 1px solid var(--line);
    animation: rise 0.18s ease-out;
  }
  .notice span {
    flex: 1;
  }
  .notice .x {
    padding: 2px;
    background: none;
    border: 0;
  }
  .tabs button.on {
    background: var(--raised);
    color: var(--text);
    border-color: var(--line);
  }
  .panel > :global(*) {
    animation: rise 0.18s ease-out;
  }
  .panel {
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 2px;
  }
  .notices {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .notices:empty {
    display: none;
  }
  .error {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 12px;
    border-radius: 10px;
    background: #3a2226;
    border: 1px solid #6b3138;
    color: #ffc9cd;
    user-select: text;
    -webkit-user-select: text;
  }
  .error span {
    flex: 1;
    white-space: pre-line;
  }
  .error button {
    padding: 2px;
    background: none;
    border: 0;
  }
</style>
