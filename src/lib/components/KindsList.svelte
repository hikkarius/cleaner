<script lang="ts">
  import { CATEGORIES, type Category } from "#lib/categories.ts";
  import type { Drive } from "#lib/drives.ts";
  import { formatBytes } from "#lib/format.ts";
  import { unseenBytes } from "#lib/overview.ts";
  import { formatDuration, type ScanSummary } from "#lib/scan.ts";
  import Icon from "./Icon.svelte";

  let {
    drive,
    summary,
    moved,
    oncategory,
  }: {
    drive: Drive;
    summary: ScanSummary;
    /** What went to the Recycle Bin since the scan: still taken, but no longer in its groups. */
    moved: number;
    oncategory: (category: Category) => void;
  } = $props();

  /** Less than this unseen is not worth a line: the drive changes while it is read. */
  const WORTH_SAYING = 1024 ** 3;

  let biggest = $derived(summary.categories[0]?.bytes ?? 0);
  let unseen = $derived(unseenBytes(drive, summary.categories) - moved);
</script>

{#if summary.categories.length === 0}
  <p class="quiet">Тут нічого не займає місця.</p>
{:else}
  <ul class="list card" aria-label="Що займає місце">
    {#each summary.categories as total (total.category)}
      <li style:--colour="var(--{total.category})">
        <button type="button" onclick={() => oncategory(total.category)}>
          <span class="icon"><Icon name={CATEGORIES[total.category].icon} /></span>
          <span class="name">{CATEGORIES[total.category].label}</span>
          <span class="track" aria-hidden="true"><i style:width="{(total.bytes / biggest) * 100}%"></i></span>
          <span class="size">{formatBytes(total.bytes)}</span>
          <span class="chevron"><Icon name="chevron" size={18} /></span>
        </button>
      </li>
    {/each}
  </ul>
{/if}
<p class="quiet">
  Прочитано {summary.file_count.toLocaleString("uk-UA")} файлів за {formatDuration(summary.elapsed_ms)}.
  {#if summary.in_cloud > 0}Лише в хмарі, не на диску: {formatBytes(summary.in_cloud)}.{/if}
  {#if unseen >= WORTH_SAYING}
    Ще {formatBytes(unseen)} зайнято системними папками, яких програма не бачить.{summary.method === "walk"
      ? " Їх показує швидкий режим."
      : ""}
  {/if}
</p>

<style>
  p {
    margin: 0;
  }

  .icon {
    width: 36px;
    height: 36px;
    border-radius: 11px;
    display: grid;
    place-items: center;
    flex: none;
  }

  .list {
    list-style: none;
    margin: 0;
    padding: 6px 8px;
  }

  li + li {
    border-top: 1px solid var(--border);
  }

  li button {
    width: 100%;
    min-height: 48px;
    padding: 0 12px;
    display: flex;
    align-items: center;
    gap: 14px;
    border: 0;
    border-radius: 9px;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  li button:hover {
    background: var(--hover);
  }

  li .icon {
    background: color-mix(in srgb, var(--colour) var(--icon-share), transparent);
  }

  .name {
    width: 190px;
    font-weight: 600;
  }

  .track {
    flex: 1;
    height: 8px;
    border-radius: 5px;
    background: var(--track);
    overflow: hidden;
  }

  .track i {
    display: block;
    height: 100%;
    border-radius: 5px;
    background: var(--colour);
  }

  .size {
    width: 72px;
    text-align: right;
    font-weight: 600;
  }

  .chevron {
    display: grid;
    color: var(--muted);
  }
</style>
