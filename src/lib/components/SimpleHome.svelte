<script lang="ts">
  import type { CleanupOffer, NoOffer } from "#lib/cleanup.ts";
  import { formatBytes } from "#lib/format.ts";
  import { loadBiggestFiles } from "#lib/scan.ts";
  import { loadOld } from "#lib/stale.ts";
  import CleanCard from "./CleanCard.svelte";
  import Icon from "./Icon.svelte";
  import type { View } from "./Sidebar.svelte";

  let {
    offer,
    spare,
    changed,
    onview,
  }: {
    /** What can be cleaned, or why not; undefined while it is being looked for. */
    offer: CleanupOffer | NoOffer | null | undefined;
    /** What the copies of equal files take; null until they are looked for. */
    spare: number | null;
    /** Goes up when something left the scan or became personal, so the sums are counted again. */
    changed: number;
    onview: (view: View) => void;
  } = $props();

  let big = $state<number | null>(null);
  let old = $state<number | null>(null);

  /** What of `things` can go from here. */
  const sum = (things: { bytes: number; refusal: unknown }[]) =>
    things.reduce((bytes, thing) => (thing.refusal ? bytes : bytes + thing.bytes), 0);

  $effect(() => {
    void changed;
    void loadBiggestFiles(null, "", false).then(({ files }) => (big = sum(files)));
    void loadOld(365).then((found) => (old = sum(found?.things ?? [])));
  });

  let rows = $derived<{ view: View; icon: string; title: string; what: string; bytes: number | null; go: string }[]>([
    { view: "files", icon: "bars", title: "Великі файли", what: "Те, що можна прибрати, від 1 ГБ", bytes: big, go: "Переглянути" },
    { view: "old", icon: "clock", title: "Давно не відкривав", what: "Понад рік не чіпав", bytes: old, go: "Переглянути" },
    {
      view: "twins",
      icon: "twins",
      title: "Однакові файли",
      what: "Ті самі файли в кількох місцях",
      bytes: spare,
      go: spare === null ? "Шукати" : "Переглянути",
    },
  ]);
</script>

<CleanCard {offer} onclean={() => onview("clean")} />

<ul class="card">
  {#each rows as row (row.view)}
    <li>
      <span class="icon"><Icon name={row.icon} /></span>
      <span class="text"><strong>{row.title}</strong><span class="quiet">{row.what}</span></span>
      <span class="size">{row.bytes === null ? "" : row.bytes > 0 ? formatBytes(row.bytes) : "немає"}</span>
      <button type="button" class="btn" aria-label="{row.go}: {row.title}" onclick={() => onview(row.view)}>{row.go}</button>
    </li>
  {/each}
</ul>

<style>
  ul {
    list-style: none;
    margin: 0;
    padding: 6px 8px;
  }

  li {
    display: flex;
    align-items: center;
    gap: 16px;
    min-height: 72px;
    padding: 0 12px;
  }

  li + li {
    border-top: 1px solid var(--border);
  }

  .icon {
    width: 40px;
    height: 40px;
    border-radius: 11px;
    display: grid;
    place-items: center;
    flex: none;
    background: var(--fill);
  }

  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  strong,
  .size {
    font-size: 15px;
    font-weight: 600;
  }

  .btn {
    min-width: 132px;
  }
</style>
