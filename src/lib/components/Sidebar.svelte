<script lang="ts" module>
  export type View = "home" | "map" | "files" | "old" | "personal" | "clean" | "twins" | "history";
</script>

<script lang="ts">
  import { openRecycleBin } from "#lib/cleanup.ts";
  import { chooseTheme, savedTheme } from "#lib/theme.ts";
  import FastMode from "./FastMode.svelte";
  import Icon from "./Icon.svelte";

  let {
    view,
    fast,
    busy,
    newer,
    onview,
    onupdate,
  }: {
    view: View;
    /** Whether the program has administrator rights; null outside the Tauri window. */
    fast: boolean | null;
    /** Files are moving to the Recycle Bin, so the person must not leave the screen. */
    busy: boolean;
    /** A newer version to offer, if any. */
    newer: string | null;
    onview: (view: View) => void;
    onupdate: (version: string) => void;
  } = $props();

  const VIEWS: { view: View; label: string; icon: string }[] = [
    { view: "home", label: "Огляд", icon: "home" },
    { view: "map", label: "Карта диска", icon: "map" },
    { view: "files", label: "Найбільше", icon: "bars" },
    { view: "old", label: "Давно не відкривав", icon: "clock" },
    { view: "personal", label: "Особисте", icon: "person" },
    { view: "clean", label: "Можна прибрати", icon: "clean" },
    { view: "twins", label: "Однакові файли", icon: "twins" },
    { view: "history", label: "Історія", icon: "history" },
  ];

  let theme = $state(savedTheme());
  let binFailed = $state(false);

  function switchTheme() {
    theme = theme === "dark" ? "light" : "dark";
    chooseTheme(theme);
  }

  async function openBin() {
    binFailed = !(await openRecycleBin());
  }
</script>

<nav aria-label="Розділи">
  {#each VIEWS as item (item.view)}
    <button
      type="button"
      class="item"
      disabled={busy}
      aria-current={view === item.view ? "page" : undefined}
      onclick={() => onview(item.view)}
    >
      <Icon name={item.icon} />{item.label}
    </button>
  {/each}
  <span class="gap"></span>
  {#if newer}
    <button type="button" class="item" disabled={busy} onclick={() => newer && onupdate(newer)}>
      <Icon name="update" />Оновити до {newer}
    </button>
  {/if}
  <button type="button" class="item" onclick={switchTheme}>
    <Icon name={theme === "dark" ? "sun" : "moon"} />{theme === "dark" ? "Світла тема" : "Темна тема"}
  </button>
  {#if fast !== null}
    <FastMode enabled={fast} {busy} />
  {/if}
  <button type="button" class="item" onclick={openBin}><Icon name="bin" />Відкрити Кошик</button>
  <p role="status" class="quiet">{binFailed ? "Windows не відкрила Кошик." : ""}</p>
</nav>

<style>
  nav {
    position: sticky;
    top: 0;
    height: 100vh;
    width: 224px;
    flex: none;
    box-sizing: border-box;
    padding: 20px 12px 12px;
    display: flex;
    flex-direction: column;
    gap: 4px;
    overflow-y: auto;
  }

  nav :global(.item) {
    position: relative;
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 44px;
    padding: 0 12px;
    border: 0;
    border-radius: 9px;
    background: none;
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  nav :global(.item:hover:not(:disabled)) {
    background: var(--hover);
  }

  nav :global(.item:disabled) {
    opacity: 0.5;
    cursor: default;
  }

  .item[aria-current] {
    background: var(--selected);
    font-weight: 600;
  }

  .item[aria-current]::before {
    content: "";
    position: absolute;
    left: 0;
    top: 13px;
    bottom: 13px;
    width: 3px;
    border-radius: 3px;
    background: var(--accent);
  }

  .gap {
    flex: 1;
  }

  .quiet {
    padding: 0 12px;
  }
</style>
