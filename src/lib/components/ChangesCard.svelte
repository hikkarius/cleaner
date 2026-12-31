<script lang="ts">
  import { loadChanges, newsLine, signed, type Changes } from "#lib/changes.ts";
  import { formatBytes } from "#lib/format.ts";
  import { placeLine } from "#lib/personal.ts";
  import Icon from "./Icon.svelte";

  let {
    root,
    removed,
    onopen,
  }: {
    root: string;
    /** Goes up when something left the scan, so the changes are read again. */
    removed: number;
    onopen: (folders: string[]) => void;
  } = $props();

  /** How many of the biggest changes show before the person asks for all. */
  const FEW = 3;

  let changes = $state<Changes | null>(null);
  let all = $state(false);

  $effect(() => {
    void removed;
    void loadChanges().then((result) => (changes = result));
  });

  let news = $derived(changes ? newsLine(changes) : null);
</script>

{#if changes && news && changes.folders.length > 0}
  <section class="card" aria-labelledby="changes-title">
    <header>
      <h2 id="changes-title">
        {news.before}
        {#if news.amount}<span class={{ more: changes.by > 0, less: changes.by < 0 }}>{news.amount}</span> {news.after}{/if}
      </h2>
      {#if changes.folders.length > FEW}
        <button type="button" class="btn" aria-expanded={all} onclick={() => (all = !all)}>
          {all ? "Згорнути" : `Усі зміни (${changes.folders.length})`}
        </button>
      {/if}
    </header>
    <ul>
      {#each all ? changes.folders : changes.folders.slice(0, FEW) as change (change.folders.join("\\"))}
        <li>
          <button type="button" disabled={change.gone} title={change.gone ? undefined : "Відкрити на карті диска"} onclick={() => onopen(change.folders)}>
            <span class="icon"><Icon name="folder" /></span>
            <span class="text">
              <span class="name">{change.folders.at(-1) ?? `Файли просто на диску ${root.slice(0, 2)}`}</span>
              <span class="quiet">
                {change.folders.length > 0 ? placeLine(root, change.folders.slice(0, -1)) : ""}{change.gone
                  ? " · папки вже немає"
                  : ` · зараз ${formatBytes(change.bytes)}`}
              </span>
            </span>
            <span class={["by", { more: change.by > 0, less: change.by < 0 }]}>{signed(change.by)}</span>
          </button>
        </li>
      {/each}
    </ul>
  </section>
{/if}

<style>
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    min-height: 44px;
    padding: 8px 20px 0;
  }

  h2 {
    margin: 0;
    font-size: 16px;
    font-weight: 600;
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 2px 8px 6px;
  }

  li + li {
    border-top: 1px solid var(--border);
  }

  li button {
    width: 100%;
    min-height: 50px;
    padding: 4px 12px;
    display: flex;
    align-items: center;
    gap: 14px;
    border: 0;
    border-radius: 9px;
    background: none;
    color: inherit;
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  li button:hover:not(:disabled) {
    background: var(--hover);
  }

  li button:disabled {
    cursor: default;
  }

  .icon {
    display: grid;
    color: var(--muted);
  }

  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .text > * {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .name,
  .by {
    font-weight: 600;
  }

  .more {
    color: var(--warn);
  }

  .less {
    color: var(--safe);
  }
</style>
