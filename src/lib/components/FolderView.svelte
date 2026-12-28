<script lang="ts">
  import { formatBytes } from "$lib/format";
  import { formatDate, joinPath, loadEntries, type Listing } from "$lib/scan";

  let { root, path = $bindable() }: { root: string; path: string[] } = $props();

  let listing = $state<Listing | null>(null);
  let missing = $state(false);

  $effect(() => {
    const wanted = path;
    loadEntries(wanted).then((result) => {
      if (wanted !== path) return; // the user has already moved on
      listing = result;
      missing = result === null;
    });
  });

  let biggest = $derived(listing?.entries[0]?.bytes ?? 0);

  function open(name: string) {
    path = [...path, name];
  }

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

{#if missing}
  <p class="quiet">Цієї папки вже немає в останньому скануванні.</p>
{:else if listing}
  <p class="quiet">{joinPath(root, path)} · {formatBytes(listing.bytes)}</p>
  {#if listing.entries.length === 0}
    <p class="quiet">Папка порожня.</p>
  {/if}
  <ul class="rows">
    {#each listing.entries as entry (entry.name)}
      <li>
        <span class="bar" style:width="{biggest > 0 ? (entry.bytes / biggest) * 100 : 0}%"></span>
        {#if entry.is_folder}
          <button type="button" class="row" onclick={() => open(entry.name)}>
            <span class="name">Папка · {entry.name}</span>
            <span class="meta">
              {entry.unreadable ? "немає доступу" : `файлів: ${entry.file_count.toLocaleString("uk-UA")}`}
            </span>
            <span class="size">{formatBytes(entry.bytes)}</span>
          </button>
        {:else}
          <div class="row">
            <span class="name">{entry.name}</span>
            <span class="meta">{formatDate(entry.modified) ? `змінено ${formatDate(entry.modified)}` : ""}</span>
            <span class="size">{formatBytes(entry.bytes)}</span>
          </div>
        {/if}
      </li>
    {/each}
  </ul>
  {#if listing.hidden_count > 0}
    <p class="quiet">
      І ще {listing.hidden_count.toLocaleString("uk-UA")} дрібніших записів на {formatBytes(listing.hidden_bytes)}.
    </p>
  {/if}
{:else}
  <p class="quiet">Відкриваю…</p>
{/if}

<style>
  .crumbs {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 4px;
    color: #9aa3b2;
  }

  .crumbs button {
    min-height: 36px;
    padding: 0 10px;
    border: 0;
    border-radius: 8px;
    background: #1e232d;
    color: #e8eaf0;
    font: inherit;
    cursor: pointer;
  }

  .crumbs button:disabled {
    background: transparent;
    color: #e8eaf0;
    font-weight: 600;
    cursor: default;
  }

  .quiet {
    margin: 0;
    color: #9aa3b2;
    font-size: 13px;
  }

  .rows {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  li {
    position: relative;
    border-radius: 8px;
    overflow: hidden;
  }

  .bar {
    position: absolute;
    inset: 0 auto 0 0;
    background: #1f4e52;
  }

  .row {
    position: relative;
    width: 100%;
    min-height: 44px;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto;
    align-items: center;
    gap: 16px;
    padding: 0 12px;
    border: 0;
    background: transparent;
    color: #e8eaf0;
    font: inherit;
    text-align: left;
  }

  button.row {
    cursor: pointer;
  }

  button.row:hover {
    background: rgba(255, 255, 255, 0.04);
  }

  .name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .meta {
    color: #9aa3b2;
    font-size: 13px;
  }

  .size {
    font-weight: 600;
    min-width: 72px;
    text-align: right;
  }
</style>
