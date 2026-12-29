<script lang="ts">
  import { formatBytes } from "#lib/format.ts";
  import type { ScanProgress } from "#lib/scan.ts";

  let {
    root,
    progress,
    fast,
    stopping,
  }: {
    root: string;
    progress: ScanProgress | null;
    /** Whether the program has administrator rights, so a whole drive is read from its table. */
    fast: boolean;
    stopping: boolean;
  } = $props();
</script>

<section class="card" aria-label="Сканування {root}">
  <h2>{stopping ? "Зупиняю…" : `Дивлюся, що займає ${root}`}</h2>
  <div class="running" aria-hidden="true"></div>
  <p>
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
