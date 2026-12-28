<script lang="ts">
  import { onMount } from "svelte";
  import { loadAppInfo, type AppInfo } from "$lib/app-info";
  import { loadDrives, type Drive } from "$lib/drives";
  import DriveCard from "$lib/components/DriveCard.svelte";

  let info = $state<AppInfo | null>(null);
  let drives = $state<Drive[]>([]);
  let loading = $state(true);

  onMount(async () => {
    [info, drives] = await Promise.all([loadAppInfo(), loadDrives()]);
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

  {#if loading}
    <p class="note">Дивлюся, які диски є…</p>
  {:else if drives.length === 0}
    <p class="note">Дисків не видно. Їх показує лише вікно програми у Windows.</p>
  {:else}
    <section aria-label="Диски" class="drives">
      {#each drives as drive (drive.root)}
        <DriveCard {drive} />
      {/each}
    </section>
    <p class="note">Сканування папок і файлів з'явиться в наступних версіях.</p>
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
