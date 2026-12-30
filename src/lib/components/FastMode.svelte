<script lang="ts">
  import { keepFast, restartAsAdmin, wantsFast } from "#lib/fast-mode.ts";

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

  let asking = $state(false);
  let message = $state("");
  // The page has settled by now whether a restart turned it on.
  let on = $state(wantsFast());

  async function turn(wanted: boolean) {
    message = "";
    if (wanted && !elevated) {
      asking = true;
      // On success this window closes, so only a failure comes back.
      message = (await restartAsAdmin(root)) ?? "";
      asking = false;
      if (message) return;
    }
    on = wanted;
    keepFast(wanted);
  }
</script>

<span class="text">
  <strong>Швидкий режим</strong>
  <span class="quiet">Сканує в рази швидше й бачить системні папки. Перед скануванням Windows щоразу питає дозволу, а програма відкривається знову.</span>
  <!-- Always in the page, so a screen reader reads the text when it appears. -->
  <span role="status" class="message">{message}</span>
</span>
<div class="switch" role="group" aria-label="Швидкий режим">
  <button type="button" disabled={busy || asking} aria-pressed={!on} onclick={() => on && turn(false)}>Вимкнено</button>
  <button type="button" disabled={busy || asking} aria-pressed={on} onclick={() => !on && turn(true)}>{asking ? "Чекаю на Windows…" : "Увімкнено"}</button>
</div>

<style>
  .message {
    color: var(--warn);
  }

  .message:empty {
    display: none;
  }

  .switch {
    align-self: center;
  }
</style>
