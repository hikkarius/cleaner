<script lang="ts">
  import { NAMES, type View } from "#lib/views.ts";

  let { views, view, busy, onview }: { views: View[]; view: View; busy: boolean; onview: (view: View) => void } = $props();
</script>

<div role="group" aria-label="Вкладки">
  {#each views as tab (tab)}
    <button type="button" disabled={busy} aria-current={tab === view ? "page" : undefined} onclick={() => onview(tab)}>{NAMES[tab]}</button>
  {/each}
</div>

<style>
  div {
    display: flex;
    gap: 8px;
    border-bottom: 1px solid var(--border);
  }

  button {
    min-height: 44px;
    padding: 0 12px;
    border: 0;
    border-radius: 9px 9px 0 0;
    background: none;
    color: var(--muted);
    font: inherit;
    font-size: 15px;
    cursor: pointer;
  }

  button:hover:not(:disabled) {
    background: var(--hover);
    color: var(--text);
  }

  button[aria-current] {
    color: var(--text);
    font-weight: 600;
    box-shadow: 0 2px 0 var(--accent);
  }

  button:disabled:not([aria-current]) {
    opacity: 0.5;
    cursor: default;
  }
</style>
