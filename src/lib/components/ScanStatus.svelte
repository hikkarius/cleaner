<script lang="ts">
  import { formatBytes } from "#lib/format.ts";
  import { leftLine, outlook, type LastScan } from "#lib/last-scan.ts";
  import type { ScanProgress } from "#lib/scan.ts";

  let {
    root,
    progress,
    fast,
    stopping,
    last,
    since,
  }: {
    root: string;
    progress: ScanProgress | null;
    /** Whether the program has administrator rights, so a whole drive is read from its table. */
    fast: boolean;
    stopping: boolean;
    /** The scan before this one, to tell how long it will take. */
    last: LastScan | null;
    /** When this scan began, as `Date.now()`. */
    since: number;
  } = $props();

  let now = $state(Date.now());
  $effect(() => {
    const ticking = setInterval(() => (now = Date.now()), 500);
    return () => clearInterval(ticking);
  });

  let ahead = $derived(outlook(last, progress, fast, now - since));
</script>

<section class="card" aria-label="Сканування {root}">
  <h2>{stopping ? "Зупиняю…" : `Дивлюся, що займає ${root}`}</h2>
  {#if ahead}
    <progress aria-label="Скільки проскановано" max="1" value={ahead.share}></progress>
  {:else}
    <div class="running" aria-hidden="true"></div>
  {/if}
  <p>
    {#if ahead?.seconds != null && !stopping}<strong>{leftLine(ahead.seconds)}</strong> ·{/if}
    {formatBytes(progress?.bytes ?? 0)} · файлів: {(progress?.files ?? 0).toLocaleString("uk-UA")} · папок:
    {(progress?.folders ?? 0).toLocaleString("uk-UA")}
  </p>
  <p class="quiet">
    {fast && (progress?.files ?? 0) === 0
      ? "Читаю таблицю файлів диска. Зупинити можна, щойно з'являться перші файли."
      : "Програма лише читає: нічого не змінює і не видаляє."}
  </p>
</section>

<style>
  section {
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  h2,
  p {
    margin: 0;
  }

  h2 {
    font-size: 16px;
    font-weight: 600;
  }

  progress {
    width: 100%;
    height: 8px;
    accent-color: var(--accent);
  }

  .running {
    height: 8px;
    border-radius: 5px;
    background: linear-gradient(90deg, var(--track) 0%, var(--accent) 50%, var(--track) 100%);
    background-size: 200% 100%;
    animation: slide 1.4s linear infinite;
  }

  @keyframes slide {
    from {
      background-position: 200% 0;
    }
    to {
      background-position: 0 0;
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .running {
      animation: none;
      background: var(--accent);
    }
  }
</style>
