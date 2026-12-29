<script lang="ts">
  import { formatBytes } from "#lib/format.ts";
  import { cloudNote, joinPath, loadEntries, type Entry, type Listing } from "#lib/scan.ts";
  import { folderOpenedLine, openedLine } from "#lib/opened.ts";
  import type { At, Target } from "#lib/pick.ts";
  import Breadcrumbs from "./Breadcrumbs.svelte";
  import MoreButton from "./MoreButton.svelte";
  import SafetyMark from "./SafetyMark.svelte";

  let {
    root,
    path = $bindable(),
    removed,
    onmenu,
  }: {
    root: string;
    path: string[];
    /** Goes up when something left the scan, so the list is read again. */
    removed: number;
    onmenu: (target: Target, at: At) => void;
  } = $props();

  let listing = $state<Listing | null>(null);
  let missing = $state(false);

  $effect(() => {
    const wanted = path;
    void removed;
    void loadEntries(wanted).then((result) => {
      if (wanted !== path) return; // the user has already moved on
      listing = result;
      missing = result === null;
    });
  });

  let biggest = $derived(listing?.entries[0]?.bytes ?? 0);
  const now = Date.now() / 1000;

  function menu(entry: Entry, at: At) {
    const { name, is_folder, bytes, refusal } = entry;
    onmenu({ folders: path, name, is_folder, bytes, refusal, what: entry.class.what }, at);
  }

  function open(name: string) {
    path = [...path, name];
  }
</script>

<Breadcrumbs {root} bind:path />

{#if missing}
  <p class="quiet">Цієї папки вже немає в останньому скануванні.</p>
{:else if listing}
  <p class="quiet">{joinPath(root, path)} · {formatBytes(listing.bytes)}</p>
  {#if listing.entries.length === 0}
    <p class="quiet">Папка порожня.</p>
  {/if}
  <ul class="rows card">
    {#each listing.entries as entry (entry.name)}
      <li
        oncontextmenu={(event) => {
          event.preventDefault();
          menu(entry, { x: event.clientX, y: event.clientY });
        }}
      >
        <span class="bar" style:width="{biggest > 0 ? (entry.bytes / biggest) * 100 : 0}%"></span>
        {#if entry.is_folder && entry.unreadable}
          <div class="row">
            <span class="text"><span class="name">Папка · {entry.name}</span><span class="what">{entry.class.what}</span></span>
            <span class="meta">немає доступу</span>
            <SafetyMark of={entry.class} />
            <span class="size">{formatBytes(entry.bytes)}</span>
          </div>
        {:else if entry.is_folder}
          <button type="button" class="row" onclick={() => open(entry.name)}>
            <span class="text"><span class="name">Папка · {entry.name}</span><span class="what">{entry.class.what}</span></span>
            <span class="meta">
              файлів: {entry.file_count.toLocaleString("uk-UA")}{entry.opened ? ` · ${folderOpenedLine(entry.opened, now)}` : ""}{entry.in_cloud > 0 ? ` · ${cloudNote(entry)}` : ""}
            </span>
            <SafetyMark of={entry.class} />
            <span class="size">{formatBytes(entry.bytes)}</span>
          </button>
        {:else}
          <div class="row">
            <span class="text"><span class="name">{entry.name}</span><span class="what">{entry.class.what}</span></span>
            <span class="meta">{[cloudNote(entry), openedLine(entry.opened, entry.modified, now)].filter(Boolean).join(" · ")}</span>
            <SafetyMark of={entry.class} />
            <span class="size">{formatBytes(entry.bytes)}</span>
          </div>
        {/if}
        <MoreButton name={entry.name} onopen={(at) => menu(entry, at)} />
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
  .rows {
    list-style: none;
    margin: 0;
    padding: 8px;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  li {
    position: relative;
    display: flex;
    align-items: center;
    border-radius: 8px;
    overflow: hidden;
  }

  .bar {
    position: absolute;
    inset: 0 auto 0 0;
    background: var(--fill);
  }

  .row {
    position: relative;
    flex: 1;
    min-width: 0;
    min-height: 52px;
    box-sizing: border-box;
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto auto auto;
    align-items: center;
    gap: 16px;
    padding: 0 12px;
    border: 0;
    background: transparent;
    color: var(--text);
    font: inherit;
    text-align: left;
  }

  button.row {
    cursor: pointer;
  }

  button.row:hover {
    background: var(--hover);
  }

  .text {
    display: flex;
    flex-direction: column;
    gap: 2px;
    min-width: 0;
    padding: 6px 0;
  }

  .name,
  .what {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .what {
    color: var(--muted);
    font-size: 12px;
  }

  .meta {
    color: var(--muted);
    font-size: 13px;
  }

  .size {
    font-weight: 600;
    min-width: 72px;
    text-align: right;
  }
</style>
