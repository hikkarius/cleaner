<script lang="ts">
  import { onMount } from "svelte";
  import { loadAppInfo, type AppInfo } from "$lib/app-info";
  import { loadDrives, type Drive } from "$lib/drives";
  import { cancelScan, failureMessage, onScanProgress, startScan, type ScanProgress, type ScanSummary } from "$lib/scan";
  import DriveCard from "$lib/components/DriveCard.svelte";
  import ScanPanel from "$lib/components/ScanPanel.svelte";
  import FastMode from "$lib/components/FastMode.svelte";
  import { loadFastMode } from "$lib/fast-mode";

  let info = $state<AppInfo | null>(null);
  let drives = $state<Drive[]>([]);
  let loading = $state(true);
  let fast = $state<boolean | null>(null);

  let scanRoot = $state<string | null>(null);
  let scanning = $state(false);
  let cleaning = $state(false);
  let progress = $state<ScanProgress | null>(null);
  let summary = $state<ScanSummary | null>(null);
  let message = $state("");

  async function scan(root: string) {
    scanRoot = root;
    scanning = true;
    progress = null;
    summary = null;
    message = "";
    let stop: (() => void) | undefined;
    try {
      stop = await onScanProgress((p) => (progress = p));
      const outcome = await startScan(root);
      if (outcome.ok) summary = outcome.summary;
      else message = failureMessage(outcome.failure);
    } catch {
      message = failureMessage("failed");
    } finally {
      stop?.();
      scanning = false;
    }
  }

  onMount(async () => {
    [info, drives, fast] = await Promise.all([loadAppInfo(), loadDrives(), loadFastMode()]);
    loading = false;
  });
</script>

<main>
  <header>
    <div>
      <h1>Огляд дисків</h1>
      <p>{info ? `${info.name} ${info.version}` : "Чистильник"}</p>
    </div>
  </header>

  {#if fast !== null}
    <FastMode enabled={fast} busy={cleaning} />
  {/if}

  {#if loading}
    <p class="note">Дивлюся, які диски є…</p>
  {:else if drives.length === 0}
    <p class="note">Дисків не видно. Їх показує лише вікно програми у Windows.</p>
  {:else}
    <section aria-label="Диски" class="drives">
      {#each drives as drive (drive.root)}
        <DriveCard {drive} scanning={scanning || cleaning} onscan={scan} />
      {/each}
    </section>
    {#if scanRoot}
      {#key summary}
        <ScanPanel
          root={scanRoot}
          {progress}
          {summary}
          {message}
          fast={fast === true}
          oncancel={cancelScan}
          bind:cleaning
          onrescan={() => scanRoot && scan(scanRoot)}
        />
      {/key}
    {:else}
      <p class="note">Натисни «Сканувати», щоб побачити, що займає диск. Програма нічого не змінює і не видаляє.</p>
    {/if}
  {/if}
</main>

<style>
  :global(body) {
    margin: 0;
    background: #0e1014;
    color: #e8eaf0;
    font-family: Inter, "Segoe UI Variable", "Segoe UI", system-ui, sans-serif;
    font-size: 14px;
  }

  main {
    min-height: 100vh;
    box-sizing: border-box;
    padding: 28px;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }

  h1 {
    margin: 0;
    font-size: 28px;
    font-weight: 600;
  }

  header p,
  .note {
    margin: 4px 0 0;
    color: #9aa3b2;
  }

  .drives {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(300px, 1fr));
    gap: 16px;
  }
</style>
