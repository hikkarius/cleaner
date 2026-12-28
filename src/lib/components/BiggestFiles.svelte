<script lang="ts">
  import { formatBytes } from "$lib/format";
  import { joinPath, loadBiggestFiles, type FileHit } from "$lib/scan";
  import { openedLine } from "$lib/opened";
  import SafetyMark from "./SafetyMark.svelte";

  let { root, onopen }: { root: string; onopen: (folders: string[]) => void } = $props();

  let files = $state<FileHit[] | null>(null);
  const now = Date.now() / 1000;

  $effect(() => {
    loadBiggestFiles().then((result) => (files = result));
  });
</script>

{#if files === null}
  <p class="quiet">Шукаю найбільші файли…</p>
{:else if files.length === 0}
  <p class="quiet">Файлів не знайдено.</p>
{:else}
  <ol class="rows">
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
    color: #e8eaf0;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .row:hover {
    background: rgba(255, 255, 255, 0.04);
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
    color: #9aa3b2;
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
