<script lang="ts">
  import { restartAsAdmin } from "#lib/fast-mode.ts";
  import Icon from "./Icon.svelte";

  let { enabled, busy }: { enabled: boolean; /** The program must not restart now. */ busy: boolean } = $props();

  let dialog = $state<HTMLDialogElement | null>(null);
  let asking = $state(false);
  let message = $state("");

  function ask() {
    message = "";
    dialog?.showModal();
  }

  async function enable() {
    asking = true;
    message = "";
    // On success this window closes, so only a failure comes back.
    message = (await restartAsAdmin()) ?? "";
    asking = false;
  }
</script>

{#if enabled}
  <p class="on" title="Цілий диск читається з його таблиці файлів, разом із системними папками.">
    <Icon name="bolt" />Швидкий режим увімкнено
  </p>
{:else}
  <button type="button" class="item" disabled={busy} onclick={ask}><Icon name="bolt" />Швидкий режим</button>
  <dialog bind:this={dialog} aria-labelledby="fast-title">
    <h2 id="fast-title">Увімкнути швидкий режим?</h2>
    <p>Диск сканується в рази швидше, і видно системні папки.</p>
    <p>Потрібні права адміністратора: Windows спитає дозволу, і програма відкриється знову.</p>
    <!-- Always in the page, so a screen reader reads the text when it appears. -->
    <p role="status" class="message">{message}</p>
    <div class="actions">
      <button type="button" class="btn" disabled={asking} onclick={() => dialog?.close()}>Не зараз</button>
      <button type="button" class="btn primary" disabled={asking} onclick={enable}>
        {asking ? "Чекаю на Windows…" : "Увімкнути"}
      </button>
    </div>
  </dialog>
{/if}

<style>
  .on {
    margin: 0;
    display: flex;
    align-items: center;
    gap: 12px;
    min-height: 44px;
    padding: 0 12px;
    color: var(--safe);
    font-size: 13px;
  }

  .message {
    color: var(--warn);
  }

  .message:empty {
    display: none;
  }
</style>
