<script lang="ts">
  import { CATEGORIES, type CategoryTotal } from "#lib/categories.ts";
  import { usedPercent, type Drive } from "#lib/drives.ts";
  import { formatBytes } from "#lib/format.ts";
  import { barShares, unseenBytes } from "#lib/overview.ts";

  let {
    drive,
    categories,
    onopen,
  }: {
    drive: Drive;
    /** Null until the drive is scanned. */
    categories: CategoryTotal[] | null;
    /** Opens what the colours stand for; null while that is not known. */
    onopen: (() => void) | null;
  } = $props();

  let shares = $derived(barShares(drive, categories ?? []));
  /** Each part with the share of the ring before it; all in percent. */
  let parts = $derived.by(() => {
    let before = 0;
    const part = (share: number, colour: string, title: string) => {
      const at = before;
      before += share;
      return { at, share, colour, title };
    };
    return [
      ...(categories ?? []).map(({ category, bytes }, i) =>
        part(shares.groups[i], `var(--${category})`, `${CATEGORIES[category].label}: ${formatBytes(bytes)}`),
      ),
      categories
        ? part(shares.unseen, "var(--rest)", `Не видно: ${formatBytes(unseenBytes(drive, categories))}`)
        : part(shares.unseen, "var(--accent)", `Зайнято: ${formatBytes(drive.used_bytes)}`),
    ];
  });
</script>

<button type="button" title="Що є що" disabled={!onopen} onclick={onopen}>
  <svg viewBox="0 0 248 248" role="img" aria-label="Зайнято {usedPercent(drive)} відсотків">
    <circle cx="124" cy="124" r="104" stroke="var(--track)" />
    {#each parts as { at, share, colour, title } (title)}
      <!-- A part ends a little early, which leaves a gap before the next. -->
      <circle
        cx="124"
        cy="124"
        r="104"
        pathLength="100"
        stroke={colour}
        stroke-dasharray="{Math.max(0, share - 0.5)} 100"
        stroke-dashoffset={-at}
      >
        <title>{title}</title>
      </circle>
    {/each}
  </svg>
  <span class="sum"><strong>{formatBytes(drive.free_bytes)}</strong><span>вільно з {formatBytes(drive.total_bytes)}</span>{#if usedPercent(drive) >= 90}<span class="warn">Майже заповнений</span>{/if}</span>
</button>

<style>
  button {
    position: relative;
    width: 248px;
    height: 248px;
    flex: none;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: none;
    font: inherit;
    cursor: pointer;
  }

  button:disabled {
    cursor: default;
  }

  button:hover:not(:disabled) strong {
    text-decoration: underline;
    text-decoration-thickness: 2px;
    text-underline-offset: 6px;
  }

  svg {
    display: block;
    transform: rotate(-90deg);
  }

  circle {
    fill: none;
    stroke-width: 24;
  }

  .sum {
    position: absolute;
    inset: 0;
    display: grid;
    place-content: center;
    justify-items: center;
    color: var(--muted);
    /* The parts under it tell what they are when pointed at. */
    pointer-events: none;
  }

  strong {
    color: var(--text);
    font-size: 34px;
    font-weight: 600;
    line-height: 1.15;
  }

  .warn {
    margin-top: 4px;
    color: var(--warn);
    font-weight: 600;
  }
</style>
