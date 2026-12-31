<script lang="ts">
  import type { AppInfo } from "#lib/app-info.ts";
  import { chooseTheme, savedTheme, type Theme } from "#lib/theme.ts";
  import FastMode from "./FastMode.svelte";

  let {
    full,
    fast,
    busy,
    root,
    info,
    newer,
    onfull,
    onupdate,
  }: {
    /** Whether the full version is on. */
    full: boolean;
    /** Whether the program has administrator rights; null outside the Tauri window. */
    fast: boolean | null;
    busy: boolean;
    /** The drive on screen. */
    root: string;
    info: AppInfo | null;
    /** A newer version to offer, if any. */
    newer: string | null;
    onfull: (full: boolean) => void;
    onupdate: (version: string) => void;
  } = $props();

  let theme = $state(savedTheme());

  function paint(wanted: Theme) {
    theme = wanted;
    chooseTheme(wanted);
  }
</script>

<ul>
  <li>
    <span class="text"><strong>Версія</strong><span class="quiet">Проста: головне на одному екрані. Повна: ще карта диска, особисте й зміни.</span></span>
    <div class="switch" role="group" aria-label="Версія">
      <button type="button" disabled={busy} aria-pressed={!full} onclick={() => onfull(false)}>Проста</button>
      <button type="button" disabled={busy} aria-pressed={full} onclick={() => onfull(true)}>Повна</button>
    </div>
  </li>
  <li>
    <span class="text"><strong>Тема</strong></span>
    <div class="switch" role="group" aria-label="Тема">
      <button type="button" aria-pressed={theme === "dark"} onclick={() => paint("dark")}>Темна</button>
      <button type="button" aria-pressed={theme === "light"} onclick={() => paint("light")}>Світла</button>
    </div>
  </li>
  {#if fast !== null}<li><FastMode elevated={fast} {busy} {root} /></li>{/if}
  <li>
    <span class="text">
      <strong>Оновлення</strong>
      <span class="quiet">{newer ? `Версія ${newer} не встановилася сама.` : "Нові версії встановлюються самі, коли відкриваєш програму."}{info ? ` Зараз ${info.version}.` : ""}</span>
    </span>
    {#if newer}<button type="button" class="btn" disabled={busy} onclick={() => newer && onupdate(newer)}>Оновити до {newer}</button>{/if}
  </li>
</ul>

<style>
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    max-width: 860px;
  }

  li {
    display: flex;
    align-items: center;
    gap: 24px;
    box-sizing: border-box;
    min-height: 84px;
    padding: 12px 0;
  }

  li + li {
    border-top: 1px solid var(--border);
  }

  li :global(.text) {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  li :global(strong) {
    font-size: 15px;
    font-weight: 600;
  }

  .switch {
    align-self: center;
  }
</style>
