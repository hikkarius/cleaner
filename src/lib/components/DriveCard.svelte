<script lang="ts">
  import { driveLetter, driveName, usedPercent, type Drive } from "$lib/drives";
  import { formatBytes } from "$lib/format";

  let { drive, scanning, onscan }: { drive: Drive; scanning: boolean; onscan: (root: string) => void } = $props();

  const RADIUS = 34;
  const CIRCLE = 2 * Math.PI * RADIUS;
  let percent = $derived(usedPercent(drive));
  let dash = $derived(`${(CIRCLE * percent) / 100} ${CIRCLE}`);
  let nearlyFull = $derived(percent >= 90);
</script>

<article class="card">
  <svg role="img" aria-label="{driveLetter(drive)} зайнятий на {percent} відсотків" width="84" height="84" viewBox="0 0 84 84">
    <circle cx="42" cy="42" r={RADIUS} class="track" />
    <circle cx="42" cy="42" r={RADIUS} class={["fill", { "nearly-full": nearlyFull }]} stroke-dasharray={dash} transform="rotate(-90 42 42)" />
    <text x="42" y="47" text-anchor="middle">{percent}%</text>
  </svg>
  <div class="text">
    <h2>{driveLetter(drive)} · {driveName(drive)}</h2>
    <p>{formatBytes(drive.used_bytes)} з {formatBytes(drive.total_bytes)}</p>
    <p class={{ warn: nearlyFull }}>Вільно {formatBytes(drive.free_bytes)}</p>
    <button type="button" disabled={scanning} onclick={() => onscan(drive.root)}>Сканувати {driveLetter(drive)}</button>
  </div>
</article>

<style>
  .card {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 18px;
    border-radius: 16px;
    background: #171a21;
    border: 1px solid #232833;
    min-width: 0;
  }

  .track,
  .fill {
    fill: none;
    stroke-width: 9;
  }

  .track {
    stroke: #262b36;
  }

  .fill {
    stroke: #2dd4bf;
    stroke-linecap: round;
  }

  .fill.nearly-full {
    stroke: #f59e0b;
  }

  text {
    fill: #e8eaf0;
    font-size: 17px;
    font-weight: 600;
  }

  .text {
    display: flex;
    flex-direction: column;
    gap: 4px;
    min-width: 0;
  }

  h2 {
    margin: 0;
    font-size: 18px;
    font-weight: 600;
  }

  p {
    margin: 0;
    color: #9aa3b2;
  }

  button {
    align-self: flex-start;
    margin-top: 6px;
    min-height: 44px;
    padding: 0 16px;
    border-radius: 10px;
    border: 0;
    background: #2dd4bf;
    color: #0e1014;
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }

  button:disabled {
    background: #262b36;
    color: #9aa3b2;
    cursor: default;
  }

  .warn {
    color: #fbbf5a;
    font-weight: 500;
  }
</style>
