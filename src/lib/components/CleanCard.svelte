<script lang="ts">
  import type { CleanupOffer, NoOffer } from "#lib/cleanup.ts";
  import { formatBytes } from "#lib/format.ts";
  import { cleanable } from "#lib/overview.ts";

  let {
    offer,
    onclean,
  }: {
    /** What can be cleaned, or why not; undefined while it is being looked for. */
    offer: CleanupOffer | NoOffer | null | undefined;
    onclean: () => void;
  } = $props();

  let ready = $derived(offer && typeof offer === "object" ? offer : null);
  let found = $derived(cleanable(ready?.groups ?? []));
</script>

{#if offer === "rescan"}
  <section>
    <div class="text">
      <h2>Прибрано в Кошик</h2>
      <p>Місце звільниться, коли очистиш Кошик. Щоб побачити нові розміри, проскануй знову.</p>
    </div>
  </section>
{:else if found.safe > 0 || found.review > 0}
  <section>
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
{:else}
  <!-- Keeps the place, so what is below does not jump under the pointer. -->
  <section aria-busy={offer === undefined}>
    <div class="text">
      {#if offer === undefined}
        <h2>Рахую, що можна звільнити…</h2>
        <p>Це кілька секунд.</p>
      {:else if ready}
        <h2>Зайвого немає</h2>
        <p>Тимчасових файлів і кешів, які варто прибрати, зараз не видно.</p>
      {:else}
        <h2>Не вдалося порахувати, що можна звільнити</h2>
        <p>Натисни «Чому?», щоб побачити причину.</p>
      {/if}
    </div>
    {#if offer !== undefined && !ready}<button type="button" class="btn" onclick={onclean}>Чому?</button>{/if}
  </section>
{/if}

<style>
  section {
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 20px;
  }

  .text {
    max-width: 420px;
  }

  h2,
  p {
    margin: 0;
  }

  h2 {
    margin-bottom: 6px;
    font-size: 28px;
    font-weight: 600;
    line-height: 1.2;
  }

  p {
    color: var(--muted);
    font-size: 15px;
  }
</style>
