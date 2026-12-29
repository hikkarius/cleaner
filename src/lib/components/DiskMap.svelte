<script lang="ts">
  import { formatBytes } from "#lib/format.ts";
  import { loadEntries, type Entry, type Listing } from "#lib/scan.ts";
  import { squarify } from "#lib/treemap.ts";
  import type { At, Target } from "#lib/pick.ts";
  import Breadcrumbs from "./Breadcrumbs.svelte";
  import { CATEGORIES, categoryOf, type Category } from "#lib/categories.ts";
  import { SAFETY_LABELS } from "#lib/classes.ts";

  let {
    root,
    path = $bindable(),
    removed,
    onmenu,
  }: {
    root: string;
    path: string[];
    /** Goes up when something left the scan, so the map is drawn again. */
    removed: number;
    onmenu: (target: Target, at: At) => void;
  } = $props();

  type Piece = { key: string; name: string; bytes: number; folder: boolean; open: boolean; /** The CSS variable of its colour. */ colour: Category | "rest"; about: string; /** What the tile shows; none for the small ones together. */ entry: Entry | null };

  let listing = $state<Listing | null>(null);
  let missing = $state(false);
  let width = $state(0);
  let height = $state(0);

  $effect(() => {
    const wanted = path;
    void removed;
    void loadEntries(wanted).then((result) => {
      if (wanted !== path) return; // the user has already moved on
      listing = result;
      missing = result === null;
    });
  });

  let tiles = $derived.by(() => {
    if (!listing) return [];
    const pieces: { value: number; item: Piece }[] = listing.entries.map((e) => ({
      value: e.bytes,
      item: {
        key: `entry:${e.name}`,
        name: e.name,
        bytes: e.bytes,
        folder: e.is_folder,
        open: e.is_folder && !e.unreadable,
        colour: categoryOf(e.class.kind),
        about: `${e.class.what} Позначка: ${SAFETY_LABELS[e.class.safety]}.`,
        entry: e,
      },
    }));
    if (listing.hidden_bytes > 0) {
      const name = `Ще ${listing.hidden_count.toLocaleString("uk-UA")} дрібних`;
      pieces.push({
        value: listing.hidden_bytes,
        item: { key: "rest", name, bytes: listing.hidden_bytes, folder: false, open: false, colour: "rest", about: "", entry: null },
      });
    }
    return squarify(pieces, { x: 0, y: 0, w: width, h: height }).map((tile) => ({
      ...tile,
      label: `${tile.item.folder ? "Папка " : ""}${tile.item.name}, ${formatBytes(tile.item.bytes)}. ${tile.item.about}`.trim(),
      roomy: tile.w >= 72 && tile.h >= 52,
    }));
  });

  /** The groups on screen now, biggest first, for the legend. */
  let legend = $derived.by(() => {
    const totals = new Map<Category, number>();
    for (const e of listing?.entries ?? []) {
      const category = categoryOf(e.class.kind);
      totals.set(category, (totals.get(category) ?? 0) + e.bytes);
    }
    const groups: { colour: Category | "rest"; label: string }[] = [...totals]
      .sort((a, b) => b[1] - a[1])
      .map(([category]) => ({ colour: category, label: CATEGORIES[category].label }));
    if ((listing?.hidden_bytes ?? 0) > 0) groups.push({ colour: "rest", label: "Дрібні записи разом" });
    return groups;
  });

  function menu(event: MouseEvent, entry: Entry | null) {
    if (!entry) return;
    event.preventDefault();
    const { name, is_folder, bytes, refusal } = entry;
    const at = { x: event.clientX, y: event.clientY };
    onmenu({ folders: path, name, is_folder, bytes, refusal, what: entry.class.what }, at);
  }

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
          style:--colour="var(--{tile.item.colour})"
          aria-label={tile.label}
          title={tile.label}
          onclick={() => open(tile.item.name)}
          oncontextmenu={(event) => menu(event, tile.item.entry)}
        >
          {#if tile.roomy}<span class="name">{tile.item.name}</span><span class="size">{formatBytes(tile.item.bytes)}</span>{/if}
        </button>
      {:else}
        <div
          class={["tile", { roomy: tile.roomy }]}
          role="img"
          oncontextmenu={(event) => menu(event, tile.item.entry)}
          style:left="{tile.x}px"
          style:top="{tile.y}px"
          style:width="{tile.w}px"
          style:height="{tile.h}px"
          style:--colour="var(--{tile.item.colour})"
          aria-label={tile.label}
          title={tile.label}
        >
          {#if tile.roomy}<span class="name">{tile.item.name}</span><span class="size">{formatBytes(tile.item.bytes)}</span>{/if}
        </div>
      {/if}
    {/each}
  </div>
  {#if legend.length > 0}
    <ul class="legend" aria-label="Кольори карти">
      {#each legend as group (group.colour)}
        <li><span class="swatch" style:--colour="var(--{group.colour})" aria-hidden="true"></span>{group.label}</li>
      {/each}
    </ul>
  {/if}
  <p class="quiet">Більший прямокутник — більше місця. Колір каже, що це. Клік по папці відкриває її, права кнопка миші — дії.</p>
{/if}

<style>
  .map {
    position: relative;
    flex: 1;
    min-height: 420px;
    border-radius: 10px;
    overflow: hidden;
    background: var(--bg);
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
    box-shadow: inset 0 0 0 1px var(--bg);
    border-radius: 6px;
    background: color-mix(in srgb, var(--colour) var(--tile-share), var(--tile-base));
    color: var(--text);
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
    outline: 2px solid var(--accent);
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
  }

  .legend {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 6px 16px;
    color: var(--muted);
    font-size: 13px;
  }

  .legend li {
    display: flex;
    align-items: center;
    gap: 6px;
  }

  .swatch {
    width: 12px;
    height: 12px;
    border-radius: 3px;
    background: color-mix(in srgb, var(--colour) var(--tile-share), var(--tile-base));
  }
</style>
