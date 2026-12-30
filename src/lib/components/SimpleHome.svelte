<script lang="ts">
  import type { CleanupOffer, NoOffer } from "#lib/cleanup.ts";
  import { count, formatBytes } from "#lib/format.ts";
  import { loadBiggestFiles } from "#lib/scan.ts";
  import { loadPrograms } from "#lib/programs.ts";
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

  type Sum = { count: number; bytes: number };
  let big = $state<Sum | null>(null);
  let old = $state<Sum | null>(null);
  let games = $state<Sum | null>(null);

  /** The same things as in the list behind the button, whether or not they can go from here. */
  const sum = (things: { bytes: number }[]): Sum => ({
    count: things.length,
    bytes: things.reduce((bytes, thing) => bytes + thing.bytes, 0),
  });
  const files = (of: Sum | null) => (of?.count ? `${count(of.count, "файл", "файли", "файлів")} від 1 ГБ` : "Від 1 ГБ");
  const things = (of: Sum | null) =>
    of?.count ? `${count(of.count, "річ", "речі", "речей")}, яких понад рік не чіпав` : "Понад рік не чіпав";

  const played = (of: Sum | null) => (of?.count ? `${count(of.count, "гра", "гри", "ігор")} і коли ти в них грав` : "Скільки займають і коли запускав");

  void loadPrograms().then((found) => {
    const all = found?.list ?? [];
    const own = all.filter((program) => program.is_game);
    games = { count: own.length, bytes: sum(all).bytes };
  });

  $effect(() => {
    void changed;
    void loadBiggestFiles(null, "", false).then(({ files }) => (big = sum(files)));
    void loadOld(365).then((found) => (old = sum(found?.things ?? [])));
  });

  let rows = $derived<{ view: View; icon: string; title: string; what: string; bytes: number | null; go: string }[]>([
    { view: "files", icon: "bars", title: "Великі файли", what: files(big), bytes: big?.bytes ?? null, go: "Переглянути" },
    { view: "old", icon: "clock", title: "Давно не відкривав", what: things(old), bytes: old?.bytes ?? null, go: "Переглянути" },
    { view: "programs", icon: "game", title: "Ігри й програми", what: played(games), bytes: games?.bytes ?? null, go: "Переглянути" },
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
