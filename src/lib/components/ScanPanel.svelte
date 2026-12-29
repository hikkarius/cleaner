<script lang="ts">
  import { formatBytes } from "$lib/format";
  import { formatDuration, type ScanProgress, type ScanSummary } from "$lib/scan";
  import FolderView from "./FolderView.svelte";
  import BiggestFiles from "./BiggestFiles.svelte";
  import CleanupPanel from "./CleanupPanel.svelte";
  import DiskMap from "./DiskMap.svelte";

  let {
    root,
    progress,
    summary,
    message,
    fast,
    oncancel,
    onrescan,
    cleaning = $bindable(),
  }: {
    root: string;
    progress: ScanProgress | null;
    summary: ScanSummary | null;
    message: string;
    /** Whether the program has administrator rights, so a whole drive is read from its table. */
    fast: boolean;
    oncancel: () => void;
    /** Scans the same drive again, after a clean-up. */
    onrescan: () => void;
    /** Whether files are moving to the Recycle Bin now. */
    cleaning: boolean;
  } = $props();

  let view = $state<"map" | "folders" | "files" | "clean">("map");
  let path = $state<string[]>([]);

  function openFolder(folders: string[]) {
    path = folders;
    view = "folders";
  }
</script>

<section class="panel" aria-label="Сканування {root}">
  {#if summary}
    <div class="head">
      <h2>Що займає {root}</h2>
      <p>
        {formatBytes(summary.bytes)} у {summary.file_count.toLocaleString("uk-UA")} файлах ·
        {formatDuration(summary.elapsed_ms)}{summary.method === "fast" ? " · швидкий режим" : ""}
      </p>
    </div>
    {#if summary.skipped > 0}
      <p class="quiet">
        Не вдалося прочитати папок і файлів: {summary.skipped.toLocaleString("uk-UA")}. Здебільшого це системні папки{fast ? "" : ": їх читає швидкий режим, з правами адміністратора"}.
      </p>
    {/if}
    <div class="tabs" role="group" aria-label="Як показати">
      <button type="button" disabled={cleaning} aria-pressed={view === "map"} onclick={() => (view = "map")}>Карта</button>
      <button type="button" disabled={cleaning} aria-pressed={view === "folders"} onclick={() => (view = "folders")}>Папки</button>
      <button type="button" disabled={cleaning} aria-pressed={view === "files"} onclick={() => (view = "files")}>Найбільші файли</button>
      <button type="button" disabled={cleaning} aria-pressed={view === "clean"} onclick={() => (view = "clean")}>Можна прибрати</button>
    </div>
    {#if view === "map"}
      <DiskMap {root} bind:path />
    {:else if view === "folders"}
      <FolderView {root} bind:path />
    {:else if view === "files"}
      <BiggestFiles {root} onopen={openFolder} />
    {:else}
      <CleanupPanel {onrescan} bind:working={cleaning} />
    {/if}
  {:else if message}
    <p role="status">{message}</p>
  {:else}
    <div class="head">
      <h2>Сканую {root}</h2>
      <button type="button" onclick={oncancel}>Зупинити</button>
    </div>
    <p>
      {formatBytes(progress?.bytes ?? 0)} · файлів: {(progress?.files ?? 0).toLocaleString("uk-UA")} · папок:
      {(progress?.folders ?? 0).toLocaleString("uk-UA")}
    </p>
    {#if fast && (progress?.files ?? 0) === 0}
      <p class="quiet">Читаю таблицю файлів диска. Зупинити можна, щойно з'являться перші файли.</p>
    {/if}
    <div class="running" aria-hidden="true"></div>
  {/if}
</section>

<style>
  .panel {
    padding: 18px;
    border-radius: 16px;
    background: #171a21;
    border: 1px solid #232833;
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .head {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    justify-content: space-between;
    gap: 8px 16px;
  }

  h2 {
    margin: 0;
    font-size: 18px;
    font-weight: 600;
  }

  p {
    margin: 0;
    color: #9aa3b2;
  }

  .quiet {
    font-size: 13px;
  }

  button {
    min-height: 44px;
    padding: 0 18px;
    border-radius: 10px;
    border: 1px solid #2e3441;
    background: #1e232d;
    color: #e8eaf0;
    font: inherit;
    cursor: pointer;
  }

  .running {
    height: 6px;
    border-radius: 3px;
    background: linear-gradient(90deg, #262b36 0%, #2dd4bf 50%, #262b36 100%);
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
      background: #2dd4bf;
    }
  }

  .tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .tabs button {
    min-height: 44px;
    border-radius: 999px;
    padding: 0 16px;
  }

  .tabs button:disabled {
    opacity: 0.5;
    cursor: default;
  }

  .tabs button[aria-pressed="true"] {
    background: #2dd4bf;
    border-color: #2dd4bf;
    color: #0e1014;
    font-weight: 600;
  }
</style>
