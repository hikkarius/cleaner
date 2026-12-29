<script lang="ts">
  let { root, path = $bindable() }: { root: string; path: string[] } = $props();

  function goTo(depth: number) {
    path = path.slice(0, depth);
  }
</script>

{#if path.length > 0}
  <nav aria-label="Шлях" class="crumbs">
    <button type="button" onclick={() => goTo(0)}>{root}</button>
    {#each path as name, i (i)}
      <span aria-hidden="true">›</span>
      <button type="button" onclick={() => goTo(i + 1)} disabled={i === path.length - 1}>{name}</button>
    {/each}
  </nav>
{/if}

<style>
  .crumbs {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
    color: var(--muted);
  }

  button {
    min-height: 44px;
    padding: 0 10px;
    border: 1px solid var(--border);
    border-radius: 8px;
    background: var(--control);
    color: var(--text);
    font: inherit;
    cursor: pointer;
  }

  button:disabled {
    background: transparent;
    border-color: transparent;
    color: var(--text);
    font-weight: 600;
    cursor: default;
  }
</style>
