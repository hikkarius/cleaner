<script lang="ts">
  import { onMount } from "svelte";
  import { formatBytes } from "#lib/format.ts";
  import { formatWhen, loadInBin, loadPast, things, times, type Past } from "#lib/history.ts";
  import BinButton from "./BinButton.svelte";
  import Icon from "./Icon.svelte";
  import PutBackButton from "./PutBackButton.svelte";

  let past = $state<Past | null | undefined>(undefined);
  /** How many things of each clean-up, by its time, are still in the Recycle Bin. */
  let inBin = $state.raw(new Map<number, number>());
  const now = new Date();

  onMount(async () => {
    past = await loadPast();
    inBin = await loadInBin();
  });
</script>

{#if past === undefined}
  <p class="quiet">Відкриваю…</p>
{:else if past === null}
  <p class="quiet" role="status">Не вдалося прочитати історію.</p>
{:else if past.times === 0}
  <div class="tools"><p class="quiet">Тут буде видно, що й коли ти прибрав. Поки що нічого.</p><BinButton /></div>
{:else}
  <div class="tools">
    <p class="quiet">
      Перенесено в Кошик: {formatBytes(past.bytes)} за {times(past.times)}. Поки Кошик не очищено, прибране можна повернути.
    </p>
    <BinButton />
  </div>
  <ul class="card">
    {#each past.records as record, i (i)}
      <li>
        <details>
          <summary>
            <span class="chevron"><Icon name="chevron" size={18} /></span>
            <span class="when">{formatWhen(record.at, now)}</span>
            <span class="count">{things(record.count)}</span>
            <span class="size">{formatBytes(record.bytes)}</span>
          </summary>
          <ul class="names">
            {#each record.biggest as thing (thing.path)}
              <li><span class="path" title={thing.path}>{thing.path}</span><span>{formatBytes(thing.bytes)}</span></li>
            {/each}
            {#if record.count > record.biggest.length}
              <li>і ще {(record.count - record.biggest.length).toLocaleString("uk-UA")} менших</li>
            {/if}
          </ul>
        </details>
        {#if inBin.has(record.at) && inBin.get(record.at) !== 0}
          <div class="back"><PutBackButton at={record.at} /></div>
        {/if}
      </li>
    {/each}
  </ul>
{/if}

<style>
  ul {
    list-style: none;
    margin: 0;
    padding: 6px 8px;
  }

  .card > li {
    display: flex;
    flex-wrap: wrap;
    align-items: flex-start;
    gap: 4px 8px;
  }

  details {
    flex: 1;
    min-width: min(100%, 400px);
  }

  .back {
    max-width: 320px;
    padding: 2px 4px;
  }

  .card > li + li {
    border-top: 1px solid var(--border);
  }

  summary {
    min-height: 48px;
    padding: 0 12px;
    display: flex;
    align-items: center;
    gap: 14px;
    border-radius: 9px;
    list-style: none;
    cursor: pointer;
  }

  summary:hover {
    background: var(--hover);
  }

  .chevron {
    display: grid;
    color: var(--muted);
  }

  details[open] .chevron {
    transform: rotate(90deg);
  }

  .when {
    flex: 1;
    font-weight: 600;
  }

  .count {
    color: var(--muted);
  }

  .size {
    min-width: 72px;
    text-align: right;
    font-weight: 600;
  }

  .names {
    padding: 0 12px 12px 44px;
    color: var(--muted);
    font-size: 13px;
  }

  .names li {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    padding: 3px 0;
  }

  .path {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
