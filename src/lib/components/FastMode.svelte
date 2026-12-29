<script lang="ts">
  import { restartAsAdmin } from "$lib/fast-mode";

  let { enabled, busy }: { enabled: boolean; /** The program must not restart now. */ busy: boolean } = $props();

  let asking = $state(false);
  let message = $state("");

  async function enable() {
    asking = true;
    message = "";
    // On success this window closes, so only a failure comes back.
    message = (await restartAsAdmin()) ?? "";
    asking = false;
  }
</script>

{#if enabled}
  <p class="on">
    <span class="dot" aria-hidden="true"></span>
    Швидкий режим: цілий диск читаю з його таблиці файлів, разом із системними папками.
  </p>
{:else}
  <section class="offer" aria-label="Швидкий режим">
    <div>
      <h2>Швидкий режим</h2>
      <p>
        Читає таблицю файлів диска напряму: у рази швидше і бачить системні папки. Потрібні права
        адміністратора, Windows спитає дозволу. Програма відкриється знову.
      </p>
      <!-- Always in the page, so a screen reader reads the text when it appears. -->
      <p role="status" class="message">{message}</p>
    </div>
    <button type="button" disabled={asking || busy} onclick={enable}>
      {asking ? "Чекаю на Windows…" : "Увімкнути"}
    </button>
  </section>
{/if}

<style>
  .on {
    margin: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    color: #9aa3b2;
  }

  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: #2dd4bf;
    flex: none;
  }

  .offer {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    justify-content: space-between;
    gap: 12px 20px;
    padding: 14px 18px;
    border-radius: 16px;
    background: #14201f;
    border: 1px solid #1f3b38;
  }

  .offer div {
    flex: 1 1 360px;
  }

  h2 {
    margin: 0 0 4px;
    font-size: 15px;
    font-weight: 600;
  }

  p {
    margin: 0;
    color: #9aa3b2;
  }

  .message {
    margin-top: 6px;
    color: #fbbf5a;
  }

  .message:empty {
    display: none;
  }

  button {
    min-height: 44px;
    padding: 0 18px;
    border-radius: 10px;
    border: none;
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
</style>
