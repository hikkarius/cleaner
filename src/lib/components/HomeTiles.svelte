<script module lang="ts">
  type Sum = { count: number; bytes: number };
  type Sums = { big: Sum | null; old: Sum | null; games: (Sum & { played: number | null }) | null };

  /** The sums of a scan, so they are there at once when the person comes back. */
  let kept: { scan: string; sums: Sums } | null = null;
</script>

<script lang="ts">
  import { untrack } from "svelte";
  import { count, formatBytes } from "#lib/format.ts";
  import { loadBiggestFiles } from "#lib/scan.ts";
  import { formatAgo } from "#lib/opened.ts";
  import { loadPrograms } from "#lib/programs.ts";
  import { loadOld } from "#lib/stale.ts";
  import Icon from "./Icon.svelte";
  import { MORE, SCREENS, type View } from "#lib/views.ts";

  let {
    scan,
    spare,
    changed,
    onview,
  }: {
    /** Which scan the sums are of. */
    scan: string;
    /** What the copies of equal files take; null until they are looked for. */
    spare: number | null;
    /** Goes up when something left the scan or became personal, so the sums are counted again. */
    changed: number;
    onview: (view: View) => void;
  } = $props();

  // The tiles are made anew for each scan.
  const before = untrack(() => (kept?.scan === scan ? kept.sums : null));
  const sums = $state<Sums>(before ?? { big: null, old: null, games: null });
  kept = { scan: untrack(() => scan), sums };

  /** The same things as in the list behind the button, whether or not they can go from here. */
  const sum = (things: { bytes: number }[]): Sum => ({
    count: things.length,
    bytes: things.reduce((bytes, thing) => bytes + thing.bytes, 0),
  });
  const files = (of: Sum | null) => (of?.count ? `${count(of.count, "файл", "файли", "файлів")} від 1 ГБ` : "Від 1 ГБ");
  const things = (of: Sum | null) =>
    of?.count ? `${count(of.count, "річ", "речі", "речей")}, яких понад рік не чіпав` : "Понад рік не чіпав";

  const played = (of: Sums["games"]) => {
    if (!of?.count) return "Скільки займають і коли запускав";
    const games = count(of.count, "гра", "гри", "ігор");
    if (of.played === null) return games;
    return `${games}, ${of.count > 1 ? "найдавніше грав" : "востаннє грав"} ${formatAgo(of.played, Date.now() / 1000)}`;
  };

  void loadPrograms().then((found) => {
    const all = found?.list ?? [];
    const own = all.filter((program) => program.is_game);
    const times = own.flatMap(({ started }) => started ?? []);
    sums.games = { count: own.length, bytes: sum(all).bytes, played: times.length > 0 ? Math.min(...times) : null };
  });

  $effect(() => {
    void changed;
    void loadBiggestFiles(null, "", false).then(({ files }) => (sums.big = sum(files)));
    void loadOld(365).then((found) => (sums.old = sum(found?.things ?? [])));
  });

  let rows = $derived<{ view: Exclude<View, "home">; icon: string; what: string; bytes: number | null }[]>([
    { view: "files", icon: "bars", what: files(sums.big), bytes: sums.big?.bytes ?? null },
    { view: "old", icon: "clock", what: things(sums.old), bytes: sums.old?.bytes ?? null },
    { view: "programs", icon: "game", what: played(sums.games), bytes: sums.games?.bytes ?? null },
    {
      view: "twins",
      icon: "twins",
      what: spare === null ? "Натисни, щоб пошукати" : "Зайві копії",
      bytes: spare,
    },
  ]);
</script>

<h2 class="quiet">Подивитися самому</h2>
<ul>
  {#each rows as row (row.view)}
    <li>
      <button type="button" onclick={() => onview(row.view)}>
        <span class="mark"><Icon name={row.icon} size={22} /></span>
        <span class="text"><strong>{SCREENS[row.view].name}</strong><span class="quiet">{row.what}</span></span>
        <span class="size">{row.bytes === null ? "" : row.bytes > 0 ? formatBytes(row.bytes) : "немає"}</span>
        <span class="mark"><Icon name="chevron" size={18} /></span>
      </button>
    </li>
  {/each}
</ul>
<h2 class="quiet">Ще</h2>
<ul class="more">
  {#each MORE as { view, icon } (view)}
    <li><button type="button" onclick={() => onview(view)}><span class="mark"><Icon name={icon} /></span>{SCREENS[view].name}</button></li>
  {/each}
</ul>

<style>
  h2 {
    margin: 0 4px -6px;
    font-weight: 400;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }

  button {
    width: 100%;
    min-height: 86px;
    padding: 0 20px;
    display: flex;
    align-items: center;
    gap: 16px;
    border: 0;
    border-radius: 14px;
    background: var(--card);
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  button:hover {
    background: linear-gradient(var(--hover), var(--hover)) var(--card);
  }

  .more {
    grid-template-columns: repeat(4, 1fr);
  }

  .more button {
    min-height: 56px;
    padding: 0 16px;
    gap: 12px;
    border: 1px solid var(--border);
    border-radius: 12px;
    background: none;
    font-weight: 600;
  }

  .more button:hover {
    background: var(--hover);
  }

  .mark {
    display: grid;
    color: var(--muted);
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

  .size {
    white-space: nowrap;
  }
</style>
