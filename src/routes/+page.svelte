<script lang="ts">
  import { onMount } from "svelte";
  import { loadAppInfo, type AppInfo } from "$lib/app-info";

  let info = $state<AppInfo | null>(null);

  onMount(async () => {
    info = await loadAppInfo();
  });
</script>

<main>
  <div class="logo" aria-hidden="true"></div>
  <h1>{info?.name ?? "Чистильник"}</h1>
  <p>Тут з'явиться огляд дисків. Сканування додамо в наступній версії.</p>
  {#if info}
    <p class="version">Версія {info.version}</p>
  {/if}
</main>

<style>
  :global(body) {
    margin: 0;
    background: #0e1014;
    color: #e8eaf0;
    font-family: Inter, "Segoe UI Variable", "Segoe UI", system-ui, sans-serif;
  }

  main {
    min-height: 100vh;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 12px;
    text-align: center;
    padding: 24px;
    box-sizing: border-box;
  }

  .logo {
    width: 56px;
    height: 56px;
    border-radius: 16px;
    background: #2dd4bf;
  }

  h1 {
    margin: 8px 0 0;
    font-size: 32px;
    font-weight: 600;
  }

  p {
    margin: 0;
    color: #9aa3b2;
  }

  .version {
    font-size: 13px;
  }
</style>
