<script lang="ts">
  import { formatBytes } from "$lib/format";
  import { loadEntries, type Listing } from "$lib/scan";
  import { squarify } from "$lib/treemap";
  import Breadcrumbs from "./Breadcrumbs.svelte";

  let { root, path = $bindable() }: { root: string; path: string[] } = $props();

  /** Folder colours, told apart by lightness as well as hue; files share one quieter colour. */
  const FOLDER_COLOURS = ["#1f4e52", "#3b3363", "#22406b", "#5a4320", "#4a2f45", "#2f4a2a"];
  const FILE_COLOUR = "#2a2f3a";
  const REST_COLOUR = "#20242c";

  type Piece = { key: string; name: string; bytes: number; folder: boolean; open: boolean; colour: string };

  let listing = $state<Listing | null>(null);
  let missing = $state(false);
  let width = $state(0);
  let height = $state(0);

  $effect(() => {
    const wanted = path;
    loadEntries(wanted).then((result) => {
      if (wanted !== path) return; // the user has already moved on
      listing = result;
      missing = result === null;
    });
  });

  let tiles = $derived.by(() => {
    if (!listing) return [];
    const pieces: { value: number; item: Piece }[] = listing.entries.map((e, i) => ({
      value: e.bytes,
      item: {
        key: `entry:${e.name}`,
        name: e.name,
        bytes: e.bytes,
        folder: e.is_folder,
        open: e.is_folder && !e.unreadable,
        colour: e.is_folder ? FOLDER_COLOURS[i % FOLDER_COLOURS.length] : FILE_COLOUR,
      },
    }));
    if (listing.hidden_bytes > 0) {
      const name = `Ще ${listing.hidden_count.toLocaleString("uk-UA")} дрібних`;
      pieces.push({
        value: listing.hidden_bytes,
        item: { key: "rest", name, bytes: listing.hidden_bytes, folder: false, open: false, colour: REST_COLOUR },
      });
    }
    return squarify(pieces, { x: 0, y: 0, w: width, h: height }).map((tile) => ({
      ...tile,
      label: `${tile.item.folder ? "Папка " : ""}${tile.item.name}, ${formatBytes(tile.item.bytes)}`,
      roomy: tile.w >= 72 && tile.h >= 52,
    }));
  });

  function open(name: string) {
    path = [...path, name];
  }
</script>

<Breadcrumbs {root} bind:path />

{#if missing}
  <p class="quiet">Цієї папки вже немає в останньому скануванні.</p>
{:else if listing && listing.bytes === 0}
  <p class="quiet">Тут нічого не займає місця.</p>
{:else}
  <div class="map" bind:clientWidth={width} bind:clientHeight={height}>
    {#each tiles as tile (tile.item.key)}
      {#if tile.item.open}
        <button
          type="button"
          class={["tile", { roomy: tile.roomy }]}
          style:left="{tile.x}px"
          style:top="{tile.y}px"
          style:width="{tile.w}px"
          style:height="{tile.h}px"
          style:background={tile.item.colour}
          aria-label={tile.label}
          title={tile.label}
          onclick={() => open(tile.item.name)}
        >
          {#if tile.roomy}<span class="name">{tile.item.name}</span><span class="size">{formatBytes(tile.item.bytes)}</span>{/if}
        </button>
      {:else}
        <div
          class={["tile", { roomy: tile.roomy }]}
          role="img"
          style:left="{tile.x}px"
          style:top="{tile.y}px"
          style:width="{tile.w}px"
          style:height="{tile.h}px"
          style:background={tile.item.colour}
          aria-label={tile.label}
          title={tile.label}
        >
          {#if tile.roomy}<span class="name">{tile.item.name}</span><span class="size">{formatBytes(tile.item.bytes)}</span>{/if}
        </div>
      {/if}
    {/each}
  </div>
  <p class="quiet">Більший прямокутник — більше місця. Клік по папці відкриває її.</p>
{/if}

<style>
  .map {
    position: relative;
    height: 420px;
    border-radius: 10px;
    overflow: hidden;
    background: #13161c;
  }

  .tile {
    position: absolute;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
    padding: 0;
    border: 0;
    /* An edge that takes no space, so even a 1 px tile keeps exactly its own slot. */
    box-shadow: inset 0 0 0 1px #0e1014;
    border-radius: 4px;
    color: #e8eaf0;
    font: inherit;
    text-align: left;
    overflow: hidden;
  }

  .tile.roomy {
    padding: 8px 10px;
  }

  button.tile {
    cursor: pointer;
  }

  button.tile:hover,
  button.tile:focus-visible {
    outline: 2px solid #2dd4bf;
    outline-offset: -2px;
  }

  .name {
    max-width: 100%;
    font-weight: 600;
    font-size: 13px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .size {
    font-size: 12px;
    color: #c8cdd6;
  }

  .quiet {
    margin: 0;
    color: #9aa3b2;
    font-size: 13px;
  }
</style>
