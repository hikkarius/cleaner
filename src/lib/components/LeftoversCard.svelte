<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { formatBytes } from "#lib/format.ts";
  import type { Leftovers } from "#lib/leftovers.svelte.ts";

  let { state: left, fast }: { state: Leftovers; /** The program has administrator rights. */ fast: boolean } = $props();

  let dialog = $state<HTMLDialogElement | null>(null);
</script>

<section class="card">
  <div class="text">
    <h2>Залишки оновлень Windows</h2>
    {#if left.cleaning}
      <p role="status">Windows прибирає за собою. Це може тривати до пів години. Не закривай програму.</p>
      <progress aria-label="Скільки зроблено" max="100" value={left.percent}></progress>
    {:else if left.looking}
      <p role="status">Питаю Windows, скільки їх. Це до кількох хвилин.</p>
    {:else if left.freed !== null}
      <p role="status">{left.freed > 0 ? `Готово. Звільнено ${formatBytes(left.freed)}.` : "Готово. Зайвого майже не було."}</p>
    {:else if left.store}
      <p role="status">
        {left.store.recommended
          ? `Windows радить прибрати. Старі версії займають до ${formatBytes(left.store.old_bytes)}.`
          : "Windows каже, що прибирати нема чого."}
      </p>
    {:else}
      <p>
        Старі версії системних файлів після оновлень. Прибирає їх сама Windows, не в Кошик.{fast
          ? ""
          : " Щоб перевірити, увімкни швидкий режим: кнопка з блискавкою в «Повній версії»."}
      </p>
    {/if}
    {#if left.problem}<p role="status" class="problem">{left.problem}</p>{/if}
  </div>
  {#if !left.cleaning && !left.looking}
    <button type="button" class="btn" title="Попередня Windows, завантажені оновлення та інше" onclick={() => invoke("open_storage_settings")}>
      Поради Windows
    </button>
    {#if fast && left.freed === null && !left.store}
      <button type="button" class="btn" onclick={() => left.look()}>Перевірити</button>
    {:else if fast && left.freed === null && left.store?.recommended}
      <button type="button" class="btn primary" onclick={() => dialog?.showModal()}>Прибрати…</button>
    {/if}
  {/if}
</section>

<dialog bind:this={dialog} aria-labelledby="leftovers-title">
  <h2 id="leftovers-title">Прибрати залишки оновлень?</h2>
  <p>Це зробить сама Windows своїм засобом DISM. Може тривати до пів години, зупинити посередині не можна.</p>
  <p class="warn">Це не Кошик: повернути не вийде. Відкотитися до старих версій оновлень теж.</p>
  <div class="actions">
    <button type="button" class="btn" onclick={() => dialog?.close()}>Скасувати</button>
    <button
      type="button"
      class="btn primary"
      onclick={() => {
        dialog?.close();
        void left.clean();
      }}
    >
      Прибрати
    </button>
  </div>
</dialog>

<style>
  section {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 14px;
  }

  .text {
    flex: 1;
    min-width: 0;
  }

  .text h2 {
    margin: 0;
    font-size: 14px;
    font-weight: 600;
  }

  .text p {
    margin: 4px 0 0;
    color: var(--muted);
    font-size: 13px;
  }

  .text .problem,
  .warn {
    color: var(--warn);
  }

  progress {
    width: 100%;
    height: 8px;
    margin-top: 8px;
    accent-color: var(--accent);
  }
</style>
