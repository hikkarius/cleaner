<script lang="ts">
  import { SECTIONS, SETTINGS, type View } from "#lib/views.ts";
  import Icon from "./Icon.svelte";

  let {
    view,
    busy,
    newer,
    onview,
    onupdate,
  }: {
    view: View;
    /** Files are moving to the Recycle Bin, so the person must not leave the screen. */
    busy: boolean;
    /** A newer version to offer, if any. */
    newer: string | null;
    onview: (view: View) => void;
    onupdate: (version: string) => void;
  } = $props();

  /** The tab each section was left on. */
  let left = $state<Record<string, View>>({});

  function open({ title, views }: { title: string; views: View[] }) {
    if (!views.includes(view)) onview(left[title] ?? views[0]);
  }

  $effect(() => {
    const section = SECTIONS.find(({ views }) => views.includes(view));
    if (section) left[section.title] = view;
  });
</script>

{#snippet line(section: typeof SETTINGS)}
  <button type="button" class="item" disabled={busy} aria-current={section.views.includes(view) ? "page" : undefined} onclick={() => open(section)}>
    <Icon name={section.icon} />{section.title}
  </button>
{/snippet}

<nav aria-label="Розділи">
  {#each SECTIONS as section (section.title)}{@render line(section)}{/each}
  <span class="gap"></span>
  {#if newer}
    <button type="button" class="item" disabled={busy} onclick={() => newer && onupdate(newer)}>
      <Icon name="update" />Оновити до {newer}
    </button>
  {/if}
  {@render line(SETTINGS)}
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

  .item {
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

  .item:hover:not(:disabled) {
    background: var(--hover);
  }

  .item:disabled {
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
</style>
