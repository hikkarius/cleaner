<script lang="ts">
  import type { CleanupOffer, NoOffer } from "#lib/cleanup.ts";
  import { formatBytes } from "#lib/format.ts";
  import { cleanable } from "#lib/overview.ts";
  import Icon from "./Icon.svelte";

  let {
    offer,
    onclean,
  }: {
    /** What can be cleaned, or why not; undefined while it is being looked for. */
    offer: CleanupOffer | NoOffer | null | undefined;
    onclean: () => void;
  } = $props();

  let found = $derived(cleanable(offer && typeof offer === "object" ? offer.groups : []));
</script>

{#if offer === "rescan"}
  <section class="hero card">
    <span class="icon"><Icon name="spark" /></span>
    <div class="text">
      <h2>Прибрано в Кошик</h2>
      <p>Місце звільниться, коли очистиш Кошик. Щоб побачити нові розміри, проскануй знову.</p>
    </div>
  </section>
{:else if found.safe > 0 || found.review > 0}
  <section class="hero card">
    <span class="icon"><Icon name="spark" /></span>
    <div class="text">
      {#if found.safe > 0}
        <h2>Можна звільнити {formatBytes(found.safe)}</h2>
        <p>
          Тимчасові файли й кеші. Програми створять їх знову.{found.review > 0
            ? ` Ще ${formatBytes(found.review)} старих інсталяторів: вирішуєш ти.`
            : ""}
        </p>
      {:else}
        <h2>Старі інсталятори: {formatBytes(found.review)}</h2>
        <p>Переглянь, чи вони ще потрібні. Сама програма їх не позначає.</p>
      {/if}
    </div>
    <button type="button" class="btn primary" onclick={onclean}>
      {found.safe > 0 ? "Переглянути і прибрати" : "Переглянути"}
    </button>
  </section>
{/if}

<style>
  .hero {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 16px 20px;
    background: var(--hero);
    border-color: var(--hero-border);
  }

  .text {
    flex: 1;
    min-width: 0;
  }

  h2,
  p {
    margin: 0;
  }

  h2 {
    font-size: 16px;
    font-weight: 600;
  }

  p {
    color: var(--muted);
  }

  .icon {
    width: 36px;
    height: 36px;
    border-radius: 11px;
    display: grid;
    place-items: center;
    flex: none;
    background: var(--accent);
    color: var(--on-accent);
  }
</style>
