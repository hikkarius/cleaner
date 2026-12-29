<script lang="ts">
  import { CATEGORIES, type Category } from "$lib/categories";
  import { formatBytes } from "$lib/format";
  import { joinPath, loadBiggestFiles, type FileHit } from "$lib/scan";
  import { openedLine } from "$lib/opened";
  import SafetyMark from "./SafetyMark.svelte";

  let {
    root,
    categories,
    category = $bindable(),
    onopen,
  }: {
    root: string;
    /** The groups that have files, biggest first. */
    categories: Category[];
    /** The group shown now; null shows them all. */
    category: Category | null;
    onopen: (folders: string[]) => void;
  } = $props();

  let files = $state<FileHit[] | null>(null);
  const now = Date.now() / 1000;

  $effect(() => {
    const wanted = category;
    files = null;
    loadBiggestFiles(wanted).then((result) => {
      if (wanted === category) files = result; // else the person has already chosen another group
    });
  });
</script>

<div class="filter" role="group" aria-label="Що показати">
  <button type="button" aria-pressed={category === null} onclick={() => (category = null)}>Усе</button>
  {#each categories as item (item)}
    <button type="button" aria-pressed={category === item} onclick={() => (category = item)}>{CATEGORIES[item].label}</button>
  {/each}
</div>

{#if files === null}
  <p class="quiet">Шукаю найбільші файли…</p>
{:else if files.length === 0}
  <p class="quiet">Файлів не знайдено.</p>
{:else}
  <ol class="rows card">
    {#each files as file, i (i)}
      <li>
        <button type="button" class="row" onclick={() => onopen(file.folders)} title="Відкрити папку цього файлу">
          <span class="text">
            <span class="name">{file.name}</span>
            <span class="where">{joinPath(root, file.folders)}{openedLine(file.opened, file.modified, now) ? ` · ${openedLine(file.opened, file.modified, now)}` : ""}</span>
            <span class="where">{file.class.what}</span>
          </span>
          <span class="end">
            <SafetyMark of={file.class} />
            <span class="size">{formatBytes(file.bytes)}</span>
          </span>
        </button>
      </li>
    {/each}
  </ol>
{/if}

<style>
  .filter {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .filter button {
    min-height: 40px;
    padding: 0 16px;
    border: 1px solid var(--border);
    border-radius: 999px;
    background: var(--control);
    color: var(--text);
    font: inherit;
    cursor: pointer;
  }

  .filter button[aria-pressed="true"] {
    border-color: transparent;
    background: var(--accent);
    color: var(--on-accent);
    font-weight: 600;
  }

  .rows {
    list-style: none;
    margin: 0;
    padding: 8px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .row {
    width: 100%;
    min-height: 52px;
    box-sizing: border-box;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 6px 12px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .row:hover {
    background: var(--hover);
  }

  .text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
  }

  .name,
  .where {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .where {
    color: var(--muted);
    font-size: 12px;
  }

  .end {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-shrink: 0;
  }

  .size {
    font-weight: 600;
    min-width: 72px;
    text-align: right;
  }
</style>
