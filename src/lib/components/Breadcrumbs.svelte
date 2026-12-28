<script lang="ts">
  let { root, path = $bindable() }: { root: string; path: string[] } = $props();

  function goTo(depth: number) {
    path = path.slice(0, depth);
  }
</script>

<nav aria-label="Шлях" class="crumbs">
  <button type="button" onclick={() => goTo(0)} disabled={path.length === 0}>{root}</button>
  {#each path as name, i (i)}
    <span aria-hidden="true">›</span>
    <button type="button" onclick={() => goTo(i + 1)} disabled={i === path.length - 1}>{name}</button>
  {/each}
</nav>

<style>
  .crumbs {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
    color: #9aa3b2;
  }

  button {
    min-height: 44px;
    padding: 0 10px;
    border: 0;
    border-radius: 8px;
    background: #1e232d;
    color: #e8eaf0;
    font: inherit;
    cursor: pointer;
  }

  button:disabled {
    background: transparent;
    color: #e8eaf0;
    font-weight: 600;
    cursor: default;
  }
</style>
