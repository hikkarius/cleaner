<script lang="ts">
  import { backLine, putBack } from "#lib/history.ts";

  let { at, onback }: {
    /** The time of the clean-up in the history. */
    at: number;
    /** It ended, well or not. */
    onback?: () => void;
  } = $props();

  let moving = $state(false);
  let said = $derived.by(() => {
    void at; // another clean-up starts anew
    return "";
  });

  async function back() {
    moving = true;
    const of = at;
    const done = await putBack(of);
    moving = false;
    if (of === at) said = backLine(done);
    onback?.();
  }
</script>

{#if said}
  <span role="status">{said}</span>
{:else}
  <button type="button" class="btn" disabled={moving} onclick={back}>{moving ? "Повертаю…" : "Повернути"}</button>
{/if}
