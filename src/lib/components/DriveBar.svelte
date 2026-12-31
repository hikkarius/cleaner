<script lang="ts">
  import { CATEGORIES, type CategoryTotal } from "#lib/categories.ts";
  import { usedPercent, type Drive } from "#lib/drives.ts";
  import { formatBytes } from "#lib/format.ts";
  import { barShares, unseenBytes } from "#lib/overview.ts";

  let { drive, categories }: { drive: Drive; /** Null until the drive is scanned. */ categories: CategoryTotal[] | null } =
    $props();

  let shares = $derived(barShares(drive, categories ?? []));
</script>

<section class="card" aria-label="Місце на диску">
  <div class="head">
    <p><strong>Вільно {formatBytes(drive.free_bytes)}</strong> з {formatBytes(drive.total_bytes)}</p>
    {#if usedPercent(drive) >= 90}<span class="warn">Майже заповнений</span>{/if}
  </div>
  <div class="bar" role="img" aria-label="Зайнято {usedPercent(drive)} відсотків">
    {#each categories ?? [] as total, i (total.category)}
      <i
        style:width="{shares.groups[i]}%"
        style:background="var(--{total.category})"
        title="{CATEGORIES[total.category].label}: {formatBytes(total.bytes)}"
      ></i>
    {/each}
    <i
      style:width="{shares.unseen}%"
      class={categories ? "unseen" : "taken"}
      title={categories ? `Не видно: ${formatBytes(unseenBytes(drive, categories))}` : undefined}
    ></i>
  </div>
</section>

<style>
  section {
    padding: 18px 20px 20px;
  }

  .head {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 16px;
    margin-bottom: 12px;
  }

  p {
    margin: 0;
    color: var(--muted);
  }

  strong {
    color: var(--text);
    font-size: 22px;
    font-weight: 600;
  }

  .warn {
    color: var(--warn);
    font-weight: 600;
  }

  .bar {
    display: flex;
    height: 22px;
    border-radius: 7px;
    overflow: hidden;
    background: var(--track);
  }

  /* The gap between groups takes no space of its own. */
  i {
    box-sizing: border-box;
    box-shadow: inset -2px 0 0 var(--card);
  }

  .taken {
    background: var(--accent);
  }

  .unseen {
    background: repeating-linear-gradient(135deg, var(--other) 0 3px, var(--track) 3px 7px);
  }
</style>
