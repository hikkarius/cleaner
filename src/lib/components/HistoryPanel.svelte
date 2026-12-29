<script lang="ts">
  import { onMount } from "svelte";
  import { formatBytes } from "#lib/format.ts";
  import { formatWhen, loadPast, things, times, type Past } from "#lib/history.ts";
  import Icon from "./Icon.svelte";

  let past = $state<Past | null | undefined>(undefined);
  const now = new Date();

  onMount(async () => {
    past = await loadPast();
  });
</script>

{#if past === undefined}
  <p class="quiet">Відкриваю…</p>
{:else if past === null}
  <p class="quiet" role="status">Не вдалося прочитати історію.</p>
{:else if past.times === 0}
  <p class="quiet">Тут буде видно, що й коли ти прибрав. Поки що нічого.</p>
{:else}
  <p class="quiet">
    Перенесено в Кошик: {formatBytes(past.bytes)} за {times(past.times)}. Поки Кошик не очищено, усе можна повернути звідти.
  </p>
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
