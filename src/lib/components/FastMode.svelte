<script lang="ts">
  import { keepFast, restartAsAdmin, wantsFast } from "#lib/fast-mode.ts";
  import Icon from "./Icon.svelte";

  let {
    elevated,
    busy,
    root,
  }: {
    /** Whether the program has administrator rights now. */
    elevated: boolean;
    /** The program must not restart now. */
    busy: boolean;
    /** The drive to scan after the restart. */
    root: string;
  } = $props();

  let dialog = $state<HTMLDialogElement | null>(null);
  let asking = $state(false);
  let message = $state("");
  // The page has settled by now whether a restart turned it on.
  let on = $state(wantsFast());

  function ask() {
    message = "";
    dialog?.showModal();
  }

  async function enable() {
    message = "";
    if (!elevated) {
      asking = true;
      // On success this window closes, so only a failure comes back.
      message = (await restartAsAdmin(root)) ?? "";
      asking = false;
      if (message) return;
    }
    set(true);
  }

  function set(wanted: boolean) {
    on = wanted;
    keepFast(wanted);
    dialog?.close();
  }
</script>

<button type="button" class={["item", { on }]} disabled={busy} onclick={ask}>
  <Icon name="bolt" />{on ? "Швидкий режим увімкнено" : "Швидкий режим"}
</button>
<dialog bind:this={dialog} aria-labelledby="fast-title">
  <h2 id="fast-title">{on ? "Швидкий режим увімкнено" : "Увімкнути швидкий режим?"}</h2>
  <p>Диск сканується в рази швидше, і видно системні папки.</p>
  <p>Для цього потрібні права адміністратора, тож перед новим скануванням Windows щоразу питає дозволу. Програма це запам'ятає.</p>
  <!-- Always in the page, so a screen reader reads the text when it appears. -->
  <p role="status" class="message">{message}</p>
  <div class="actions">
    {#if on}
      <button type="button" class="btn" onclick={() => set(false)}>Вимкнути</button>
      <button type="button" class="btn primary" onclick={() => dialog?.close()}>Залишити</button>
    {:else}
      <button type="button" class="btn" disabled={asking} onclick={() => dialog?.close()}>Не зараз</button>
      <button type="button" class="btn primary" disabled={asking} onclick={enable}>
        {asking ? "Чекаю на Windows…" : "Увімкнути"}
      </button>
    {/if}
  </div>
</dialog>

<style>
  .on {
    color: var(--safe);
  }

  .message {
    color: var(--warn);
  }

  .message:empty {
    display: none;
  }
</style>
